# 架构可视化产物索引

生成日期 2026-11-26　对象 `E:\work\bingxi\repo1`（github.com/BingXi-ERP/bingxi-erp）工作树 `main`
产出技能：`explore` 路由 → `system-modeler` / `flow-visualizer` / `dependency-impact-analyzer` / `risk-quality-reviewer`，基座 `c4model` + `graphviz`

> **📌 2026-12-11 更新**：本批 9 支 PR（#1442–#1450）已 squash 合入 main（顶端 `73491a57f`），
> open PR 归零。本目录为 2026-11-26 时点的架构评审/取证快照，未随该批重生成；
> 文件计数与结构结论请以最新 [INDEX.md](../INDEX.md) 项目状态行与
> [ARCHITECTURE.md](../ARCHITECTURE.md) 为准。
## git 状态（2026-11-26 实测更正）

`.monkeycode/` **是受跟踪目录**（`git ls-files .monkeycode` = 196 个文件）；本目录以
**未跟踪新目录**形态存在：`?? .monkeycode/docs/architecture/`，**未 commit、未 push**。
若要入库需显式 `git add .monkeycode/docs/architecture`（禁止 `git add -A`，见 AGENTS.md）。

工作区另有 1211 个文件被 `git status` 标为 M，但那是 `core.autocrlf=true` 的**行尾伪脏**——
`git diff --numstat` 与 `git diff --ignore-cr-at-eol --numstat` 都只报 **4 个真实改动文件**，
且全在 `.monkeycode/docs/`（`MEMORY.md` + 3 份治理文档），**backend/frontend 源码面零真实改动**，均非本轮所改。

⚠ 连带影响：下表"与既有文档的关系"里提到的 `ARCHITECTURE.md`、`INTERFACES.md`、`TECHNICAL_DEBT_REPORT.md`
都是**受跟踪文件**，为其加废弃指引属改仓库内容，本轮**未动**，需你点头才改。


## 产物清单

| 文件 | 回答什么 | 权威级别 |
| --- | --- | --- |
| `system-model.structurizr.dsl` | 系统是什么、边界在哪、谁在用（L1 上下文 / L2 容器 / L3 后端组件） | **C4 单一事实源** |
| `system-model.architecture-understanding.md` | 怎么读这套模型、已确认结构、被推翻的旧说法、未知项 | 说明 |
| `system-model.evidence.md` | 规模实测台账、节点/边证据、状态词表证据、待验证清单 | 证据索引 |
| `capability-map.dot` | 55 个后端挂载点归成 11 个业务能力域，域间业务流 | 图源 |
| `flow-order-to-cash.dot` | 销售订单→出库→应收→对账端到端（UI 证据与后端行为分离） | 图源 |
| `lifecycle-states.dot` | 9 类单据状态全景 + 流转证据强度 + 状态机四范式 | 图源 |
| `flow-evidence.md` / `flow-risks-and-gaps.md` | 每条实线边的动作路径证据 / 未证实步骤与失败路径 | 证据 + 缺口 |
| `dependency-map.dot` | 后端 16 层编译期依赖，实测边权与 24 条层级环 | 图源 |
| `impact-map.dot` | 五类高危震中的变更爆炸半径与拦得住的门 | 图源 |
| `dependency-graph.json` / `contract-path-dependency.json` | 机器可读全量（层间边、环、fan-in/out、三端契约段） | 可 diff 基线 |
| `violations.csv` | 17 条依赖/契约违规，含分类、计数、证据、验证动作 | 清单 |
| `dependency-impact-findings.md` | 依赖结论：哪些是真违规、断环最小集、契约不对称意味着什么 | 发现 |
| `architecture-review.md` | 架构评审：8 项 P1 + 9 项 P2，与既有文档对账 | 评审 |
| `risk-map.dot` | 风险 × 受影响要素 × 缓解门，标出 ⛔ 无门可拦项 | 图源 |
| `quality-scenarios.md` | 15 条质量属性场景（刺激→期望→判定→验证） | 场景 |
| `remediation-plan.md` | 四波整改次序 + 明确不做 | 计划 |
| `business-readiness-findings.md` | 智能体能否安全在此库工作（BAF 五维） | 就绪度 |
| `deployment-topology.dot` | 跑在哪、怎么发布、怎么被验证（与逻辑视图分离） | 图源 |

## 建议阅读顺序

1. `system-model.architecture-understanding.md`（建立边界与"哪些是已确认"的判断力）
2. `capability-map.dot` → `flow-order-to-cash.dot` → `lifecycle-states.dot`（业务视角）
3. `dependency-map.dot` → `violations.csv` → `dependency-impact-findings.md`（改动前看这里）
4. `architecture-review.md` → `risk-map.dot` → `remediation-plan.md`（评审与排期）
5. `deployment-topology.dot`、`quality-scenarios.md`、`business-readiness-findings.md`（专项按需）

## 怎么看图

- **Structurizr DSL**：用 Qoder 的 Structurizr DSL 查看器打开 `.dsl`，可见 SystemContext / Containers / BackendComponents 三视图。`Inferred`=橙虚线框，`Unknown`=红虚线半透明——样式即置信度。
- **DOT**：用 Qoder 的 DOT 格式查看器，或任意 graphviz 环境 `dot -Tsvg x.dot -o x.svg`。全部密集图已按插件规范设 `rankdir=TB`。
- **源优先**：`.dsl` / `.dot` 是可维护源，SVG/PNG 只是派生产物；要改事实请改源文件。

## 置信度与取证政策

- 高置信＝装配点/清单/路由注册/依赖声明等直接代码证据；中＝多信号一致无直接确认；低＝仅命名或目录推知；未知＝刻意留空。
- 结构证据 ≠ 行为证据：字段、枚举、外键只证明数据形状，不证明动作发生。生命周期与流程图中，**实线边必须有动作路径**（service/workflow/迁移/测试），否则画成虚线并标注为待验证。
- UI 证据 ≠ 后端效果：表单、路由、视图只证明"可提交"，持久化与状态迁移单列为 unknown。
- 本项目为**单租户**（已明确删除且不恢复租户隔离），任何产物与整改项都不得把"缺多租户"当风险。

## 已知局限（引用本目录前必读）

1. **未渲染验证**：本机无 graphviz，7 张 DOT 只通过零依赖静态校验（括号配平、悬空边端点、空 label）；布局美观度与集群嵌套效果未渲染确认。
2. **未用官方 Structurizr 解析**：DSL 通过自建静态自检（位置参数上限、层级归属、标识符引用、空占位符），不等于官方解析器零错误。
3. **契约扫描粒度到资源段为止**：`contract-path-dependency.json` 的 `inBackend=NOT-FOUND` 只表示"未在后端 `.route`/`.nest` 字面量中出现同名首段"，**不覆盖 `format!` 动态拼接路径**，因此不能据此判定死端点。
4. **依赖图为编译期**：`use crate::` 抽取，不代表运行时调用方向，也不含 HTTP 跨进程调用。
5. **运行时/性能未评**：无压测数据、无 trace/metrics 实取；`ci-perf-bench` 结果未纳入本轮。
6. **行数与计数为当轮快照**：365 实体 / 179+15 handler / 222 service / 44 routes / 301 资源段 / 134 迁移 / 最大 m0141 等数字随主干推进会变，引用时带日期。

## 重生成方式

```bash
node F:/tmp/depgraph.cjs       E:/work/bingxi/repo1     # 分层依赖 + 环 → dependency-graph.json
node F:/tmp/contractpaths.cjs  E:/work/bingxi/repo1     # 三端契约段 → contract-path-dependency.json
node F:/tmp/dotcheck.cjs --selftest                     # DOT 判定器自证（三项须全 OK）
node F:/tmp/dotcheck.cjs E:/work/bingxi/repo1/.monkeycode/docs/architecture/*.dot
node F:/tmp/dslcheck.cjs E:/work/bingxi/repo1/.monkeycode/docs/architecture/system-model.structurizr.dsl
```
工装在 `F:/tmp`（不入库、不写 C 盘）。行号证据变动后需同步 `system-model.evidence.md` 与各 `.dot` 的注释行号。

## 与既有文档的关系

| 既有文档 | 本目录如何处置 |
| --- | --- |
| `ARCHITECTURE.md` | **技术栈与 ER 段已过时**（Axum 0.7→0.8、uuid→i32、`order_number/user_id`→`order_no/created_by`、models 326→365、`backend/migrations/`→`backend/migration/`）。逐条对账见 `system-model.architecture-understanding.md`。建议在其顶部加废弃指引（remediation A3），本目录**未代改**该文件 |
| `INTERFACES.md` | 已被 `AGENTS.md:11` 定性为设想稿（gRPC / `@bingxi/sdk` / proto / `AUTH_001` 均不存在，本轮全仓复核确认）。建议加废弃标记（remediation A6 候选） |
| `CODEBASE_INTERNALS.md` | 与本轮结论一致，作为信封/洋葱/词表判据来源使用，未改 |
| `TECHNICAL_DEBT_REPORT.md` | 部分结论过期：**双套迁移体系已消**（仅存 `backend/migration/`），unwrap 191→111、expect 121→78、TODO 14→10、unsafe 2→1；但 `#[allow` 抑制由旧报告 103 处升至 **879 处**（`allow(dead_code)` 1162 次出现）。循环依赖由"风险"升级为实测 24 条层级环。详见 `architecture-review.md` 对账表 |
| `PROJECT_HEALTH_REPORT.md` | 2026-07-28 更新，主体为 2026-06 重构流水；本目录不重复其重构明细，只引用其中仍然成立的约束（如覆盖率 informational） |
| `frontend-architecture.md` | 本轮未逐条复核（取证集中在后端与跨端契约），如与 `contract-path-dependency.json` 冲突，以 JSON 为准并回填该文档 |

## 后续可接的专项

`architecture-health`（把本目录接入活架构校验：定期复跑工装、比对 JSON diff、检测行号漂移）
`evolution-planner`（目标态与迁移切片——当前 `remediation-plan.md` 只到"整改"，未到"目标架构决策"）
`dependency-impact-analyzer` 的 PR 变更集模式（给具体 PR 跑爆炸半径，需先取 `git diff base...HEAD`）
