# 全量 E2E 覆盖计划（清单 + 棘轮门禁 + 逐域补测）

用户裁定：「项目里面的所有组件，所有元素，所有样式，所有数据都要进行 e2e 测试」。
本文件是这个裁定的可度量落地：**先清单 + 棘轮门禁，再逐域补测**。

门禁脚本 `scripts/check-e2e-coverage-ratchet.mjs` 独立成 CI 门（`.github/workflows/e2e-coverage-gate.yml`，
与 e2e-pairing / e2e-linkage-gate 同型），判定器自证 `--self-test` 先行；基线登记在
`scripts/e2e-coverage-baseline.json`。

## 判据（四个维度，逐条可机读）

| 维度         | 全集来源                                                                                              | 「已覆盖」判据                                                      | 棘轮语义                                                                                             |
| ------------ | ----------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------- |
| A 页面入口   | `src/router/index.ts` MainLayout 外壳叶子 path（复用 `route-source.ts` 唯一解析口径，脚本内同步复刻） | path 字面或末段 token（带定界符）出现在 `frontend/e2e/**/*.ts` 语料 | 页面必须全覆盖，**无豁免表**；新增页面未引用直接判红                                                 |
| B 共用组件   | `src/components/**/*.vue`（组件名=文件基名）                                                          | 组件名出现在 e2e 语料，**或宿主页面被语料触达**（DOM 交互已覆盖其渲染面，见脚本 `COMPONENT_HOST` 映射） | 未覆盖登记 `componentExempt`：有宿主未触达 = 真缺口（reason 指向宿主域）；无宿主（外壳/图表封装/内部演示件）= 判据边界（reason 写明非可补测缺口）。**只准缩**：已可引用的条目仍在表内 → 判红逼移除 |
| C 样式 token | `src/**` 含硬编码色（`#hex`/`rgb()`）且不在 `src/locales`、`src/styles`（token 定义源合法）的文件集合 | —                                                                   | 文件集合**只准减**：新出现的硬编码色文件不在基线 → 判红                                              |
| D 数据端点   | `scripts/route-snapshot.txt` 每个后端资源段（去 `/api/v1/erp` 前缀首段）                              | 资源段出现在 e2e 语料                                               | 未覆盖的登记在基线 `endpointExempt`（带 reason），**只准缩**                                         |

判定器地板（`--self-test`）：语料文件数 < 200 判红（防「解析不出 = 没这问题」假绿）；
「已覆盖仍在豁免表」「新增未覆盖组件」两类探针必须各命中一条，否则自证失败。

## 当前存量欠账（基线首版，2026-12-18）

- 页面：33 全部已引用（0 欠账）。
- 组件：31 个中 22 个经「宿主页面触达」判据确认已覆盖；**9 个真欠账**全是判据边界——外壳通用件（GlobalSearch/OfflineBanner/WorkspaceShell/MobileCardList）、图表基类（BaseChart/BarChart/LineChart，宿主为内部演示页 components-demo 不进 E2E）、通用件（AdvancedFilter/BatchActions），无业务宿主页面，渲染契约由已覆盖宿主页面/外壳间接兜住，reason 已逐条写明「非可补测缺口」。
- 样式硬编码：68 个文件登记在 `styleHardcodeBaseline`（含 `src/api/*.ts` 的色值、Chart 封装、各 view 散点），只准减。
- 端点资源段：144 个中 137 个被引用，**7 个欠账**（`behavior`/`cache`/`email-statistics`/`lock-status`/`optimize-inventory`/`stream`/`user-path`，多为安全/分析/系统内部端点）。

## 逐域补测顺序（下一批 PR，按「先清单门禁已通 → 逐域清零欠账」推进）

1. 图表封装域（BaseChart/BarChart/LineChart/PieChart）→ 视觉基线 + 渲染契约。
2. 色卡域（ColorCardGrid/IssueDetail/IssueForm/ColorItemEditor/PriceHistoryChart）→ 领用/批调价交互。
3. 外壳通用（GlobalSearch/MobileCardList/OfflineBanner/WorkspaceShell/AdvancedFilter/BatchActions/BarcodeScannerDialog）→ 关键交互 + 权限门。
4. 域专属（AfterSalesPanel/IssueRecordTimeline/CompleteDyeBatchDialog/ProcessFlow/QualityCheck/PasswordStrengthMeter/AiPredictionChart/PrintDocumentDialog）→ 按所属域单据链。
5. 样式 token：把 68 个硬编码色文件逐个迁到 `src/styles/theme.css` 的 design token，`styleHardcodeBaseline` 只减。
6. 端点 7 欠账：按 reason 归域补 CRUD/分页/导出/权限三分支。

每清掉一批，跑 `node scripts/check-e2e-coverage-ratchet.mjs --write` 收紧基线（已覆盖条目自动剔除），
主门禁 `--self-test` + 常规跑保持绿。逐域补测 PR 必须同时把对应欠账条目从基线移除。
