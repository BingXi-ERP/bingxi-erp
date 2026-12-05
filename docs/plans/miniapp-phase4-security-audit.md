# 小程序阶段4 异常态、性能与安全收口审计

> Task 11 静态收口台账。本文件记录异常态、性能预算与安全扫描的真实证据与放行状态；**未签署风险接受不得放行**。

## 1. 异常态收口

- 统一状态外壳 `miniapp/src/shared/ui/StateView.vue` 新增 `error` 入参：传入 `AppError` 时按错误码或真实 HTTP 状态码取差异化文案，硬失败不得退回"暂无数据"空态。
- 错误码到文案键的映射集中在 `miniapp/src/shared/api/client.ts::errorStateMessageKey`，覆盖 401/403/404/422/500 与后端字符串码；未知码显式落 unknown 文案，不做空态兜底。
- 文案中英双语已补齐：`miniapp/src/shared/i18n/zh-CN.ts` 与 `en-US.ts` 的 `stateView.errors.*`；`miniapp/src/shared/i18n/index.ts` 的 `MessageKey` 扩展为支持一级嵌套词表键。
- 回归：`miniapp/tests/unit/error-state.test.ts` 对 401/403/404/422/500 逐状态断言进入硬失败且不显示空态。

## 2. 性能与包体积预算

| 指标 | 实测值 | 预算 | 状态 |
| --- | --- | --- | --- |
| MINIAPP_SIZE totalKb=655 limitKb=2048 | 655 | 2048 | 通过 |

- 门禁口径：`scripts/ci/miniapp-checks.sh` 的 `record_gate size node scripts/ci/miniapp-check-size.mjs miniapp/dist/build/mp-weixin 2048`。
- 页面预算：`miniapp/src/pages.json` 当前声明 27 页，去重后 ≤ 195 页验收上限；逐页静态审计见 `docs/plans/miniapp-phase4-page-audit.md`。
- 回归：`miniapp/tests/unit/performance-budget.test.ts` 锁定门禁命令、页面预算与台账记录同口径。

## 3. 静态门与契约门结果

| 门禁 | 命令 | 实测结果 |
| --- | --- | --- |
| 契约 | `node scripts/ci/miniapp-contract-check.mjs --root miniapp/src --snapshot frontend/scripts/route-snapshot.txt` | MINIAPP_CONTRACT calls=64 failures=0 |
| 页面 | `node scripts/ci/miniapp-check-pages.mjs miniapp/src` | MINIAPP_PAGES declared=27 missing=0 |
| 架构 | `node scripts/ci/miniapp-architecture-check.mjs` | MINIAPP_ARCHITECTURE_OK |
| 源码安全 | `node scripts/ci/miniapp-source-scan.mjs` | MINIAPP_SOURCE_SCAN_OK（无 credential-literal / public-ip / bare-chinese-token） |
| 响应信封 | `node frontend/scripts/check-api-envelope.mjs` | 失配 0、未分类 0、已豁免 1、handler 符号未定义 0 |
| API 路径 | `node frontend/scripts/check-api-paths.mjs` | A 类 0，1 条功能缺口显式登记（`/system-update/backups/*` 后端无详情端点） |
| TS/Rust 契约 | `node frontend/scripts/check-contract.mjs` | 14 组映射、200 字段、0 错误、0 挂账 |

## 4. 依赖审计与风险接受

| 来源 | 结果 | 状态 |
| --- | --- | --- |
| npm audit（`node scripts/ci/miniapp-npm-audit.mjs`） | `{"info":0,"low":13,"moderate":20,"high":0,"critical":1,"total":34}`，productionBlockers=0，devBlockers=1；critical 包 `cross-spawn` 为 dev 依赖 | **BLOCKED**：dev 风险接受状态 pending、approvedBy/approvedAt 缺失、`packages` 未精确覆盖 `cross-spawn` |
| cargo audit | 由 CI 依赖审计 job 产出（`.github/workflows/ci-cd.yml` 审计 job / `vuln-scan-daily.yml` 每日扫描），本地不跑构建；以 CI 原始输出为准 | 待 CI 回读，本地不判定 |

风险接受台账：

| 项 | owner | evidence | status | blocker |
| --- | --- | --- | --- | --- |
| npm dev 依赖 `cross-spawn` critical 风险接受 | 待定 | `miniapp/test-results/miniapp-npm-audit.md`（由 `miniapp-npm-audit.mjs` 生成） | BLOCKED | 未签署风险接受，未覆盖精确包名与审批人 |

## 5. 放行结论

Task 11 的异常态、性能预算与静态/契约门收口证据已齐；因 npm dev 依赖 critical 风险未签署风险接受，**阶段末放行仍为 BLOCKED**。未签署风险接受前不得把该风险标记为已接受，也不得用放宽断言或跳过用例蒙绿。
