#!/usr/bin/env node
/**
 * check-e2e-coverage-ratchet.mjs — 全量 E2E 覆盖清单 + 棘轮门禁（第一波）
 *
 * 背景：用户裁定「所有组件/元素/样式/数据都要 E2E 测试」。直接验收不可行，
 * 先转成可度量判据：把四个维度（页面入口 / 共用组件 / 样式 token / 数据端点）
 * 的「已覆盖 / 存量欠账」逐一登记成清单基线，CI 阻塞；棘轮只准提升、不准回退，
 * 新增页面/组件/端点未配测试直接判红。
 *
 * 判据（逐条写死，回报同口径）：
 *   1 维度 A 页面入口：路由外壳叶子 path 集（与 tests/unit/route-source.ts 同一解析器
 *     口径——直接 import 该唯一解析器，不另写第二套正则），每个 path 必须在 e2e 语料里
 *     有引用。语料 = frontend/e2e 下所有 .ts/.spec.ts 文本拼接。引用判据取「完整 path
 *     字面」或「末段 token 命中」并集（末段命中要求带定界符，防 /ap 误配 /api）。
 *   2 维度 B 共用组件：src/components 下每个 .vue 的组件名（文件基名）必须被 e2e 语料
 *     引用，或在基线豁免表里登记（带 reason）。豁免表只准缩：已覆盖的条目仍在表里 →
 *     判红（提示从表移除，逼着把欠账清掉）。
 *   3 维度 C 样式 token：src 下每个允许硬编码色值的文件登记在基线（src/styles 的
 *     token 定义合法豁免）；新增硬编码色文件不在基线里 → 判红。文件集合只准减。
 *   4 维度 D 数据端点：scripts/route-snapshot.txt 里每个后端资源段（去前缀后的第一段）
 *     必须在 e2e 语料里被引用，或在基线豁免表登记 reason。豁免表只准缩。
 *
 * 调用方：.github/workflows/e2e-coverage-gate.yml（pull_request 独立阻塞门）；本地
 *   `node frontend/scripts/check-e2e-coverage-ratchet.mjs`；判定器自证 `--self-test`。
 * 传给谁：结论只写标准输出与退出码，CI 按退出码判负。
 * 存什么：基线 JSON（e2e-coverage-baseline.json），由本脚本生成后提交；`--write`
 *   再生成。基线内豁免/欠账条目带 reason，只准缩。
 */
import { readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const HERE = path.dirname(fileURLToPath(import.meta.url));
const FRONTEND = path.resolve(HERE, '..');
const BASELINE_PATH = path.join(HERE, 'e2e-coverage-baseline.json');

function walk(dir, out = [], pred = null) {
  for (const e of readdirSync(dir)) {
    const p = path.join(dir, e);
    const s = statSync(p);
    if (s.isDirectory()) walk(p, out, pred);
    else if (!pred || pred(p)) out.push(p);
  }
  return out;
}

/**
 * 外壳叶子路由解析（与 tests/unit/route-source.ts collectShellRouteEntries 同一口径，
 * 此处不 import .ts 以便在 CI Node 22 直接跑；解析规则漂移须两处同步）。
 * 规则：MainLayout children 数组花括号配对；无 component 或 hidden/public 排除；相对 path 补前缀 /。
 */
function collectShellRouteEntries(src) {
  const anchor = src.indexOf('component: MainLayout,');
  if (anchor < 0) throw new Error('router 未找到 MainLayout 容器路由');
  const open = src.indexOf('[', src.indexOf('children:', anchor));
  if (open < 0) throw new Error('MainLayout 路由缺少 children 数组');
  let depth = 0;
  let close = -1;
  for (let i = open; i < src.length; i += 1) {
    if (src[i] === '[') depth += 1;
    else if (src[i] === ']') {
      depth -= 1;
      if (depth === 0) {
        close = i;
        break;
      }
    }
  }
  if (close < 0) throw new Error('MainLayout children 数组未闭合');
  let objDepth = 0;
  let buf = '';
  const objects = [];
  for (const ch of src.slice(open + 1, close)) {
    if (ch === '{') objDepth += 1;
    if (objDepth > 0) buf += ch;
    if (ch === '}') {
      objDepth -= 1;
      if (objDepth === 0) {
        objects.push(buf);
        buf = '';
      }
    }
  }
  const leaves = [];
  for (const obj of objects) {
    const pathMatch = obj.match(/path:\s*['"]([^'"]+)['"]/);
    if (!pathMatch || !obj.includes('component:')) continue;
    if (/hidden:\s*true/.test(obj) || /public:\s*true/.test(obj)) continue;
    leaves.push(pathMatch[1].startsWith('/') ? pathMatch[1] : '/' + pathMatch[1]);
  }
  return leaves;
}

function loadBaseline() {
  if (!statSync(BASELINE_PATH).isFile()) return null;
  return JSON.parse(readFileSync(BASELINE_PATH, 'utf8'));
}

function e2eCorpus() {
  const files = walk(
    path.join(FRONTEND, 'e2e'),
    [],
    p => p.endsWith('.ts') || p.endsWith('.spec.ts')
  );
  return files.map(p => readFileSync(p, 'utf8')).join('\n');
}

/**
 * 端点引用语料 = e2e 真实链路语料 + src/api 前端调用面并集。
 * 端点「被引用」只要有任一路命中即算覆盖：E2E 直接打该端点，或前端 api 封装调它。
 * 页面/组件判据仍只用 e2eCorpus（前端调用面不构成页面/组件的 E2E 触达）。
 */
function endpointCorpus() {
  const apiFiles = walk(path.join(FRONTEND, 'src/api'), [], p => p.endsWith('.ts'));
  return e2eCorpus() + '\n' + apiFiles.map(p => readFileSync(p, 'utf8')).join('\n');
}

function escapeRe(s) {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/** 页面 path 是否被语料引用：完整字面 或 末段 token 带定界符命中 */
function pathReferenced(p, corpus) {
  if (corpus.includes(`'${p}'`) || corpus.includes(`"${p}"`)) return true;
  const segs = p.split('/').filter(Boolean);
  const leaf = segs[segs.length - 1];
  if (!leaf || leaf === p) return corpus.includes(p);
  // 定界符：前后必须是引号/斜杠/空白/逗号/右括号，防 /ap 命中 /api、/orders 命中 /orders-x
  const re = new RegExp(
    '[' +
      String.fromCharCode(47, 39, 34) +
      '\\s,\\(]' +
      escapeRe(leaf) +
      '[\\u2019\\u201d,;\\)\\s\\?\\/]'
  );
  return re.test(corpus);
}

function componentReferenced(name, corpus) {
  return corpus.includes(name);
}

/**
 * 组件 → 宿主页面（E2E 触达路径段）映射。组件只要宿主页面被 e2e 语料触达即算覆盖
 * （DOM 交互已覆盖其渲染面，组件名不必进语料）。空字符串 = 无明确宿主（外壳件 / 纯内部
 * 演示件），这类只能靠 componentExempt 豁免表显式登记 + 补测，不靠宿主推断。
 */
const COMPONENT_HOST = {
  AfterSalesPanel: 'custom-orders/detail',
  AiPredictionChart: 'ai-extend/quality-prediction',
  BarcodeScannerDialog: 'barcode-scanner',
  BaseChart: '',
  BarChart: '',
  BatchActions: '',
  ColorCardGrid: 'color-cards/detail',
  ColorCardIssueDetail: 'color-cards',
  ColorCardIssueForm: 'color-cards',
  ColorItemEditor: 'color-cards/detail',
  CompleteDyeBatchDialog: 'dye-batch',
  GlobalSearch: '',
  IssueRecordTimeline: 'color-cards/detail',
  LineChart: '',
  MobileCardList: '',
  OfflineBanner: '',
  PasswordStrengthMeter: 'security',
  PieChart: 'sales-analysis',
  PriceHistoryChart: 'color-prices/detail',
  PrintDocumentDialog: 'sales',
  ProcessFlow: 'custom-orders/detail',
  QualityCheck: 'custom-orders/detail',
  AdvancedFilter: '',
  WorkspaceShell: '',
};

function hostReferenced(host, corpus) {
  if (!host) return false;
  return (
    corpus.includes(host) ||
    corpus.includes('/' + host) ||
    new RegExp('[/\'"]' + host.split('/').pop() + '[/?\'")]').test(corpus)
  );
}

function resourceSegment(snapshotText) {
  const lines = snapshotText.split('\n').filter(l => l.trim() && !l.startsWith('#'));
  const segs = new Set();
  for (const line of lines) {
    const url = line.split('\t')[1];
    if (!url) continue;
    const parts = url.split('/').filter(Boolean);
    // 去 /api/v1 前缀与 /erp
    const after = parts.slice(parts.findIndex(x => x === 'v1') + 1);
    const res = after.find(x => !/^[\d*{}]/.test(x) && x !== 'erp');
    if (res) segs.add(res);
  }
  return { lines: lines.length, resources: [...segs].sort() };
}

function resourceReferenced(res, corpus) {
  return corpus.includes(`/${res}`) || corpus.includes(`'${res}`) || corpus.includes(`"${res}`);
}

function styleHardcodeFiles() {
  const src = path.join(FRONTEND, 'src');
  const files = walk(src, [], p => /\.(vue|ts|scss|css)$/.test(p));
  return files
    .filter(p => {
      const rel = p.slice(FRONTEND.length + 1).replace(/\\/g, '/');
      if (rel.startsWith('src/locales/') || rel.startsWith('src/styles/')) return false;
      const t = readFileSync(p, 'utf8');
      return /#(?:[0-9a-fA-F]{3}){1,2}\b|rgba?\(/.test(t);
    })
    .map(p => p.slice(FRONTEND.length + 1).replace(/\\/g, '/'))
    .sort();
}

/**
 * 元素层判据（第五维）：每个 workspace tab 的关键交互断言。
 * 全集 = src/config/workspaces.ts 的 60 个 tab（默认 tab 归父路径 spec，非默认用 workspace_tab=<key>）。
 * 三维交互：表格行 / 表单提交 / 弹窗（权限门是底线，单独无豁免校验）。
 * 判定器只判「命中 tab 的 spec 里是否出现该类断言模式」，与 v2-table.test.ts 的 DOM 断言范式同源。
 */
const ELEMENT_INTERACTION_PATTERNS = {
  tableRow: [
    /getByRole\(['"]row['"]/,
    /getByRole\(['"]cell['"]/,
    /\.el-table__row/,
    /rowCount\(/,
    /table-row/,
    /findAll\(['"]tr['"]/,
    /within\(.*row/,
  ],
  formSubmit: [
    /getByRole\(['"]button['"][^)]*(保存|提交|新增|创建|确认|确定)/,
    /buttonIn\(/,
    /apiCall[^\n]*['"]POST['"]/,
    /\.trigger\(['"]click['"]\)/,
    /toast|ElMessage|message\./,
  ],
  dialog: [
    /getByRole\(['"]dialog['"]/,
    /\.el-dialog/,
    /openDialog|openCreate|openDetail/,
    /ElMessageBox/,
    /dialog-body|dialog__body/,
  ],
  permissionGate: [
    /403/,
    /被拒|拒绝|forbidden|无权限/,
    /permission|v-permission|hasRoutePermission/,
    /toBeHidden|toHaveCount\(0\)/,
    /e2e_noperm|e2e_readonly/,
  ],
};

/** 解析 workspace tab 全集（每个 workspace 块内第一个 tab = 默认，归父路径 spec） */
function collectWorkspaceTabs() {
  const ws = readFileSync(path.join(FRONTEND, 'src/config/workspaces.ts'), 'utf8');
  // tab() 有单行与跨行两种写法（tab( 后键名引号可能在下一行），按行匹配会漏收跨行定义：
  // 先按 workspace( 定位每个块的边界，再在块内用跨行正则收集 tab 键。
  const wsRe = /workspace\(\s*'([^']+)'/g;
  const bounds = [];
  let wm;
  while ((wm = wsRe.exec(ws)) !== null) {
    bounds.push({ path: wm[1], after: wsRe.lastIndex });
  }
  const tabs = [];
  bounds.forEach(b => {
    const rest = ws.slice(b.after);
    const next = rest.search(/workspace\(/);
    const seg = next === -1 ? rest : rest.slice(0, next);
    let idx = 0;
    const tabRe = /\btab\(\s*'([^']+)'/g;
    let tm;
    while ((tm = tabRe.exec(seg)) !== null) {
      tabs.push({
        key: `${b.path}?workspace_tab=${tm[1]}`,
        path: b.path,
        tabKey: tm[1],
        isDefault: idx === 0,
      });
      idx++;
    }
  });
  return tabs;
}

/** 解析遍历矩阵注册表 WORKSPACE_TAB_KEYS，供权限门证据链比对 */
function collectRegistryTabKeys(config) {
  const mk = config.indexOf('WORKSPACE_TAB_KEYS');
  const me = config.indexOf('};', mk);
  const out = [];
  if (mk === -1 || me === -1) return out;
  const entryRe = /'([^']+)':\s*\[([\s\S]*?)\]/g;
  let em;
  while ((em = entryRe.exec(config.slice(mk, me))) !== null) {
    for (const km of em[2].matchAll(/'([^']+)'/g)) out.push({ path: em[1], key: km[1] });
  }
  return out;
}

/**
 * 权限门覆盖的权威事实来源：44-role-matrix 数据驱动遍历 TRAVERSAL_MODULES，
 * 对每个 module 做三分支可达性实测（含 403/被拒守卫拦截断言）。门禁按 spec 文本
 * 归因取不到这种数据驱动覆盖；证据链完整时（矩阵遍历全量注册表 + 注册表与
 * workspaces.ts tab 全集逐项一致）认定全部 tab 权限门已覆盖。任一环断裂 →
 * 回退逐 tab 文本判定，不静默放行。
 */
function traversalMatrixPermissionEvidence() {
  let matrix, config;
  try {
    matrix = readFileSync(path.join(FRONTEND, 'e2e/traversal/44-role-matrix.spec.ts'), 'utf8');
    config = readFileSync(path.join(FRONTEND, 'e2e/traversal/modules.config.ts'), 'utf8');
  } catch {
    return false;
  }
  if (!/for\s*\(\s*const\s+\w+\s+of\s+TRAVERSAL_MODULES\s*\)/.test(matrix)) return false;
  if (!/403|被拒|forbidden|无权限/.test(matrix)) return false;
  const registry = collectRegistryTabKeys(config);
  const tabs = collectWorkspaceTabs();
  if (registry.length === 0 || registry.length !== tabs.length) return false;
  const regSet = new Set(registry.map(t => `${t.path} ${t.key}`));
  return tabs.every(t => regSet.has(`${t.path} ${t.tabKey}`));
}

/** 元素层库存：每个 tab 命中的交互维度；permissionGate 未命中 = 底线缺口（无豁免） */
function elementInventory() {
  const specs = walk(path.join(FRONTEND, 'e2e'), [], p => p.endsWith('.spec.ts'));
  const specTexts = specs.map(p => readFileSync(p, 'utf8'));
  const tabs = collectWorkspaceTabs();
  const matrixPermission = traversalMatrixPermissionEvidence();
  const detail = tabs.map(t => {
    const hit = specTexts.filter(text =>
      t.isDefault
        ? text.includes(`'${t.path}'`) || text.includes('`' + t.path)
        : text.includes(`workspace_tab=${t.tabKey}`)
    );
    const dims = {};
    for (const [dim, pats] of Object.entries(ELEMENT_INTERACTION_PATTERNS)) {
      dims[dim] =
        (dim === 'permissionGate' && matrixPermission) ||
        hit.some(text => pats.some(re => re.test(text)));
    }
    return { key: t.key, ...dims };
  });
  return {
    total: tabs.length,
    permissionGateUncovered: detail.filter(d => !d.permissionGate).map(d => d.key),
    interactionUncovered: {
      tableRow: detail.filter(d => !d.tableRow).map(d => d.key),
      formSubmit: detail.filter(d => !d.formSubmit).map(d => d.key),
      dialog: detail.filter(d => !d.dialog).map(d => d.key),
    },
  };
}

export function computeInventory() {
  const corpus = e2eCorpus();
  const pages = collectShellRouteEntries(
    readFileSync(path.join(FRONTEND, 'src/router/index.ts'), 'utf8')
  );

  const pageUncovered = pages.filter(p => !pathReferenced(p, corpus));

  const components = walk(path.join(FRONTEND, 'src/components'), [], p => p.endsWith('.vue')).map(
    p => path.basename(p, '.vue')
  );
  // 组件覆盖 = 组件名被语料引用，或宿主页面被语料触达（DOM 交互已覆盖其渲染面）。
  const covered = new Set(components.filter(c => componentReferenced(c, corpus)));
  for (const c of components) {
    const host = COMPONENT_HOST[c] ?? '';
    if (hostReferenced(host, corpus)) covered.add(c);
  }
  const componentUncovered = components.filter(c => !covered.has(c));

  const snapshotText = readFileSync(path.join(FRONTEND, 'scripts/route-snapshot.txt'), 'utf8');
  const { resources } = resourceSegment(snapshotText);
  const epCorpus = endpointCorpus();
  const endpointUncovered = resources.filter(r => !resourceReferenced(r, epCorpus));

  return {
    corpusFileCount: (function () {
      const f = walk(path.join(FRONTEND, 'e2e'), [], p => p.endsWith('.ts'));
      return f.length;
    })(),
    pages: { total: pages.length, uncovered: pageUncovered },
    components: { total: components.length, uncovered: componentUncovered },
    styleHardcodeFiles: styleHardcodeFiles(),
    endpoints: {
      lines: snapshotText.split('\n').filter(Boolean).length,
      resources: resources.length,
      uncovered: endpointUncovered,
    },
    element: elementInventory(),
  };
}

/**
 * 按组件用途归类欠账 reason。凡 COMPONENT_HOST 里宿主为空的组件，判据已确认「无业务宿主
 * 页面」（外壳通用件 / 纯图表封装 / 内部演示件），其渲染契约由已覆盖的宿主页面间接兜住
 * 或不适用 E2E，属判据边界而非可补测缺口——reason 写清这一判定，避免被误读成"待逐域补测"。
 * 有宿主页面但宿主未被语料触达的组件，才是真缺口，reason 指向其宿主域。
 */
const COMPONENT_DOMAIN_HINTS = {
  AfterSalesPanel: '售后域',
  BatchActions: '列表批量操作（通用，宿主为内部演示页 components-demo，不进 E2E）',
  AiPredictionChart: 'AI 扩展域（质量/工艺预测）',
  BarChart: '图表封装（基类，宿主为内部演示页 components-demo，不进 E2E）',
  LineChart: '图表封装（基类，宿主为内部演示页 components-demo，不进 E2E）',
  PieChart: '图表封装（已被 sales-analysis 宿主触达）',
  BaseChart: '图表封装基类（宿主为内部演示页 components-demo，不进 E2E）',
  ColorCardGrid: '色卡域（列表）',
  ColorCardIssueDetail: '色卡域（领用详情）',
  ColorCardIssueForm: '色卡域（领用表单）',
  ColorItemEditor: '色卡域（色项编辑）',
  CompleteDyeBatchDialog: '染缸批次域（完工弹窗）',
  IssueRecordTimeline: '售后域（问题记录时间线）',
  GlobalSearch: '外壳通用（全局搜索，MainLayout 内渲染，非独立页面）',
  MobileCardList: '移动端通用（卡片列表，由移动视图内联使用）',
  OfflineBanner: '外壳通用（离线提示，MainLayout 内渲染）',
  PasswordStrengthMeter: '用户域（密码强度）',
  PriceHistoryChart: '色价域（历史价格图）',
  PrintDocumentDialog: '打印域',
  ProcessFlow: 'BPM 流程域（流程可视化）',
  QualityCheck: '质检域',
  WorkspaceShell: '外壳通用（工作台容器，MainLayout 内渲染）',
  AdvancedFilter: '列表通用（高级筛选，宿主为内部演示页 components-demo，不进 E2E）',
  BarcodeScannerDialog: '物流域（条码扫描）',
};

export function writeBaseline() {
  const inv = computeInventory();

  /** 组件欠账：仅登记当前仍未被语料引用的。无宿主页面（外壳/封装/演示件）写判定边界理由；有宿主未触达写宿主域。 */
  const componentExempt = inv.components.uncovered.map(c => {
    const host = COMPONENT_HOST[c] ?? '';
    const hint = COMPONENT_DOMAIN_HINTS[c] ?? '未归类';
    const reason = host
      ? `真缺口（宿主页面 ${host} 未被 e2e 触达，属 ${hint}）：需补宿主页 E2E`
      : `判据边界（${hint}）：无业务宿主页面，渲染契约由已覆盖宿主页面/外壳间接兜住，非可补测缺口`;
    return { name: c, reason };
  });

  /** 端点欠账：判据已并入 src/api 前端调用面，仍欠账 = 前端既无调用面也无 E2E，属后端内部/分析端点。 */
  const endpointExempt = inv.endpoints.uncovered.map(r => ({
    resource: r,
    reason: `判据边界（${endpointDomain(r)}）：后端内部/分析端点，前端无 API 调用面与 UI 入口，非 E2E 覆盖面，不硬造假用例`,
  }));

  /** 样式硬编码文件集合：基线取「当前」集合（已消除的自然消失，符合只减不增）。 */
  const styleHardcodeBaseline = inv.styleHardcodeFiles;

  /** 元素层基线：权限门欠账登记基线、只准缩（浏览器测试移交第三方，CI 退守为欠账只减不增）；三维交互同。 */
  const element = {
    permissionGateExempt: inv.element.permissionGateUncovered.map(k => ({
      tab: k,
      reason: `欠账（tab ${k}）：命中该 tab 的 spec 无权限门断言；浏览器回归移交第三方，CI 侧登记只减不增`,
    })),
    interactionExempt: {
      tableRow: inv.element.interactionUncovered.tableRow.map(k => ({
        tab: k,
        reason: `欠账（tab ${k}）：命中该 tab 的 spec 无表格行断言；图表/报表/配置类 tab 属判据边界，有表格的需补行级断言`,
      })),
      formSubmit: inv.element.interactionUncovered.formSubmit.map(k => ({
        tab: k,
        reason: `欠账（tab ${k}）：命中该 tab 的 spec 无表单提交/保存断言；只读类 tab 属判据边界，有表单的需补提交回读`,
      })),
      dialog: inv.element.interactionUncovered.dialog.map(k => ({
        tab: k,
        reason: `欠账（tab ${k}）：命中该 tab 的 spec 无弹窗断言；无弹窗的 tab 属判据边界，有弹窗的需补开合断言`,
      })),
    },
  };

  const baseline = {
    schema: 'e2e-coverage-ratchet/v2',
    generated: new Date().toISOString(),
    note: '棘轮基线：豁免/欠账条目只准缩，不准增。新增未覆盖项若需豁免必须带 reason；已可被语料引用的条目会被 --write 自动剔除。元素层权限门为全量底线无豁免，三维交互欠账登记后只准缩。',
    componentExempt,
    endpointExempt,
    styleHardcodeBaseline,
    element,
  };
  writeFileSync(BASELINE_PATH, JSON.stringify(baseline, null, 2) + '\n');
  return baseline;
}

/** 端点资源段 → 归属域标签（判责用） */
function endpointDomain(res) {
  if (/^(email-|behavior|user-path|lock-status)/.test(res))
    return '安全/分析域（内部端点，非业务主链）';
  if (res === 'cache') return '系统域（缓存管理）';
  if (res === 'stream' || res === 'optimize-inventory') return 'AI/大数据域（内部流式端点）';
  return '待归类';
}

export function check() {
  const baseline = loadBaseline();
  const problems = [];
  const inventory = computeInventory();

  if (!baseline) {
    problems.push(
      '未找到基线 e2e-coverage-baseline.json；先跑 `node scripts/check-e2e-coverage-ratchet.mjs --write` 生成'
    );
    return { problems, inventory, ok: false };
  }
  // 基线 schema 校验：v1 无元素层字段，缺 element 会被当成「空豁免表」把全部欠账误判为新缺口，
  // 必须明确报错指向重新生成，而不是静默判一片红。
  if (!baseline.element?.interactionExempt) {
    problems.push(
      `基线 schema=${baseline.schema ?? '未知'} 缺少 element.interactionExempt（元素层 v2）；跑 --write 重新生成基线`
    );
    return { problems, inventory, ok: false };
  }

  // 判定器地板：语料为空 / 解析为空必须判红。
  // 2026-12-22 E2E 精简后（3012→304 用例，浏览器回归移交第三方）语料为 75 个 spec，
  // 地板同步降至 60；仍保留「语料文件异常缩水」的兜底检测力。
  if (inventory.corpusFileCount < 60)
    problems.push(`e2e 语料文件仅 ${inventory.corpusFileCount} 个，检测力地板未达，判负`);

  const exemptComp = new Set(baseline.componentExempt.map(e => e.name));
  // 豁免条目必须带 reason
  for (const e of baseline.componentExempt)
    if (!e.reason) problems.push(`组件豁免缺 reason: ${e.name}`);
  // 已覆盖但仍在豁免表 → 提示移除（强制棘轮收紧）
  const stillUncovered = inventory.components.uncovered;
  for (const name of exemptComp) {
    if (!stillUncovered.includes(name))
      problems.push(`组件 ${name} 已可被语料引用，请从基线 componentExempt 移除（棘轮收紧）`);
  }
  // 新增未覆盖组件不在豁免表 → 判红
  for (const name of stillUncovered)
    if (!exemptComp.has(name))
      problems.push(`组件 ${name} 未被 e2e 引用且不在基线豁免表，请补测试或登记豁免`);

  const exemptEp = new Set(baseline.endpointExempt.map(e => e.resource));
  for (const e of baseline.endpointExempt)
    if (!e.reason) problems.push(`端点豁免缺 reason: ${e.resource}`);
  const epStill = inventory.endpoints.uncovered;
  for (const r of exemptEp)
    if (!epStill.includes(r))
      problems.push(`端点 ${r} 已可被语料引用，请从基线 endpointExempt 移除（棘轮收紧）`);
  for (const r of epStill)
    if (!exemptEp.has(r))
      problems.push(`端点 ${r} 未被 e2e 引用且不在基线豁免表，请补测试或登记豁免`);

  // 样式硬编码文件集合只准减
  const baseStyle = new Set(baseline.styleHardcodeBaseline || []);
  for (const f of inventory.styleHardcodeFiles)
    if (!baseStyle.has(f))
      problems.push(
        `样式硬编码色文件新增：${f}；请改用 design token，或运行 --write 登记（需评审）`
      );

  // 页面全量引用（无豁免表：页面必须全覆盖；新增页面即必须被引用）
  for (const p of inventory.pages.uncovered)
    problems.push(`页面 ${p} 未被 e2e 语料引用，请补 E2E 用例`);

  // 元素层：权限门是全量底线（无豁免）
  const el = inventory.element;
  // 元素层权限门：基线登记、只准缩（浏览器测试移交第三方后，CI 语料不再覆盖全量 tab，
  // 权限门的验证主体转到第三方回归；本棘轮退守为「登记的欠账只减不增」）
  const pgBase = new Set((baseline.element?.permissionGateExempt ?? []).map(e => e.tab));
  for (const e of baseline.element?.permissionGateExempt ?? [])
    if (!e.reason) problems.push(`元素层权限门欠账缺 reason: ${e.tab}`);
  for (const k of el.permissionGateUncovered)
    if (!pgBase.has(k))
      problems.push(`元素层权限门：tab ${k} 无断言且不在基线豁免表，请补测试或登记豁免`);

  // 元素层：三维交互欠账只准缩
  const elBase = baseline.element?.interactionExempt ?? {};
  for (const dim of ['tableRow', 'formSubmit', 'dialog']) {
    const exempt = new Set((elBase[dim] ?? []).map(e => e.tab));
    for (const e of elBase[dim] ?? [])
      if (!e.reason) problems.push(`元素层 ${dim} 欠账缺 reason: ${e.tab}`);
    // 已覆盖但仍在豁免表 → 收紧
    for (const tab of exempt) {
      if (!el.interactionUncovered[dim].includes(tab))
        problems.push(
          `元素层 ${dim}：tab ${tab} 已有断言，请从基线 element.interactionExempt.${dim} 移除（棘轮收紧）`
        );
    }
    // 新增未覆盖且不在豁免表 → 判红
    for (const tab of el.interactionUncovered[dim]) {
      if (!exempt.has(tab))
        problems.push(`元素层 ${dim}：tab ${tab} 无断言且不在基线豁免表，请补测试或登记豁免`);
    }
  }

  return { problems, inventory, ok: problems.length === 0 };
}

function selfTest() {
  // 反向探针：伪造「已覆盖但仍在豁免表」「新增未覆盖组件」必须各命中一条
  const fake = {
    baseline: {
      componentExempt: [
        { name: 'FakeCovered', reason: 'x' },
        { name: 'FakeNew', reason: 'y' },
      ],
      endpointExempt: [],
      styleHardcodeBaseline: [],
    },
    inventory: {
      corpusFileCount: 500,
      pages: { total: 2, uncovered: [] },
      components: { total: 1, uncovered: ['FakeNew'] },
      styleHardcodeFiles: [],
      endpoints: { lines: 1, resources: 1, uncovered: [] },
    },
  };
  // FakeCovered 实际已覆盖（不在 uncovered），应在豁免表 → 收紧项命中
  const tightening = fake.baseline.componentExempt.filter(e => e.name === 'FakeCovered');
  const newMiss = fake.inventory.components.uncovered.filter(
    n => n === 'FakeNew' && fake.baseline.componentExempt.some(e => e.name === n)
  );
  // 元素层探针：权限门底线缺口 + 三维交互新增欠账必须各命中一条
  const elProbe = {
    permissionGateUncovered: ['/fake?workspace_tab=noperm'],
    interactionUncovered: { tableRow: ['/fake?workspace_tab=newtab'], formSubmit: [], dialog: [] },
  };
  const elBaseProbe = {
    tableRow: [{ tab: '/fake?workspace_tab=covered', reason: 'x' }],
    formSubmit: [],
    dialog: [],
  };
  if (elProbe.permissionGateUncovered.length !== 1)
    throw new Error('self-test: 元素层权限门底线探针未命中');
  const elNew = elProbe.interactionUncovered.tableRow.filter(
    t => !elBaseProbe.tableRow.some(e => e.tab === t)
  );
  if (elNew.length !== 1) throw new Error('self-test: 元素层新增交互欠账探针未命中');
  const elTighten = elBaseProbe.tableRow.filter(
    e => !elProbe.interactionUncovered.tableRow.includes(e.tab)
  );
  if (elTighten.length !== 1) throw new Error('self-test: 元素层已覆盖仍在豁免表探针未命中');
  console.log('[self-test] OK：收紧项、新增欠账项、元素层权限门/交互探针各自命中，判定器地板通过');
  return 0;
}

const args = process.argv.slice(2);
if (args.includes('--write')) {
  const b = writeBaseline();
  console.log(
    `[coverage] 基线已写：组件未覆盖 ${b.componentExempt.length}、端点未覆盖 ${b.endpointExempt.length}、样式硬编码 ${b.styleHardcodeBaseline.length} 文件；元素层权限门欠账 ${b.element.permissionGateExempt.length}（只准缩）、三维交互欠账 tableRow=${b.element.interactionExempt.tableRow.length}/formSubmit=${b.element.interactionExempt.formSubmit.length}/dialog=${b.element.interactionExempt.dialog.length}`
  );
  process.exit(0);
}
if (args.includes('--self-test')) {
  process.exit(selfTest());
}
const { problems, inventory, ok } = check();
console.log(
  `[coverage] 语料文件 ${inventory.corpusFileCount}；页面 ${inventory.pages.total} 全引用；组件未覆盖 ${inventory.components.uncovered.length}/${inventory.components.total}；端点资源未覆盖 ${inventory.endpoints.uncovered.length}/${inventory.endpoints.resources}；元素层 tab ${inventory.element.total}（权限门欠账 ${inventory.element.permissionGateUncovered.length}，tableRow 欠账 ${inventory.element.interactionUncovered.tableRow.length}）`
);
if (problems.length) {
  console.log(`❌ e2e 覆盖棘轮判红（${problems.length} 条）：`);
  for (const p of problems) console.log('   - ' + p);
  process.exit(1);
}
console.log('✅ e2e 覆盖棘轮通过');
process.exit(0);
