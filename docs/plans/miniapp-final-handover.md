# 小程序阶段末交接（Task 13）

> 基线：工作树 `E:/work/bingxi/wt-miniapp-final-plan`，分支 `feat/miniapp-final-planning`，HEAD `f7cd2c98bb0185d110d47cc99365d7e5b6f29e90`。本文件只交接真实状态；未提交、未推送、未改 workflow、未做旧小程序下线。

## 1. 当前结论

- 整体状态：**BLOCKED / NOT ACCEPTED**。
- 可交接部分：阶段 1 平台底座、阶段 2 核心交易链路、阶段 3 消息通知切片、Task 1-3 共享组件/搜索/数据中心、Task 10-11 静态与审计骨架，以及本任务新增的 Task 12-14 交付物。
- 不可发布部分：阶段末全量运行时与真机验收、正式 AppID/灰度、TOTP 小程序路径、真实支付回调、RLS provisioning、风险接受签署均未闭环。

## 2. 已完成域与交付物

| 域 / 任务                | 状态                                | 交付物                                                                                  |
| ------------------------ | ----------------------------------- | --------------------------------------------------------------------------------------- |
| 阶段 1 平台底座          | 已合并                              | uni-app 骨架、契约 API、会话权限、后端微信登录与 CI 门禁（历史 PR #1404）               |
| 阶段 2 核心交易          | 已合并                              | 工作台、客户、产品/色卡、订单、收款、销售退货                                           |
| 阶段 3 消息通知          | 已合并                              | PR #1418 通知切片                                                                       |
| Task 1 共享组件          | 完成                                | `miniapp/src/shared/components/` 与契约基线                                             |
| Task 2 搜索域            | 完成                                | `miniapp/src/features/search/`                                                          |
| Task 3 数据中心          | 完成                                | `miniapp/src/features/data-center/`，BI 金额字符串化、`page-view` 权限登记              |
| Task 10 全量审计         | 静态骨架完成                        | `docs/plans/miniapp-phase4-page-audit.md`、覆盖锁与 `195-page-audit.spec.ts`            |
| Task 11 异常态/性能/安全 | 静态骨架完成                        | `StateView.vue`、`error-state.test.ts`、`performance-budget.test.ts`、安全审计台账      |
| Task 12 运行时           | 本机工具证据 + 用例骨架，未执行通过 | `miniapp/tests/e2e/phase4-full.spec.ts`、`E:/tmp/phase4-runtime-evidence.md`            |
| Task 13 交接             | 本文件                              | 必需检查配置待授权                                                                      |
| Task 14 产品裁定         | 台账完成，项目 BLOCKED              | `docs/plans/miniapp-phase4-decisions.md`、`miniapp/tests/unit/phase4-decisions.test.ts` |

## 3. 未完成项与阻断

| 项                               | 当前状态     | 阻断原因 / 下一步                                                                                                |
| -------------------------------- | ------------ | ---------------------------------------------------------------------------------------------------------------- |
| 195 页全量功能验收               | NOT ACCEPTED | 台账已有静态行，但缺真实运行时逐页证据；Task 12 未执行通过                                                       |
| 真实后端 + PostgreSQL 运行时 E2E | BLOCKED      | 本机缺 PostgreSQL、后端构建产物、`DATABASE_URL`、测试账号与 AppID/Secret；见 `E:/tmp/phase4-runtime-evidence.md` |
| 微信真机人工验收                 | BLOCKED      | 真实手机号授权、身份绑定、用户/绑定数量核对、TOTP 拒绝路径未执行                                                 |
| 正式新 AppID / 灰度              | BLOCKED      | 未取得正式号、灰度范围与切换时点授权；测试号不得替代                                                             |
| TOTP 小程序登录                  | BLOCKED      | 后端支持 TOTP/恢复码，小程序登录页未暴露第二因子；未裁定不绕过 2FA                                               |
| access_token 多实例              | BLOCKED      | 当前进程级 AppCache，多实例部署形态与分布式取号未裁定                                                            |
| 销售退货累计                     | BLOCKED      | 累计上限、多行/多批次支持与追溯规则未裁定                                                                        |
| BI 利润字段脱敏                  | BLOCKED      | 利润可见角色矩阵与脱敏阈值未裁定                                                                                 |
| 真实支付回调                     | BLOCKED      | 现有回调壳无业务状态；需商户凭证、渠道 SDK 与回调幂等授权                                                        |
| RLS provisioning                 | BLOCKED      | 非 superuser 运行角色、fail-closed 迁移与 ignored 真库用例执行未完成                                             |
| 风险接受                         | BLOCKED      | `docs/security/miniapp-dev-dependency-risk-acceptance.json` 保持 `pending`；不得代签                             |
| PR 必需检查                      | 待配置       | `miniapp-checks` 与 `miniapp-windows-build` 未设为必需；需当轮授权后配置                                         |

## 4. 回滚方案

1. 当前 `feat/miniapp-final-planning` 未推送、无对应 PR；如需回退，直接丢弃本地未提交改动，不向远端提交任何 Task 12-14 交付物。
2. 旧 `miniprogram/` 未改动、旧发布入口未删除；新小程序验收未通过前，业务继续走旧版，不进行切换。
3. 若已配置 PR 必需检查，验收未通过前不得合并；合并前必须补齐真实运行时证据与产品裁定授权。
4. 本机运行时证据只保存在仓库外 `E:/tmp/phase4-runtime-evidence.md`，不把截图、Cookie、手机号、Secret、token 写入仓库。

## 5. 交接红线

- 不把“用例已写”写成“运行时已通过”。
- 不用 skip、mock、放宽断言或伪造 CI 回读绕过 BLOCKED。
- 不改 `.github/workflows/**`、不改权限配置、不推送、不合并，除非当轮明确授权。
- 不删除旧 `miniprogram/`、旧静态门或旧发布入口；旧版下线不在本计划范围内。
