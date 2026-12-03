# Miniapp Phase 1 Acceptance

- 验收日期：2026-11-28
- 工作树：`E:/work/bingxi/wt-miniapp-rebuild`
- 基线 HEAD：`5e8b00c5a2d9adad1263278ee68d1fac4c71d563`（完整 40 位；重放前远端 `main`，不是 Phase 1 变更提交）
- 候选代码提交：见 PR #1404 的提交历史；验收 head SHA 以 GitHub 回读为准
- 总体状态：**BLOCKED / NOT ACCEPTED**
- 当前结论：**不可合并 main，不可发布**。最终复审的 8 项 findings 与残余波 F2/F3/F5/F6、E2E 路径触发缺口均已修复，并通过独立 scoped 复审；Vite 6.4.6 升级后的真实微信构建已在 CI 通过，主包 436KB，六个测试 Secrets 已配置，原生 PostgreSQL 已就绪，但运行时 E2E 与真机证据尚未闭环。

> 本文件不把“未运行”写成通过，不伪造 workflow run、制品、包体积或风险批准。勾选只在对应证据存在后更新。

### 2026-11-30 运行时登录口径修正

- CI 不再生成/上传开发者工具二维码，也不等待人工扫码。此前“未登录 profile 可启动 automator”的结论已作废：`LOCALAPPDATA` 覆盖未改变 CLI 实际使用的 `USERPROFILE`，本地测试复用了已登录默认 profile；真实 CI 日志明确为 `Login is required`。
- PR CI 已拆分为静态门与 Windows 后端/小程序构建检查；依赖登录态的 automator 运行时 E2E 仅在本机已登录的微信开发者工具中通过 MCP/automator 执行，不得用 skip、mock 或放宽断言冒充通过。
- 本机微信开发者工具 MCP 已验证 `loginExpired=false`、项目打开、登录页渲染、未登录工作台路由守卫、空账号真实 `/auth/login` 失败提示；完整业务 E2E 仍必须由真实后端证明。
- 本次静态门复验：43 files / 579 tests、contract 53/0、pages 21/0、architecture/source/size 均通过，`MINIAPP_SIZE totalKb=575 limitKb=2048`。总体状态继续为 **BLOCKED / NOT ACCEPTED**。

### 2026-12-01 Task 10-11 收口

- **Task 10（195 页功能对照与权限矩阵）**：生成逐页审计台账 `docs/plans/miniapp-phase4-page-audit.md`，共 225 行 = 当前声明页 27 + PR #1418 消息通知 3 + 旧小程序 195 页审计集。每行七列（page_path/feature/permission/data_source/action/exception_state/evidence）；因 Task 12 运行时与真机证据未产出，所有行保持 **NOT ACCEPTED**，不批量标绿。覆盖锁：`frontend/tests/unit/miniapp-page-coverage.test.ts` 断言声明页、PR #1418 页与旧 195 页逐页有行且无重复；`miniapp/tests/e2e/195-page-audit.spec.ts` 作为运行时验收夹具，缺 `MINIAPP_AUTOMATOR_WS` 时硬失败，不跳过。
- **Task 11（异常态、性能、安全收口）**：`StateView.vue` 支持 `AppError` 差异化硬失败文案，`client.ts::errorStateMessageKey` 按后端码/HTTP 状态映射，i18n 补 `stateView.errors.*`；`miniapp/tests/unit/error-state.test.ts` 锁 401/403/404/422/500 不落空态。性能预算 `MINIAPP_SIZE totalKb=655 limitKb=2048`，`performance-budget.test.ts` 锁定门禁与台账同口径。安全扫描与契约门实测见 `docs/plans/miniapp-phase4-security-audit.md`。
- **放行状态**：异常态、性能与静态/契约门证据已齐；npm dev 依赖 `cross-spawn` critical 风险接受未签署（状态 pending、approvedBy/approvedAt 缺失、包名覆盖不全），**阶段末仍为 BLOCKED / NOT ACCEPTED**。

### 2026-12-01 Task 12-14 阶段末证据更新

- 任务工作树为 `E:/work/bingxi/wt-miniapp-final-plan`，HEAD `f7cd2c98bb0185d110d47cc99365d7e5b6f29e90`，分支 `feat/miniapp-final-planning`；本轮只新增 Task 12-14 交付物，未提交、未推送、未改 `.github/workflows/**`。
- Task 12：已新增 `miniapp/tests/e2e/phase4-full.spec.ts`，覆盖当前 `pages.json` 已声明的 27 页真实运行时骨架（登录、工作台、客户、产品、订单、付款、销售退货/色卡/打印入口、搜索、数据中心、排行、错误态），并动态校验页面集合，防止新增页面静默漏覆盖。本机微信开发者工具 CLI 与 `islogin=true` 已取证；完整后端 + PostgreSQL E2E 因缺少数据库、后端构建产物、测试账号与 AppID/Secret 未执行。仓库外证据：`E:/tmp/phase4-runtime-evidence.md`。Task 12 仍为 **BLOCKED / NOT ACCEPTED**。
- Task 13：`docs/plans/miniapp-final-handover.md` 已建立阶段末交接骨架。`miniapp-checks` 与 `miniapp-windows-build` 尚未配置为 PR 必需检查；本轮未获当轮授权，不改 workflow、不回读伪造 CI 结论。
- Task 14：已新增 `docs/plans/miniapp-phase4-decisions.md` 与 `miniapp/tests/unit/phase4-decisions.test.ts`，逐项登记正式新 AppID、TOTP、access_token、销售退货累计、BI 利润字段、真实支付回调、RLS provisioning、风险接受；全部未取得当轮授权，状态保持 `BLOCKED`，并写明证据路径，不代签、不绕过 2FA/支付/权限。

## 1. 验收结论与阻断边界

| 类别         | 当前结论                                                             | 证据 / 下一步                                                                            | 负责人           |
| ------------ | -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- | ---------------- |
| 生产依赖安全 | 本次审计 `productionBlockers=0`，不代表代码无缺陷或验收通过          | 最终修复波 npm audit 分类报告；仍需新 HEAD 复扫与 scoped 复审                            | 小程序依赖维护者 |
| 开发依赖安全 | Vite 6.4.6 升级后 dev critical/high 均为 0                           | 本地审计 `high=0 critical=0`；风险接受文件保持未签署，但当前无需接受包                   | 安全负责人       |
| 本地质量     | Vite 升级后 typecheck、lint、Prettier、完整 Vitest、npm 审计门均通过 | 38 files / 520 tests；`npm ls` 无 invalid dependency；此前最终波与残余波证据保留         | 质量交付工程师   |
| 审计门       | **通过**                                                             | 退出码 0；`productionBlockers=0`、`devBlockers=0`、`devRiskStatus=pending`（无待接受包） | 安全负责人       |
| CI           | PR 运行静态门与 Windows 构建检查；运行时 E2E 为 local-only           | `miniapp-checks` 与 `miniapp-windows-build`；新 head 结论以 GitHub 回读为准              | 仓库维护者       |
| 运行时       | 本机 MCP 已验证登录态、项目打开、登录页与路由守卫                    | 完整业务 automator E2E 仍需本机真实后端与已登录开发者工具                                | 测试负责人       |
| 微信真机     | 真实手机号授权登录未验收                                             | automator 只覆盖拒绝授权/缺码路径；真实授权是人工发布门                                  | 产品/测试负责人  |
| 旧版保护     | `miniprogram/` 与 `.github/workflows/ci-cd.yml` 无 diff              | 本次 `git diff --name-only` 输出为空；旧版可部署性未重新构建                             | 仓库维护者       |

### 阻断判定

1. **代码侧最终复审已通过**：最终复审登记的 8 项 findings 及残余波 F2/F3/F5/F6、N1 均已修复，独立 scoped re-review 为 PASS（5/5 ADDRESSED），未发现新增 Critical/Important。
2. **Vite 风险已通过升级消除**：Vite 6.4.6 升级后本地 dev critical/high 为 0，审计门通过；风险接受文件仍保持未签署，但没有待接受包，不得伪造批准。
3. **运行时与真机证据未闭环**：真实 uni-app 微信构建、六个测试 Secrets、原生 PostgreSQL、迁移与后端启动已通过；当前 HEAD 的 Windows automator 与真实微信设备验收仍在进行。未完成前不得合并或发布。
4. 生产依赖 critical/high 不接受风险。若后续复扫出现生产 critical/high，必须升级、移除或隔离，不允许用 dev 风险接受覆盖。
5. 本任务已提交并推送至 `feat/miniapp-rebuild-phase1`，PR #1404 已创建；独立工作流尚未成为分支保护必需检查，仓库管理员仍须将两条工作流设为 PR 必需检查。

## 2. 最终复审 findings 与修复状态

最终复审结论为 **NO-GO**，共 1 Critical、6 Important、1 Minor；残余修复波补入 1 项 Important 触发缺口。下表只登记本地修复状态，不将其等同于复审通过；逐文件明细与剩余 concern 见 [final-fix-report.md](../../.superpowers/sdd/2026-11-27-miniapp-phase1-foundation/final-fix-report.md)，残余波原始输出见 [residual-fix-evidence.txt](../../.superpowers/sdd/2026-11-27-miniapp-phase1-foundation/residual-fix-evidence.txt)。

| ID  | 级别      | Finding                                                      | 当前修复状态                                                                      | 主要证据                                                                                                                                                              |
| --- | --------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| F1  | Critical  | 异步 auth guard 破坏 uni-app 同步 interceptor 契约           | scoped 复审通过                                                                   | guard 同步返回 options/false；验证后按原 method/options 重放；真实 interceptor 回调测试                                                                               |
| F2  | Important | npm audit 命令失败、畸形 JSON 或 metadata 计数不完整可能假绿 | scoped 复审通过                                                                   | 六个计数必填且为非负整数、total=各级之和、metadata 与漏洞明细对象逐级一致；反向覆盖 status=0/high=1/空明细、缺字段、非法数值和严重级错配                              |
| F3  | Important | dev 风险接受按包名放行，范围过宽                             | scoped 复审通过                                                                   | 包名、版本、安装节点、advisory URL/range/severity、scope 精确匹配；requiredEntries/acceptedEntries 双向差集为空；同包同版本多余 advisory 自证失败                     |
| F4  | Important | feature 边界与公开入口缺失，shared 反向依赖 auth             | scoped 复审通过                                                                   | 新增 `features/auth/index.ts`；shared UI 不再引用 auth；架构扫描自证与实际扫描通过                                                                                    |
| F5  | Important | 源码安全扫描缺失                                             | scoped 复审通过                                                                   | 仅真实 `src/shared/i18n/zh-CN.ts`、`en-US.ts` 豁免；`features/auth/zh-CN.ts` 含 secret/IP/裸中文夹具必须命中；self-test 与实际扫描通过                                |
| F6  | Important | 工作流缺少 Step Summary 或误记 PR merge commit SHA           | scoped 复审通过                                                                   | 两条工作流显式传 PR head SHA（非 PR 回退 github.sha）；静态摘要严格校验 HEAD_SHA，Windows 摘要记录构建范围与 local-only 边界；merge/head 不同与非法 HEAD_SHA 测试通过 |
| F7  | Important | 验收文档阻断描述过时                                         | scoped 复审通过                                                                   | 删除“唯一代码外阻断”等表述；登记 8 项 findings；保持 BLOCKED / NOT ACCEPTED                                                                                           |
| F8  | Minor     | 误称 CI Prettier 漏检 `shims-uni.d.ts`                       | scoped 复审通过                                                                   | `miniapp/*.ts` 已覆盖该 shim；删除错误说明，最终 Prettier 证据包含显式 shim 参数                                                                                      |
| N1  | Important | Step Summary 脚本路径触发缺口历史已修复                      | 当前静态门保留脚本路径触发；Windows 构建使用工作流内摘要，运行时 E2E 已移出 PR CI | 不伪造已删除工作流的通过结论                                                                                                                                          |

## 3. Phase 1 exit criteria 逐项验收

| #   | Exit criterion                                                                       | 状态                   | 本地证据                                                                                  | CI / 发布证据                                                           | 负责人 / 下一步                                               |
| --- | ------------------------------------------------------------------------------------ | ---------------------- | ----------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- | ------------------------------------------------------------- |
| 1   | 干净 checkout 可不经人工步骤运行 `miniapp-checks.yml` 与 `miniapp-windows-build.yml` | 部分通过               | 工作流存在；action 全量固定；YAML/actionlint 原生检查通过；干净 `npm ci` 已验证           | 新 head 的静态门与 Windows 构建结论待 GitHub 回读                       | 仓库维护者：以新 HEAD run 回读为准                            |
| 2   | 新应用可用密码与微信测试凭据登录，验证 `/auth/me` 并渲染工作台                       | 部分实现，未验收       | 单元测试覆盖会话与页面；密码 E2E 已定义；登录成功路径会回读 `/auth/me`                    | 本机 MCP 已验证登录页与路由守卫；密码运行时 E2E、真实微信手机号登录未跑 | 测试负责人：本机真实后端验收后执行人工微信验收                |
| 3   | API client、CSRF queue、error model、permission model、session store 有单元覆盖      | 本地与 CI 通过         | 完整 Vitest：43 files / 579 tests，全部通过                                               | 当前 `miniapp-checks` static 门覆盖                                     | 前端负责人：保持覆盖并接入 PR 必需检查                        |
| 4   | 契约门证明零旧端点、零旧分页键                                                       | 本地与 CI 通过         | `MINIAPP_CONTRACT calls=53 failures=0`；自证通过                                          | 当前 CI 同样执行 AST 契约门                                             | 前端负责人：新增端点必须继续通过 AST 契约门                   |
| 5   | 195 页后端缺口台账完整并已评审                                                       | 本地通过               | 195 pages / 4381 rows；重新生成与提交候选文件 `cmp` 一致；Task 9 已独立复审               | 无额外 CI 运行记录                                                      | 后端负责人：Phase 2 按域评审 `manual-review` 与缺口           |
| 6   | 后端小程序登录为增量实现，经 PostgreSQL 测试且不自动建用户                           | 代码完成，动态证据缺失 | migration 有 `(appid,openid)` 唯一键；测试覆盖未知手机号不建用户、重复绑定、唯一约束/外键 | Windows 构建只证明编译，不替代 Rust/PostgreSQL 集成测试                 | 后端负责人：在真实 PostgreSQL CI 中运行新增集成测试并记录结果 |
| 7   | 运行时 E2E 使用真实微信开发者工具、真实后端、真实 PostgreSQL，无 mock/拦截           | 本机待验收             | E2E 源码使用 automator；本机 MCP 登录态与页面验证通过                                     | PR CI 不执行登录依赖运行时；不得伪造通过                                | 测试负责人：本机真实后端与已登录开发者工具验收                |
| 8   | 旧 `miniprogram/` 在 Phase 4 切换前保持不变且可部署                                  | 本地部分通过           | 受保护路径无 diff                                                                         | 旧版未重新构建，可部署性无新证据                                        | 仓库维护者：保持旧版门禁与回退入口，Phase 4 再统一下线        |

## 4. Task 12 验收清单

| 验收项                                           | 状态                     | 证据与限制                                                                                   | 负责人 / 下一步                                       |
| ------------------------------------------------ | ------------------------ | -------------------------------------------------------------------------------------------- | ----------------------------------------------------- |
| `miniapp/` 在 CI 中完成微信构建                  | **CI 通过**              | 当前 HEAD `static` success；`DONE Build complete`                                            | CI 负责人：保持门禁                                   |
| TypeScript、ESLint、Prettier、单测、契约测试通过 | **本地与 CI 通过**       | 当前本地：43 files / 579 tests；typecheck、lint、Prettier 均通过                             | CI 负责人：保持门禁                                   |
| 契约门零 `/app-api`、`/oauth-api`、旧分页键      | **本地与 CI 通过**       | 当前本地：`calls=53 failures=0`；反向自证通过                                                | 前端负责人：持续门禁                                  |
| 页面检查零缺失                                   | **本地与 CI 通过**       | 当前本地：`MINIAPP_PAGES declared=21 missing=0`                                              | 前端负责人：新增页面同步 `pages.json`                 |
| 主包 ≤ 2048KB                                    | **本地与 CI 通过**       | 当前真实产物：`MINIAPP_SIZE totalKb=575 limitKb=2048`                                        | CI 负责人：持续监控包体积                             |
| 运行时 E2E 连接真实开发者工具、后端、PostgreSQL  | 本机待验收               | PR CI 已移除登录依赖运行时；本机 MCP 登录态与页面验证通过，完整业务 E2E 待执行               | 测试负责人：本机真实后端与已登录开发者工具验收        |
| 密码登录与 `/auth/me` 验证通过                   | 待执行                   | `smoke.spec.ts` 定义真实密码登录并断言工作台用户名；session store 回读 `/auth/me`            | 测试负责人：运行时确认                                |
| 微信登录仅匹配既有手机号且不创建 ERP 用户        | 人工待验收               | 后端测试已覆盖未知手机号不建用户；automator 不操作原生授权框                                 | 产品/测试负责人：真机授权并核对用户/绑定数量          |
| 身份绑定唯一约束由集成测试验证                   | 代码完成 / CI 待执行     | `miniapp_identity_unique_key_and_user_foreign_key_are_enforced` 直接插库断言重复键与外键失败 | 后端负责人：真实 PostgreSQL CI 证据                   |
| 195 页缺口台账完整且确定性生成                   | 本地通过                 | 195 / 4381，`cmp` 一致                                                                       | 后端负责人：Phase 2 域级评审                          |
| 无 Secret 或真实主机值被跟踪                     | 静态检查通过 / CI 待执行 | env 示例均为占位值；制品扫描器自证通过；未做全仓真实 Secret 鉴定                             | 安全负责人：复核 diff 与 CI 制品                      |
| 旧 `miniprogram/` 保持不变                       | 本地通过                 | 无 diff                                                                                      | 仓库维护者：Phase 4 前持续保护                        |
| 风险接受单独变更触发新 HEAD 审计门               | 静态通过 / CI 待执行     | 文件已加入 PR 与 main push 的 `paths`；YAML 解析通过                                         | 安全负责人：签署提交后以新 HEAD 的 run 与报告判定放行 |

## 5. 本地验证记录

原始输出：最终波 [final-fix-evidence.txt](../../.superpowers/sdd/2026-11-27-miniapp-phase1-foundation/final-fix-evidence.txt)；残余波 [residual-fix-evidence.txt](../../.superpowers/sdd/2026-11-27-miniapp-phase1-foundation/residual-fix-evidence.txt)。执行时间：2026-11-28；Node `v22.23.2`，npm `10.9.8`。

| 检查                | 命令                                                                                                                         | 结果                                                                                                                                  |
| ------------------- | ---------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------- |
| typecheck           | `npm --prefix miniapp run typecheck`                                                                                         | 退出码 0                                                                                                                              |
| lint                | `npm --prefix miniapp run lint`                                                                                              | 退出码 0                                                                                                                              |
| Prettier            | `npm --prefix miniapp exec -- prettier --check miniapp/src miniapp/tests miniapp/*.ts miniapp/*.json miniapp/shims-uni.d.ts` | 退出码 0；显式包含 shim                                                                                                               |
| 完整 Vitest         | `npm --prefix miniapp run test:run`                                                                                          | 38 files / 520 tests 通过，退出码 0                                                                                                   |
| 架构扫描 self-test  | `node scripts/ci/miniapp-architecture-check.mjs --self-test`                                                                 | `MINIAPP_ARCHITECTURE_SELFTEST_OK`，退出码 0                                                                                          |
| 架构实际扫描        | `node scripts/ci/miniapp-architecture-check.mjs`                                                                             | `MINIAPP_ARCHITECTURE_OK`，退出码 0                                                                                                   |
| 源码扫描 self-test  | `node scripts/ci/miniapp-source-scan.mjs --self-test`                                                                        | `MINIAPP_SOURCE_SCAN_SELFTEST_OK`，退出码 0                                                                                           |
| 源码实际扫描        | `node scripts/ci/miniapp-source-scan.mjs`                                                                                    | `MINIAPP_SOURCE_SCAN_OK`，退出码 0                                                                                                    |
| npm audit self-test | `node scripts/ci/miniapp-npm-audit.mjs --self-test`                                                                          | `MINIAPP_NPM_AUDIT_SELFTEST_OK`，退出码 0                                                                                             |
| npm audit gate      | `node scripts/ci/miniapp-npm-audit.mjs`                                                                                      | **退出码 0**；`productionBlockers=0`、`devBlockers=0`、`devRiskStatus=pending`（当前无待接受包）                                      |
| 静态门 self-test    | `bash scripts/ci/miniapp-checks.sh --self-test`                                                                              | `MINIAPP_STATIC_SELFTEST_OK`，退出码 0                                                                                                |
| 契约实际检查        | `node scripts/ci/miniapp-contract-check.mjs --root miniapp/src --snapshot frontend/scripts/route-snapshot.txt`               | `calls=37 failures=0`，退出码 0                                                                                                       |
| 页面实际检查        | `node scripts/ci/miniapp-check-pages.mjs miniapp/src`                                                                        | `declared=13 missing=0`，退出码 0                                                                                                     |
| Step Summary 单测   | `npm --prefix miniapp run test:run -- tests/unit/ci-step-summary.test.ts tests/unit/task11-ci-security.test.ts`              | 16 tests 通过，退出码 0；摘要 8 条覆盖成功/失败、缺失/畸形报告、merge/head 不同与非法 HEAD_SHA；工作流 8 条覆盖 head 传参与 E2E paths |
| action pinning      | `node scripts/ci/check-action-pinning.mjs`                                                                                   | `hard=0`，退出码 0                                                                                                                    |
| YAML 解析           | 使用仓库现有 `yaml` 依赖解析两条工作流                                                                                       | 两条均 `YAML_OK`，退出码 0                                                                                                            |
| Node 语法           | 对 `scripts/ci/miniapp-*.mjs` 执行 `node --check`                                                                            | 全部退出码 0                                                                                                                          |
| Bash 语法           | `bash -n scripts/ci/miniapp-checks.sh scripts/ci/start-miniapp-e2e-backend.sh`                                               | 退出码 0                                                                                                                              |
| 保护路径            | `git diff --name-only -- miniprogram/ .github/workflows/ci-cd.yml`                                                           | 空输出，退出码 0                                                                                                                      |

Vite 6.4.6 升级后的审计摘要：`{"info":0,"low":13,"moderate":20,"high":0,"critical":0,"total":33}`；`npm ls --all --long --json` 通过。详细分类见 [npm audit 报告](miniapp-npm-audit.md)。

验证边界与注意事项：

- 本次完整 Vitest 是用户明确授权的本地例外；常规开发仍以 CI 为最终证据。
- Vite 升级后已执行 `npm ci`（含 postinstall）、`npm ls`、typecheck 与 lint，均通过；另已验证 manifest 前置生成、AppID 环境注入和 Vite ESM 配置加载。本地未执行 uni-app 构建、Rust 编译/测试、dev server、automator 或任何运行时 E2E；真实 uni-app 构建已由当前 HEAD 的 CI 验证。
- `scripts/ci/miniapp-checks.sh` 的 `miniapp/*.ts` 已覆盖 `miniapp/shims-uni.d.ts`；本轮 Prettier 还显式列出该 shim，不存在 CI 漏检结论。
- 当前 HEAD 的 CI 已生成真实微信构建产物并登记主包 436KB；自证夹具的 2 KB 不作为产物证据。
- 最终修复波首轮完整 Vitest 暴露 3 个测试侧过期断言：两处仍期待旧中文错误文案，一处 upload step 文本切片吞入后续 `if: always()` 摘要步骤。已修正文案断言与 step 边界，未修改生产行为；随后完整套件通过。
- 实际契约扫描另暴露判定器把 TypeScript `CaseBlock.clauses` 误当 `statements` 的工具缺陷；已按真实 AST 结构修复，并同时加入 Vitest 回归与静态门 self-test，实际扫描恢复 `calls=37 failures=0`。
- Vitest 有 Vite CJS Node API 弃用警告，未影响 309 条用例；CI 应继续观察。
- 残余波 F2 的 metadata 计数对象与 `npm audit` 的 vulnerability 明细对象逐级对账；报告行按安装节点展开，节点行数可以与 metadata total 不同。F3 增加 advisory entry 双向差集；F5 收紧 i18n 路径并加入 feature 伪 locale 反向夹具；F6 增加 PR head 优先与非法 HEAD_SHA 拒绝测试；N1 补入 E2E 摘要脚本路径触发。

## 6. CI 证据登记

| 字段             | `miniapp-checks.yml`                                             | `miniapp-windows-build.yml`                                                    |
| ---------------- | ---------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| 工作流           | [miniapp-checks.yml](../../.github/workflows/miniapp-checks.yml) | [miniapp-windows-build.yml](../../.github/workflows/miniapp-windows-build.yml) |
| head SHA         | 以 PR #1404 最新回读为准                                         | 以 PR #1404 最新回读为准                                                       |
| Workflow run     | `miniapp-checks`                                                 | `miniapp-windows-build`                                                        |
| Job / conclusion | `static`：新 head 待回读                                         | `windows-build`：新 head 待回读                                                |
| 主包体积         | 以静态门真实产物为准                                             | 以 Windows 构建真实产物为准                                                    |
| 运行时 E2E       | 不适用                                                           | 不在 PR CI 执行；本机已登录开发者工具验收                                      |
| 制品路径         | `miniapp-npm-audit-report`                                       | 无运行时制品；本机证据单独保存并脱敏                                           |

此外必须在现有 Rust CI 中记录新增后端集成测试的 PostgreSQL job 名称、run URL、head SHA 与 conclusion。不得用 Windows 构建成功替代数据库集成测试或运行时验收证据。

## 7. 发布阻断与人工验收

### 7.1 风险接受签署

Vite 6.4.6 升级后，生产树与 dev/build/test 树的 critical/high 均为 0，当前没有需要接受的包。[风险接受 JSON](../security/miniapp-dev-dependency-risk-acceptance.json) 保持 `pending`、未签署，不构成批准。

若后续复扫出现新的 dev critical/high，安全负责人须审阅 [npm audit 报告](miniapp-npm-audit.md) 并确认：

- 仅覆盖 dev/build/test 树，不覆盖生产依赖；
- 风险包清单精确覆盖当前及复扫后的全部 dev critical/high；
- dev server 仅绑定回环、仅处理受信输入，不使用 `/__open-in-editor` 处理外部输入；
- 签署人、签署时间、到期时间与缓解措施真实有效。

Task 12 不代签、不把 `pending` 伪改为 `approved`。新风险出现时必须重新评估，不能沿用本次清零结论。

`docs/security/miniapp-dev-dependency-risk-acceptance.json` 已加入 `miniapp-checks.yml` 的 `pull_request.paths` 与 `push.paths`。因此，单独签署该文件也会产生新的候选 HEAD，并在 PR 或推送到 `main` 时触发新的审计门。必须登记并审查该新 HEAD 的 workflow run、`static` job conclusion 与 npm 审计报告；签署前 HEAD 的通过结果不得复用为新 HEAD 证据。审计仍失败时，后续静态步骤不会执行，其他本地检查也不能替代该门。

### 7.2 真实微信登录人工步骤

1. 在微信公众平台配置测试 AppID，并在开发者工具中导入 `miniapp/dist/build/mp-weixin`；禁止用 `touristappid` 代替运行时测试号。
2. 确认测试 AppID 与后端 `MINIAPP_APPID` 完全一致，`MINIAPP_SECRET` 来自同一测试号；不得复用 `WECHAT_MP_APPID/WECHAT_MP_SECRET`。
3. 在 ERP 中准备一个已存在、启用、无 TOTP 阻断的测试用户，其 `users.phone` 等于测试微信号真实授权手机号；记录验收前用户总数。
4. 真机点击“微信登录”，在原生授权框同意手机号授权。
5. 确认进入工作台且用户名与既有 ERP 用户一致；确认会话回读 `/auth/me` 成功。
6. 在数据库确认 `miniapp_identity` 新增且仅新增一条 `(appid,openid)` 绑定，`user_id` 指向既有用户；ERP 用户总数不变。
7. 退出后重复登录，确认复用同一绑定，不产生重复身份记录。
8. 使用未匹配手机号的测试微信账号重试，确认登录失败、停留登录页、不创建用户、不产生绑定。
9. 拒绝手机号授权，确认显示错误并停留登录页，不进入工作台。
10. 保存脱敏截图、时间、AppID 标识、后端 trace_id、用户/绑定数量核对结果；禁止保存 Secret、Cookie、手机号明文或 token。

### 7.3 CI 构建与本机运行时验收

1. PR #1404 已创建，`miniapp-checks` 与 `miniapp-windows-build` 由该 PR 触发；不得仅手动运行旧分支或伪造 run。风险接受签署提交也必须通过 PR 路径触发，并以新候选 HEAD 的审计结果为准。
2. Windows 构建工作流只要求 `MINIAPP_TEST_APPID`；其余五个测试 Secrets 仅供本机运行时使用，不得写入仓库。
3. `MINIAPP_TEST_APPID` 必须符合 `wx` + 16 位十六进制格式；本机 automator 与真实微信登录人工验收同样必须使用该测试号，不能用 `touristappid` 代替。
4. PR CI 审查静态门、Windows Rust release 构建、uni-app 微信构建和包体积；不得把构建成功写成运行时验收通过。
5. 本机运行时审查 PostgreSQL、迁移、后端 readiness、已登录开发者工具、automator 与业务用例日志，并保存脱敏证据。
6. 将 `miniapp-checks` 与 `miniapp-windows-build` 设为 PR 必需检查；运行时和真机阻断解除前不得合并或发布。

## 8. Phase 2 交接与后端缺口

Phase 2 范围：工作台、订单列表/详情/建单/收款/打印、客户管理、商品与色卡、销售退货，并同步补齐后端端点、字段、权限与测试。

[195 页后端缺口台账](miniapp-backend-gap-ledger.md) 当前统计：

| existing | missing | legacy | manual-review | 总行数 |
| -------: | ------: | -----: | ------------: | -----: |
|     1490 |       7 |   2623 |           261 |   4381 |

解释与治理要求：

- `legacy` 只表示旧 `/app-api` 或 `/oauth-api` 调用，不能直接解释为新后端“已有”或“缺失”；必须先映射到真实业务能力。
- `missing` 是路由快照中未注册的候选缺口，仍需人工复核动态路径与替代端点。
- `manual-review` 的请求字段、响应字段与权限不能由静态调用可靠推导，进入具体业务域时逐项对照 Rust DTO、状态词表、数据范围和审计要求。
- 每个 Phase 2 后端新增能力必须同时具备 handler、service、权限码、数据范围、审计、OpenAPI 注解、migration（如需要）和真实 PostgreSQL 集成测试。
- 无真实后端承载的页面不得进入新小程序，不得以假数据、空成功或 404 占位绕过。
- 台账是静态盘点，不等同于 195 页功能验收；全量功能对照属于 Phase 4。

## 9. 已知限制（不改变上述阻断结论）

- 正式 AppID 尚未配置；测试号验收不能替代正式号真机验收。
- 真机微信手机号授权无法由当前 automator 可靠操作，因此保留人工发布门。
- Windows 冷编译、微信开发者工具静默安装与 120 分钟 job 上限尚未完成端到端实测量。
- 剩余 moderate/low 漏洞已分类，但需随工具链升级持续治理；它们本次不作为 critical/high 门禁放行理由。
- 当前英文文案尚未展开；中文默认与后续多语言结构是 Phase 1 口径，不据此声称全量多语言验收完成。
- 旧 `miniprogram/` 未改动，但本次没有重新构建旧版，因此只证明“未改”，不证明“重新可部署”。

## 10. 阶段 3 消息/通知切片：Task 5 交付记录

### 10.1 范围与结论

- 复验时间：2026-12-01（本机 UTC+08:00）。工作树 `E:/work/bingxi/wt-miniapp-phase3`，分支 `feat/miniapp-phase3-notifications`。
- 规格：[阶段 3 消息/通知设计](../superpowers/specs/2026-11-30-miniapp-phase3-notifications-design.md)；计划：[阶段 3 消息/通知实施计划](../superpowers/plans/2026-11-30-miniapp-phase3-notifications.md)。
- 本次仅交付 Task 5 Step 1 运行时用例源码、Step 3 完整静态门和 Step 4 验收记录；静态收集到 9 条通知运行时用例，不代表执行通过。
- **本机 MCP 待重连验收，完整业务 E2E 未执行**。本次未连接开发者工具、未验证 `loginExpired=false`、currentPage/pageStack、WXML、截图或真实 `wx.login` code；不沿用阶段 1 的历史证据冒充本切片证据。
- 总体状态继续为 **BLOCKED / NOT ACCEPTED**，不得合并或发布。消息/通知只是阶段 3 的一个切片，不据此宣称阶段 3 或阶段 4 完成。
- 未执行 push、创建/更新 PR 或合并；未生成计划中的仓库外 PR 正文源 `E:/tmp/pr-phase3-notifications-body.md`。指定任务报告是唯一获准写入主工作树的文件。

### 10.2 提交与保护范围

本切片代码以 `901ac3d2129678b827d8a510c77d19341340dd8e` 为基线；本轮静态复验的源码 HEAD 为 `53d4d322f551bcc673109552d74dba51ad1663da`，加上本次新增的 `miniapp/tests/e2e/notifications.spec.ts`。本记录与运行时用例由后续 `test(miniapp): 补齐消息通知运行时验收证据` 提交承载，最终完整 SHA 登记在 Task 5 报告中；本地结果不是该提交的 CI 结论。

| 范围 | 提交 | 说明 |
| --- | --- | --- |
| 后端安全与契约 | `7715df398`、`e4ab60b0a` | 精确通知已读权限、状态推进、OA 读者可见性及查询类型收口 |
| 共享契约与富文本 | `aab10f47a`、`e279e95f6` | 通知/OA schema、词表、安全富文本与 href 标签边界 |
| 数据服务与并发 | `3f96d9b0b`、`07207739f` | 真实 service、composable、旧请求防覆盖 |
| 页面与未知态 | `587ca694e`、`cc0d51971` | 三页、导航、未读回读失败保留未知态 |
| 静态门发现的源码修复 | `53d4d322f` | 工作台通过通知 feature 公开入口导入 service，未放宽架构判定器 |

相对上述基线，`miniprogram/` 与 `.github/workflows/ci-cd.yml` 的 `git diff --name-only` 均为空。本任务没有改后端 URL、权限配置或 CI 工作流；角色权限只在将来实际运行用例时为新建的专用测试角色设置。

### 10.3 静态验证证据

命令均在指定工作树执行；完整静态门是本任务明确授权的本地例外（包含 Vitest 和微信构建），不是允许启动本地后端或运行业务 E2E。

| 检查 | 本次结果 | 边界 |
| --- | --- | --- |
| 干净生成清单起点 | 执行 `rm -f miniapp/src/manifest.json`，随后 `MINIAPP_SKIP_INSTALL=1 npm --prefix miniapp run check:static` | 不重装依赖；manifest 为生成文件，不提交 |
| TypeScript / ESLint / Prettier | 全部退出码 0 | 覆盖新 E2E 源码，但不执行其测试钩子 |
| 完整单元/契约测试 | **48 files / 728 tests passed** | 默认 Vitest 只包含 unit/contract，不包含运行时 E2E |
| API 契约 | `MINIAPP_CONTRACT calls=62 failures=0` | 通知 `data.list` 与公告 `data.items` 分别建模 |
| 页面 | `MINIAPP_PAGES declared=24 missing=0` | 消息中心、列表、详情三个新页面均已注册 |
| 架构 / 源码 | `MINIAPP_ARCHITECTURE_OK`、`MINIAPP_SOURCE_SCAN_OK` | 首次架构门发现工作台跨 feature 内部导入，修正 import 后完整复跑通过 |
| 微信构建 / 包体积 | `DONE Build complete.`；`MINIAPP_SIZE totalKb=684 limitKb=2048` | 真实静态门产物；未在开发者工具打开，不是运行时证据 |
| 完整静态门 | **`MINIAPP_STATIC_GREEN`，退出码 0** | 不覆盖 npm audit 或远程 CI，不能据此声称新 HEAD CI 全绿 |
| 路由快照 | `node frontend/scripts/route-snapshot.mjs --check` 退出码 0，**1852 条端点逐字节一致** | 没有重写快照 |
| Rust 格式 | backend 下全部 **1983 个跟踪 `.rs` 文件 / 20 批 / 0 失败** | `rustfmt --check --edition 2024 --config-path backend/rustfmt.toml`，每批最多 100 文件；不代表 Rust 类型或 PostgreSQL 集成测试通过 |
| 运行时用例收集 | `vitest list --config vitest.e2e.config.ts tests/e2e/notifications.spec.ts --json` 退出码 0，**9 条** | 仅收集，beforeAll、HTTP、PostgreSQL 和 automator 均未运行 |

Rust 命令适配记录：计划原文根目录 `cargo fmt --all --check` 因根目录没有 `Cargo.toml` 退出 1；加 `--manifest-path backend/Cargo.toml` 后因 Windows `os error 206` 退出 1。没有删除检查范围或更改格式配置，而是按仓库 Windows 约定对 backend（含 migration）的全量跟踪 Rust 文件分批检查，最终 0 失败。

最终完整复跑前曾出现一次既有基础设施测试失败：`tests/unit/automator-startup.test.ts` 的 `re-enables the service port after first-run user data migration` 在 15000ms 内未读到 `.ide`，该轮为 727 passed / 1 failed，未进入后续门。日志只有 `IDE launch count: 1`；结合该夹具的 200ms warmup 及启动脚本杀进程后仅重启一次的流程，证据指向 Windows 子进程启动/首次迁移夹具的时序竞争，未据此宣称根因已完整实测或修复。未修改测试源码、断言、超时或重试设置；同一场景定向复测为 1 passed（其余 23 条因定向筛选未选中，非完整门通过），随后单独完整复跑为 48 files / 728 passed、`MINIAPP_STATIC_GREEN`。该历史间歇失败仍登记为 concern，不用最终成功抹去失败事实。

未消除的工具链警告如实保留：既有组件单测的 `Failed to resolve component: picker`，以及 Zod 的两处 Rollup 注释位置警告；本任务未抑制警告，也不把这些警告描述为已修复。静态门退出码为 0 不等于无警告。

### 10.4 运行时用例与执行前置条件

`miniapp/tests/e2e/notifications.spec.ts` 定义以下 9 条用例，**全部未执行**：

1. 真实密码登录后点击工作台消息入口，中心未读数等于完整分页读取的 UNREAD 列表数量，中心卡片与真实第一页一致。
2. 打开唯一测试未读通知详情，以 PostgreSQL `status=READ` / `read_at`、后端列表及返回中心角标共同证明自动已读；不把详情返回的旧快照误判为失败。
3. 点击列表删除按钮并操作原生确认框，核对 PostgreSQL `DELETED`、后端全分页列表消失、UI 卡片消失、未读数递减且不增加。
4. 无 `oa-announcements:read` 的专用角色看不到公告 tab，真实 OA 列表请求为 403。
5. 普通读者读取真实存在的草稿详情为 404，且草稿不在其列表中。
6. `ALL` 对两个不同部门/角色的普通读者均可见，列表与详情一致，命中读者的小程序公告详情可渲染。
7. `DEPT` 对命中部门读者可见；未命中读者列表无该 ID、详情为 404。
8. `ROLE` 对命中角色读者可见；未命中读者列表无该 ID、详情为 404。
9. `CUSTOM` 对指定用户可见；其他读者列表无该 ID、详情为 404。

执行前必须人工确认：

- 微信开发者工具 MCP 已重连且已登录；导入本切片真实 `miniapp/dist/build/mp-weixin` 产物，使用真实测试 AppID，完成登录态、页面栈、WXML、截图和 `wx.login` code 的脱敏取证。
- 后端运行在隔离、已迁移的 PostgreSQL 测试库上；事件通知服务已启用。禁止连接生产或业务共享环境：发布 `ALL` 公告会真实通知该测试库的所有用户。
- 配置 `E2E_BASE_URL`、`E2E_USERNAME`、`E2E_PASSWORD`、`MINIAPP_AUTOMATOR_WS`，与既有 E2E runner 一致。管理员凭据只用于真实 API 创建唯一测试角色、部门、用户、通知及公告；不修改既有角色权限。小程序构建使用的 API origin 必须与此后端相同。
- 另配置 `E2E_NOTIFICATION_DATABASE_URL`，指向同一个数据库；数据库名必须以 `_test` 结尾，PATH 中必须有 `psql`。用例以只读 psql 查询 PostgreSQL 版本、用户落库及通知状态；连接凭据不进入日志、命令参数或仓库。前置条件缺失直接失败，不 skip、不回退 SQLite。
- 每次运行使用 UUID 隔离用户/角色/部门/标题；列表完整翻页、校验分页与 ID 去重，不假设共享列表只有一行。不使用网络路由拦截、`wx.request` mock、伪登录或伪响应；删除操作使用 automator 原生确认框，不 mock 弹窗。
- 测试数据保留在隔离测试库以供失败诊断，日志记录 runId 与实体 ID，由测试负责人后续清理；此行为不是业务数据清理授权。MCP 重连并完成上述准备后，通知定向执行命令为从 `miniapp/` 运行 `node node_modules/vitest/vitest.mjs run --config vitest.e2e.config.ts tests/e2e/notifications.spec.ts`；全量入口仍为 `npm --prefix miniapp run test:e2e`，本次两者均未执行。

### 10.5 仍未完成的验收

- **本机 MCP 待重连验收，完整业务 E2E 未执行**；9 条运行时用例只有源码及静态收集证据，原生确认框和真实 UI 行为尚未实测。
- 自审核对已安装的 `miniprogram-automator/out/Page.js`：`Page.waitFor(string)` 等待的是元素选择器，不是路由。既有 `tests/e2e/automator.ts` 的登录/工作台 helper 把路由字符串传入该方法，本次通知用例不复用这些 helper，而是单独断言真实 currentPage/pageStack，再等待元素；既有 smoke、微信登录、销售退货用例未在本任务扩展修复。后续运行全量 `test:e2e` 前需单独处理该历史基础设施问题，不能让它阻断后把通知用例记为已执行。
- 当前最终 head 的 `miniapp-checks`、Windows Rust/微信构建及后端 PostgreSQL 集成测试 CI 均待授权推送后取证；没有 workflow run 或远程全绿声明。
- 真机微信手机号授权、正式 AppID、全量权限矩阵、异常态、195 页对照、性能、安全及发布验收仍未完成。
- 阶段 3 的数据中心、需求、营销、个人中心族、设置/设备、搜索/注册及阶段 4 的全量验收继续按后续切片推进。
