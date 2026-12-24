# 依赖与变更影响发现

产出技能：`dependency-impact-analyzer` + `graphviz`　生成日期：2026-11-26
图：`dependency-map.dot`（编译期分层）、`impact-map.dot`（五类震中爆炸半径）
机器可读：`dependency-graph.json`（层间边全量 + 环 + fan-in/out）、`contract-path-dependency.json`（客户端契约段，MP 轴已改名 `mpOffline`，小程序已下线）
清单：`violations.csv`（17 条，含分类与验证动作）
取证方式：静态抽取 `use crate::<layer>` 与路径字面量（工装 `F:/tmp/depgraph.cjs`、`F:/tmp/contractpaths.cjs`），未编译、未运行项目代码。

> **📌 小程序下线标记（2026-12-24）**：小程序已下线（用户裁定：项目只保留手机端与 Web 端）。下文凡以"小程序"为受测客户端的实测值与风险结论，均为下线前历史事实；`dependency-graph.json` 与 `contract-path-dependency.json` 中的 MP 轴已改名为 `mpOffline`/`mpOfflineFiles` 以标明已下线，不再是当前交付物口径。

## 分析粒度与遍历规则

- 粒度＝**后端模块层**（16 层）＋**资源段**（后端 301 段）。
- 边类型已分开：编译期 import（本图）≠ 运行时调用（见 `flow-order-to-cash.dot`）≠ 配置耦合（URL 段→权限键）。
- 遍历方向：从震中沿 import 出边与契约字面量向外；停止条件＝无直接引用，或到达跨进程边界（CI 门、浏览器运行时）即止，**不外推运行时行为**。

## 结论一：分层大方向是对的，`models` 是干净叶子

1160 个 `.rs` 抽出 50 条层间边。主链路符合预期：`main→bootstrap→routes→handlers→services→models`，其中 `handlers→services=169`、`services→models=328`、`services→utils=329` 是三条主干。

**`models` 层零出边**——338 个实体文件不依赖 services、不依赖 handlers、不依赖 middleware。这是这套单体最值钱的架构资产：365 个实体可独立演进、可当契约单一事实来源用。整改时不要破坏它。

## 结论二：24 条层级环全部经同 5 个枢纽，断两条即清大半

所有环都穿过 `{middleware, container, services, utils, handlers}`。按性价比排序的最小断环集：

1. **`services→container`（22 处）** —— 最反直觉的一条：领域服务反向引用装配容器。而 `container` 当初正是为**打破 `utils↔services` 环**而设（`lib.rs:8-9` 明确记着这个动机），结果它自己成了环的一部分（`container→services=1`，`services→container=22`）。断这条即消掉 `container↔services` 与经 container 的多数长环。
2. **`services↔middleware`（12 / 7 双向）** —— 业务层要的是请求上下文（当前用户、部门集合），不是中间件本体。改为参数注入即断 `middleware→services` 与 `services→middleware` 两侧。

另有三条独立小违规，与环无关但都是方向性错误：`services→handlers`（3）、`utils→middleware`（4）、`constants→utils`（1）。`utils` 是 fan-in 最高层（537），它反向依赖 middleware 会把环扩散到全仓——优先级不低于上面两条。

## 结论三：`container` 与 `middleware` 是两个耦合枢纽（设计内，但需要治理）

`handlers→container=183`、`handlers→middleware=173`、`routes→container=46`。这三条**不是违规**——handler 需要 AppState 句柄和鉴权上下文提取器。但它们是变更放大点：`AppState` 加删一个字段静态波及 ≥259 个引用点，且按本仓库既有教训，模型加列还要同步扫 `backend/tests/` 的 545 个测试文件构造点（历史上出过 E0063 漏改）。治理方向是按域拆窄接口，而不是继续加字段。

## 结论四（最有行动价值）：客户端契约高度不对称，且不对称会直接变成鉴权不对称（小程序已于 2026-12-24 下线，涉小程序部分为下线前历史事实）

实测触达面：**后端 301 个资源段，SPA 触达 92，小程序触达 19（下线前实测，小程序已于 2026-12-24 下线），两端共用仅 13 段；SPA 独有 79，小程序独有 6。**

这不是（下线前）"小程序功能少"那么无害。因为本项目的权限键**由 URL 段推导**（`middleware/permission.rs:212-223,318-364`，取 `api/v1/erp/{seg3}/{seg4}`），所以：

- 同一业务能力在两端走**不同端点** ⇒ 走**不同权限键** ⇒ 角色授权要按端点分别维护，一处漏配就是"一端能进、另一端不能进"或反向的权限漂移（原表述以小程序为其中一端，该端已于 2026-12-24 下线）。
- 已核实一例：`/users/*`（`routes/iam.rs:23-32`，含 `/users/me`）与 `/user/profile`、`/user/avatar`（`routes/mod.rs:247,251`）**同为"当前用户"职责，却落在 `users` 与 `user` 两个鉴权命名空间**。是否重叠待产品确认；若重叠应收敛为一个首段并重采角色权限基线。
- 小程序侧写法失控（小程序已于 2026-12-24 下线，此项随之作废）：自有常量 `BINGXI_PREFIX`（`libs/utils/apiGateway.js:32`）存在，但 **179 处硬编码 `/api/v1/erp/...` 全前缀**（对比 SPA 仅 11 处）。网关地址切换时会漏改。注意 `miniprogram-checks.yml` 的 `mp-endpoint-check.cjs` 正是按"任何 `/api/v1/erp` 调用点"对账——**硬编码本身是被门认过的，但绕过常量这件事没有门在管**。
- SPA 有 3 个被引用但在我抽到的后端字面量集合里找不到同名首段的段：`tracking`（`utils/monitor.ts`）、`performance`（`utils/performance.ts`）、`system`（`store/system.ts`）。**判定局限**：我的后端段集合来自 `.nest`/`.route` 字面量，不覆盖 `format!` 动态拼接，所以这三条是"待核"，不是"死端点"。

## 结论五：爆炸半径最大的三类改动

| 震中 | 静态波及面 | 必须同改 | 拦得住的门 |
| --- | --- | --- | --- |
| `models/status/` 词表 | 写入方 service（328 处 models import）→ 门控 → `utils/{sales,purchase}-status.ts`（未知 token 抛错）→ labelKey → E2E 断言 | 中英双侧 locale、e2e 断言原文 | `check-i18n.mjs`（缺键判负） |
| 实体字段名 / 信封 | `utils` fan-in 537、`models` 461；183 个 handler 用 `ApiResponse` | SPA 接口键（约 120 个 api 文件）、小程序 service 层（已下线） | `check-api-envelope.mjs`、`check-contract.mjs`、`vue-tsc` |
| 路由路径写法 | 权限键派生 + 后端 301 段 + SPA 92 段 + 小程序 19 段（下线前实测） | 三端调用点、白名单 `handlers/sales_return_handler.rs:40` | `route-snapshot.mjs --check`（须逐字节不变）、`check-api-paths.mjs`、`check-route-mount.mjs`、`mp-endpoint-check.cjs`（已下线） |

**Rust 侧限制（必须写进任何整改计划）**：后端类型面本地不可验证——禁止本地 `cargo build/test`，改 `models`/DTO 只能逐字段手写核对，`rustfmt` 只证明语法可解析。所以这三类改动的最终证据只能在 CI 全量 run 上取。

## 未证实与后续验证

1. `services→handlers` 那 3 处的具体调用语义（是复用返回构造还是真调业务逻辑）——决定它是 P1 还是可直接删。
2. `container` 是否已被 `dead-code-audit.yml`（周一 cron，strip `#![allow(dead_code)]` 后统计）判出未用字段。
3. 跨端 13 个共用段的**字段名是否也共用**——本分析只到资源段粒度，未到响应键粒度；键级对齐要按 `check-contract.mjs` 的输出逐段核。
4. SPA 独有的 79 个段里，哪些落在 `.monkeycode/docs/archives/2026-11/e2e-gap/e2e-coverage-gap-2026-11-10.md` 的"非业务链域"——两份清单交叉后才是"改动无 e2e 兜底"的真实集合。
5. 本图为编译期依赖，**不代表运行时调用**；运行时是否真按此方向调用，需要 CI 侧 trace 或 `/metrics` 数据佐证（当前无运行时观测证据）。
