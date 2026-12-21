#!/usr/bin/env node
/**
 * 测试影响分析（TIA）：给定改动文件，算出受影响的 E2E spec 子集。
 *
 * 为什么需要：当前 E2E 6154 用例 / 671 spec，改一行业务代码也全量跑，CI 时间被拖垮。
 * PR 轮其实只需跑「改动触及的页面所对应的 spec」。本脚本做纯静态反查，不跑浏览器、可本地验证。
 *
 * 反查链（无 import 图的近似，但覆盖 E2E 实际失效路径）：
 *   1. 改动文件（.vue/.ts）→ 若在 src/views 或 src/components，视为「改动的组件/页面」。
 *   2. 组件 → 哪些 src/views 或 src/components 直接或间接 import 了它（递归一层足够：
 * E2E 断言的是渲染结果，上层页面 import 链最多两层就把组件带进该页面）。
 *   3. 页面 → router/index.ts 里 component() => import(...) 的 path。
 *   4. path → 哪些 e2e/*.spec.ts 访问了该 path（gotoWithRetry/page.goto/BASE_URL+path/直接字符串）。
 *
 * 输出：受影响 spec 文件列表（去重）。CI 可据此只跑这些 spec；本地可预览改动面。
 * 保守兜底：改到 src/api、src/utils、src/stores、src/router 等全局共享层 → 返回全量 spec
 * （这些层影响面无法静态收窄，全跑更安全）。
 *
 * 用法：
 *   node scripts/affected-e2e.mjs --changed <file1> <file2> ...
 *   node scripts/affected-e2e.mjs --changed-from-git <base-ref>   # 用 git diff 取改动文件
 *   node scripts/affected-e2e.mjs --self-test                     # 判定器自证
 */
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { join, relative, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const SRC = join(ROOT, 'src');
const E2E = join(ROOT, 'e2e');

/** 全局共享层：改这些无法静态收窄，返回全量 spec。 */
const GLOBAL_LAYERS = [
  'src/api/',
  'src/utils/',
  'src/stores/',
  'src/store/',
  'src/router/',
  'src/composables/',
  'src/config/',
];

function walk(dir, exts, out = []) {
  for (const name of readdirSync(dir)) {
    const p = join(dir, name);
    const st = statSync(p);
    if (st.isDirectory()) walk(p, exts, out);
    else if (exts.some(e => p.endsWith(e))) out.push(p);
  }
  return out;
}

function rel(p) {
  return relative(ROOT, p).replace(/\\/g, '/');
}

/** 收集所有 e2e spec 文件。 */
function allSpecs() {
  return walk(E2E, ['.spec.ts']).map(rel);
}

/** 解析 router：path -> 组件文件相对路径（支持动态 import 与静态 import 根容器）。 */
function parseRoutes() {
  const routerSrc = readFileSync(join(SRC, 'router/index.ts'), 'utf8');
  // 静态 import 映射：本地名 -> 组件相对路径（如 MainLayout -> src/components/Layout/MainLayout.vue）
  const staticImports = new Map();
  const reStatic = /import\s+(\w+)\s+from\s+['"]@\/([^'"]+)['"]/g;
  let sm;
  while ((sm = reStatic.exec(routerSrc))) {
    let comp = 'src/' + sm[2];
    if (!/\.(vue|ts)$/.test(comp)) comp += '.vue';
    staticImports.set(sm[1], comp);
  }
  const routes = [];
  const re =
    /path:\s*['"]([^'"]+)['"][\s\S]{0,200}?component:\s*(?:\(\)\s*=>\s*import\(\s*['"]@\/([^'"]+)['"]\s*\)|(\w+))/g;
  let m;
  while ((m = re.exec(routerSrc))) {
    if (m[2]) {
      routes.push({ path: m[1], component: 'src/' + m[2] });
    } else if (m[3] && staticImports.has(m[3])) {
      routes.push({ path: m[1], component: staticImports.get(m[3]), staticName: m[3] });
    }
  }
  return routes;
}

/** 根容器组件（顶层静态布局组件，如 component: MainLayout）：改它影响全部页面。 */
function rootContainerComponent() {
  const routerSrc = readFileSync(join(SRC, 'router/index.ts'), 'utf8');
  // 静态 import 本地名 -> 路径
  const map = new Map();
  const reStatic = /import\s+(\w+)\s+from\s+['"]@\/([^'"]+)['"]/g;
  let sm;
  while ((sm = reStatic.exec(routerSrc))) {
    let comp = 'src/' + sm[2];
    if (!/\.(vue|ts)$/.test(comp)) comp += '.vue';
    map.set(sm[1], comp);
  }
  // 顶层静态 component: <Name>（大写开头的直接组件引用，非 import() 函数），全文通常仅根容器 1 处
  const reTop = /component:\s*([A-Z]\w+)\s*[,}]/;
  const tm = reTop.exec(routerSrc);
  return tm && map.has(tm[1]) ? map.get(tm[1]) : null;
}

/** 某文件是否 import 了目标（一层直接引用判定）。 */
function fileImports(text, curRel) {
  const base = curRel.replace(/\.(vue|ts)$/, '').replace(/^src\//, '');
  const name = base.split('/').pop();
  const nameEsc = name.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  return (
    text.includes(`@/${base}`) ||
    text.includes(`@/${base}.vue`) ||
    new RegExp(`import\\s+[^;]*['"][^'"]*/${nameEsc}(\\.vue)?['"]`).test(text)
  );
}

/** 某个源文件的「直接」importer（仅一层），用于全局层判定——不被递归放大。 */
function directImportersOf(targetRel) {
  const allSrc = walk(SRC, ['.vue', '.ts']);
  const out = new Set();
  for (const f of allSrc) {
    const fRel = rel(f);
    if (fRel === targetRel) continue;
    if (fileImports(readFileSync(f, 'utf8'), targetRel)) out.add(fRel);
  }
  return out;
}

/** 某个源文件被哪些更上层文件 import（递归，用于找页面归属）。 */
function importersOf(targetRel, maxDepth = 3) {
  const allSrc = walk(SRC, ['.vue', '.ts']);
  const importers = new Set();
  let frontier = [targetRel];
  const seen = new Set(frontier);
  for (let depth = 0; depth < maxDepth && frontier.length; depth++) {
    const next = [];
    for (const f of allSrc) {
      const fRel = rel(f);
      if (seen.has(fRel)) continue;
      const text = readFileSync(f, 'utf8');
      for (const cur of frontier) {
        if (fileImports(text, cur)) {
          importers.add(fRel);
          if (!seen.has(fRel)) {
            seen.add(fRel);
            next.push(fRel);
          }
          break;
        }
      }
    }
    frontier = next;
  }
  return importers;
}

/** specs 是否访问了某路由 path。判据取强匹配：完整路径字面 / 带查询串前缀，不做单 token 兜底
 * （单 token 如 dashboard 会误命中大量 spec，宁可保守多跑也不误判成"未受影响"）。 */
function specsTouchingPath(path, specs) {
  const hits = new Set();
  const base = path.split('?')[0];
  const needles = [
    `'${path}'`,
    `"${path}"`,
    `'${base}'`,
    `"${base}"`,
    `${base}?`,
    `${base}\``,
    `${base}/`,
  ];
  for (const spec of specs) {
    const text = readFileSync(join(ROOT, spec), 'utf8');
    for (const n of needles) {
      if (n.length > 2 && text.includes(n)) {
        hits.add(spec);
        break;
      }
    }
  }
  return hits;
}

/** 主分析：改动文件 → 受影响 spec。 */
function analyze(changedFiles) {
  const specs = allSpecs();
  const routes = parseRoutes();

  // 全局共享层或后端改动 → 全量
  if (changedFiles.some(f => GLOBAL_LAYERS.some(g => f.replace(/\\/g, '/').startsWith(g)))) {
    return {
      full: true,
      reason: '改动触及全局共享层（api/utils/stores/router 等），无法静态收窄，跑全量',
      specs,
    };
  }
  // 根容器组件（布局外壳）→ 全量：每个页面都挂在它下面
  const rootComp = rootContainerComponent();
  if (rootComp && changedFiles.some(f => f.replace(/\\/g, '/') === rootComp)) {
    return { full: true, reason: `改动触及根容器组件 ${rootComp}，全部页面受影响，跑全量`, specs };
  }

  const affected = new Set();
  for (const f of changedFiles.map(x => x.replace(/\\/g, '/'))) {
    if (!f.startsWith('src/')) continue; // 非前端源码忽略
    // 若被全局共享层文件「直接」import（如 App.vue / config/workspaces.ts 直接引用该组件），
    // 说明它编进了全局上下文，影响面无法收窄 → 全量。只认直接引用，递归会放大到几乎所有组件。
    const direct = directImportersOf(f);
    if ([...direct].some(im => GLOBAL_LAYERS.some(g => im.startsWith(g)) || im === 'src/App.vue')) {
      return {
        full: true,
        reason: `改动文件被全局层直接引用（${f}），影响面无法静态收窄，跑全量`,
        specs,
      };
    }
    // 找受影响的页面：自己就是页面，或它被哪些页面 import
    const pages = new Set();
    const selfIsPage = routes.find(
      r => r.component === f || r.component === f.replace(/\.ts$/, '')
    );
    if (selfIsPage) pages.add(selfIsPage.component);
    for (const imp of importersOf(f)) {
      const page = routes.find(r => r.component === imp);
      if (page) pages.add(page.component);
    }
    // 页面 → path → specs
    for (const pg of pages) {
      for (const r of routes.filter(r => r.component === pg)) {
        for (const s of specsTouchingPath(r.path, specs)) affected.add(s);
      }
    }
  }
  // 保守兜底：子集占全量比例过高（>70%）说明改动影响面本就很广，直接全量更诚实，
  // 也避免"看似收窄实则几乎没省"的假省。
  if (affected.size > specs.length * 0.7) {
    return {
      full: true,
      reason: `受影响 spec 占全量 ${affected.size}/${specs.length}（>70%），影响面广，跑全量`,
      specs,
    };
  }
  return { full: false, specs: [...affected].sort() };
}

// ---------- CLI ----------
function changedFromGit(base) {
  const out = execFileSync('git', ['diff', '--name-only', `${base}...HEAD`], {
    cwd: ROOT,
    encoding: 'utf8',
  });
  return out
    .split('\n')
    .map(s => s.trim())
    .filter(Boolean);
}

function selfTest() {
  const specs = allSpecs();
  const routes = parseRoutes();
  const checks = [];
  checks.push(['路由解析非空', routes.length > 10]);
  checks.push(['spec 枚举非空', specs.length > 100]);
  // 全局层兜底生效
  const g = analyze(['src/api/request.ts']);
  checks.push(['全局层→全量', g.full === true && g.specs.length === specs.length]);
  // 一个已知页面组件→能匹配到 spec（若仓库结构存在）
  const loginRoute = routes.find(r => r.path === '/login');
  if (loginRoute) {
    const hit = specsTouchingPath('/login', specs);
    checks.push(['/login 能被 spec 命中', hit.size >= 1]);
  }
  let fail = 0;
  for (const [name, ok] of checks) {
    console.log(`${ok ? 'PASS' : 'FAIL'}  ${name}`);
    if (!ok) fail++;
  }
  console.log(`\nself-test 结论：${checks.length - fail} 通过 / ${fail} 失败`);
  process.exit(fail === 0 ? 0 : 1);
}

const argv = process.argv.slice(2);
if (argv[0] === '--self-test') {
  selfTest();
} else if (argv[0] === '--changed-from-git') {
  const changed = changedFromGit(argv[1] || 'origin/main');
  const r = analyze(changed);
  if (r.full) {
    console.log(`[tia] ${r.reason}`);
    console.log(`[tia] 全量 spec：${r.specs.length} 个`);
  } else {
    console.log(`[tia] 受影响 spec：${r.specs.length} 个`);
    r.specs.forEach(s => console.log('  ' + s));
  }
} else if (argv[0] === '--changed') {
  const r = analyze(argv.slice(1));
  if (r.full) {
    console.log(`[tia] ${r.reason}`);
    console.log(`[tia] 全量 spec：${r.specs.length} 个`);
  } else {
    console.log(`[tia] 受影响 spec：${r.specs.length} 个`);
    r.specs.forEach(s => console.log('  ' + s));
  }
} else {
  console.error(
    '用法: node scripts/affected-e2e.mjs --changed <files...> | --changed-from-git <base> | --self-test'
  );
  process.exit(2);
}
