workspace "布行 ERP 系统模型" "bingxi-erp 当前态 C4 模型（L1 上下文 / L2 容器 / L3 后端组件）。每个节点与关系带 sourceRefs 与置信度标签。生成日期 2026-11-26，取证范围＝E:\work\bingxi\repo1 工作树 main。" {
    !identifiers hierarchical

    model {

        # ============ L1 参与者 ============
        staff = person "内部操作员" "布行内部员工（采购/销售/仓库/生产/质检/财务/审批人）。登录后由 RBAC + 数据范围 + 字段级权限三层裁剪可见性与动作。" {
            tags "Employee"
            properties {
                sourceRefs "frontend/src/router/index.ts:62-1507; frontend/src/constants/permissions.ts:39; frontend/src/directives/permission.ts:18,60; backend/src/middleware/permission.rs:86-208"
                confidence "high"
            }
        }

        customerUser = person "客户门户用户" "外部客户账号，经显式绑定后访问专用只读业务面；BI 与外壳面权限分层。" {
            tags "Customer,Inferred"
            properties {
                sourceRefs "frontend/src/router/index.ts (customer-collab 域); frontend/src/views/customer-collab/"
                confidence "medium"
                validation "门户账号绑定与只读面裁剪的产品口径见 .monkeycode/docs/business-caliber-ruling-2026-11-16.md，需回读确认落地范围"
            }
        }

        mpOperator = person "小程序一线使用者（已下线）" "推断角色：门店/车间侧询价、单据与打印操作者。小程序已于 2026-12-24 整体下线（用户裁定：项目只保留手机端与 Web 端），该角色随之作废，保留仅为历史建模痕迹。" {
            tags "Inferred,Offline"
            properties {
                sourceRefs "miniprogram/app.json:40-41 (pages + packageA/B/C 分包 196 页声明)"
                confidence "low"
                validation "小程序域已下线，无需再确认其面向员工还是客户"
            }
        }

        # ============ L1 外部系统 ============
        emailProvider = softwareSystem "邮件服务商" "出站邮件，多服务商适配（SendGrid / 阿里云 / 腾讯云 / SMTP）。" {
            tags "ExternalSystem"
            properties {
                sourceRefs "backend/src/services/email_service.rs:222; backend/Cargo.toml:68"
                confidence "high"
            }
        }

        wechatPlatform = softwareSystem "微信平台" "服务号消息下发；小程序侧能力已随 2026-12-24 小程序下线作废；出站走 outbox worker。" {
            tags "ExternalSystem"
            properties {
                sourceRefs "backend/src/services/mod.rs:240,409-410; backend/src/models/wechat_mp_*.rs"
                confidence "high"
            }
        }

        fallbackHost = softwareSystem "第三方回退主机 duibu.cn" "小程序 rootHost 指向的外部域名，与自建 bingxiHost 并列配置。用途未证实；小程序已于 2026-12-24 下线，该节点随之作废。" {
            tags "ExternalSystem,Unknown,Offline"
            properties {
                sourceRefs "miniprogram/envConfig.js:44-77"
                confidence "low"
                validation "待确认该域名承担的是回退转发、素材托管还是历史遗留；若为数据出境路径需并入合规评估（小程序下线后该路径不再可达）"
            }
        }

        paymentChannel = softwareSystem "支付通道" "仅有渠道配置面（仅标记选项、不预置凭证）。回调端点在本仓库未证实存在。" {
            tags "ExternalSystem,Unknown"
            properties {
                sourceRefs ".monkeycode/docs/business-caliber-ruling-2026-11-16.md; backend/src/models/payment*.rs"
                confidence "low"
                validation "4.26 支付回调腿：/webhooks 全在 analytics 域，无真实回调端点（已登记为待产品授权项），不得当作已验证链路"
            }
        }

        aiService = softwareSystem "AI 模型服务" "模型管理、AI 分析与高级分析端点存在；外部推理供应商、协议与数据流未由代码确认。" {
            tags "ExternalSystem,Inferred"
            properties {
                sourceRefs "backend/src/handlers/advanced/ (analytics/decide/forecast/quality_pred/rec/recipe_opt); backend/src/handlers/ai_model_management_handler.rs; backend/src/routes/mod.rs:542 (/ai-models)"
                confidence "medium"
                validation "读 ai_model_management_service.rs 与 handlers/advanced/* 确认是否真出网、出到哪家"
            }
        }

        # ============ L2 范围内系统与其容器 ============
        erp = softwareSystem "布行 ERP（bingxi-erp）" "纺织面料行业企业资源计划平台，覆盖采购、销售、库存、生产、质检、财务、CRM、BPM 审批、合规与 BI；单仓四端。" {

            spa = container "Vue 管理端 SPA" "主交互界面，114 个业务 views 目录，路由单文件 1932 行；httpOnly Cookie + CSRF 双凭证。" "Vue 3.5 / Vite 8 / Element Plus 2.14 / Pinia 4 / vue-i18n 11" {
                tags "WebApp"
                properties {
                    sourceRefs "frontend/package.json:8,19-30,50-55; frontend/src/router/index.ts; frontend/src/views/; frontend/src/api/request.ts:125,129,141-177"
                    confidence "high"
                }
            }

            miniprogram = container "微信小程序（已下线）" "微信原生小程序（非 uni-app/Taro），196 条页面声明 + 228 个 .wxml，主包 + packageA/B/C 分包，Vant Weapp UI。2026-12-24 用户裁定小程序整体下线（项目只保留手机端与 Web 端），该容器不作为交付物，保留仅为历史建模痕迹。" "WeChat MiniProgram / @vant/weapp 1.11" {
                tags "MobileApp,Offline"
                properties {
                    sourceRefs "miniprogram/app.json:40-41; miniprogram/package.json:5,7; miniprogram/project.config.json; miniprogram/libs/services/request.js:55"
                    confidence "high"
                    validation "小程序域已下线，节点与相关关系均标记 Offline"
                }
            }

            androidShell = container "Tauri 安卓壳" "复用 frontend 构建产物（frontendDist: ../dist）的 WebView 壳，只负责服务器地址探测与跳转；不重写业务。" "Tauri v2 / Rust / minSdk 24" {
                tags "MobileApp"
                properties {
                    sourceRefs "mobile-app/src-tauri/tauri.conf.json:2,9-10,34-36; mobile-app/src-tauri/src/lib.rs:61,145; mobile-app/dist/gateway.js:6-8"
                    confidence "high"
                }
            }

            backend = container "后端单体服务" "唯一业务后端进程：HTTP REST + WebSocket + 静态资源 + 后台调度 + Setup 降级模式。" "Rust 1.94 / Axum 0.8 / SeaORM 2.0.2 / Tokio" {
                tags "Backend"
                properties {
                    sourceRefs "backend/Cargo.toml:4-6,12,18,24; backend/src/main.rs:60-128; backend/src/lib.rs"
                    confidence "high"
                }

                bootstrapMod = component "装配与启动层" "环境/配置/日志/DB 连接 → 迁移/服务创建/后台任务/AppState 组装 → 中间件链 → 路由。双模式：完整模式与 DB 不可用时的 Setup 模式。" "Rust" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/bootstrap/mod.rs:3-12; infra_bootstrap.rs:18-116; service_bootstrap.rs:84-159; middleware_bootstrap.rs:84-148; routes_bootstrap.rs:42-194"
                        confidence "high"
                    }
                }

                middlewareChain = component "中间件洋葱栈" "22 个中间件，唯一组装点定序：trace→catch_panic→normalize_query→timeout→security_headers→rate_limit→dynamic_router→circuit_breaker→auth→omni_audit→csrf→permission→request_logging→idempotency→rls→cors→…→handler。" "Axum Tower layers" {
                    tags "Internal,Security"
                    properties {
                        sourceRefs "backend/src/middleware/ (22 files); backend/src/bootstrap/middleware_bootstrap.rs:75-148,240-314; backend/src/routes/mod.rs:594"
                        confidence "high"
                    }
                }

                permissionGate = component "权限判定器" "权限键由 URL 段推导（api/v1/erp 后第 4/5 段 + 动作由 query>path>method 派生），未知资源 fail-closed 403，拒绝落审计。" "Rust" {
                    tags "Internal,Security"
                    properties {
                        sourceRefs "backend/src/middleware/permission.rs:59-64,86-208,212-223,232-262,318-364; backend/src/utils/path_utils.rs:101-119,144,250"
                        confidence "high"
                    }
                }

                routesLayer = component "路由挂载层" "唯一注册面：44 个文件，create_router 内 nest 23 个显式前缀 + 14 个直挂模块 + 18 个根域 merge；另有 /health、/metrics、/swagger-ui、/static/*。" "Axum Router" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/routes/mod.rs:109-597; backend/src/routes/ (44 files)"
                        confidence "high"
                    }
                }

                handlersLayer = component "HTTP 处理器层" "179 个顶层 *_handler.rs + advanced/ 7 + color_card/ 8；183 个 handler 文件使用 ApiResponse 信封。" "Rust" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/handlers/ (194 files); grep Json(ApiResponse 计数 183"
                        confidence "high"
                    }
                }

                servicesLayer = component "领域服务层" "222 个顶层 service .rs + 37 个 *_ops 子目录；*_service.rs 作 facade，impl 分散到 ops 子目录（非与 handler 一一对应）。" "Rust" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/services/ (222 files, 37 subdirs: ai/ap_invoice_ops/ar/bpm_ops/crm/inv/po/so/report/…)"
                        confidence "high"
                    }
                }

                modelsLayer = component "实体与状态词表层" "338 个 SeaORM 实体文件 + dto/ + status/；status/ 14 文件按域分组，大小写混用是刻意的（同一文件内并存两套）。" "SeaORM DeriveEntityModel" {
                    tags "Internal,DataModel"
                    properties {
                        sourceRefs "backend/src/models/ (338 files); backend/src/models/status/mod.rs:16-40; general.rs:14-127; sales.rs:14-177; purchase_inventory.rs:13-143; production.rs:16-117; finance.rs:11-138"
                        confidence "high"
                    }
                }

                appStateContainer = component "DI 容器 / AppState" "手写依赖注入容器，集中持有 db、cache、search、审计、事件、通知、报价、海关等句柄；设立动机是打破 utils↔services 循环依赖。" "Rust" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/container/mod.rs:10-45,125,453; backend/src/lib.rs:8-9"
                        confidence "high"
                    }
                }

                envelopeLayer = component "响应信封层" "ApiResponse{code,data,message,total} 与 PaginatedResponse{items,total,page,page_size}；错误面另有 AppError 第二套信封，且存在 4 类旁路。" "Rust" {
                    tags "Internal,Contract"
                    properties {
                        sourceRefs "backend/src/utils/response.rs:17-115,133-138,140-184; backend/src/utils/error.rs (1260 行, 11 处 IntoResponse); 旁路 handlers/budget_management_handler.rs:924-1005, handlers/supplier_handler.rs:1232, bootstrap/routes_bootstrap.rs:50-72"
                        confidence "high"
                    }
                }

                realtimeMod = component "实时推送子系统" "WebSocket 通知，一次性票据鉴权，多实例广播经 Redis Pub/Sub。" "Axum WS + Redis pub/sub" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/websocket/mod.rs; websocket/notifications.rs (697 行); routes/system.rs:25-33; bootstrap/service_bootstrap.rs:144-148; deploy/nginx.conf:56"
                        confidence "high"
                    }
                }

                searchMod = component "检索子系统" "Elasticsearch 集成，reqwest 裸 HTTP 调 ES，索引初始化在启动阶段执行。" "ES REST via reqwest" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/search/mod.rs:11-16; search/elastic.rs:185,213,245; bootstrap/service_bootstrap.rs:142; routes/mod.rs:436-443"
                        confidence "high"
                    }
                }

                schedulersMod = component "调度与后台任务" "自研 Scheduler trait + SchedulerRegistry（无第三方 cron）；事件总线、outbox worker、设备心跳清理、权限合规审查、打印子系统收割。" "tokio tasks" {
                    tags "Internal"
                    properties {
                        sourceRefs "backend/src/utils/scheduler_framework; bootstrap/service_bootstrap.rs:101,111,136,137,156,168-223,874-876; services/collection_task_scheduler.rs; services/color_card_issue_scheduler.rs"
                        confidence "high"
                    }
                }

                observabilityMod = component "可观测性子系统" "W3C traceparent 解析回写（刻意不引 OTel SDK）、/metrics 自建 Prometheus、慢查询与全量审计；OTel 仅 feature 门控。" "tracing + prometheus" {
                    tags "Internal,Observability"
                    properties {
                        sourceRefs "backend/src/observability/{config.rs,span.rs,trace_context.rs}; backend/src/telemetry.rs (feature otel); Cargo.toml:52-54,92,94,227; routes/mod.rs:493-506"
                        confidence "high"
                    }
                }

                cliMod = component "运维 CLI" "clap 命令分发：服务管理、备份恢复、升级、清理、密码哈希；独立 bin 入口。" "Rust bin (clap)" {
                    tags "Internal,Cli"
                    properties {
                        sourceRefs "backend/src/cli/mod.rs:8-13; cli/{admin.rs,migrate.rs,util/*}; backend/src/bin/cli.rs:9-13; backend/Cargo.toml:188-190,208-214"
                        confidence "high"
                    }
                }
            }

            pg = container "PostgreSQL 主库" "唯一业务持久层，单库单实例、单租户（项目既定口径：不设也不恢复 company/org/tenant 隔离列）。数据可见性靠企业内的数据范围四档 + RLS + 字段级脱敏。连接串强制 statement_timeout=30000 / idle_in_transaction_session_timeout=15000，并安装 RLS 会话钩子；池上限 100 要求服务端 max_connections>=120。" "PostgreSQL（代码注释标 18；CI 服务镜像下限 16-alpine）" {
                tags "Database"
                properties {
                    sourceRefs "backend/Cargo.toml:24,27; backend/src/lib.rs:4; bootstrap/infra_bootstrap.rs:84-116 (RLS 钩子 :113); backend/src/database/mod.rs:35-41; backend/config.yaml.example:28,31; compose.scan-baseline.yml:19-21"
                    confidence "high"
                }
            }

            redis = container "Redis" "L2 分布式缓存、限流计数、JTI 黑名单、权限缓存失效与 WebSocket 广播 Pub/Sub。关键行为：REDIS_URL/JTI_REDIS_URL 未配置时全部优雅降级为 no-op，即无 Redis 时系统仍以 L1 moka（60s 统一 TTL）运行但多实例一致性消失。" "Redis 7 (redis 1.6 connection-manager)" {
                tags "Cache"
                properties {
                    sourceRefs "backend/Cargo.toml:71,74; backend/src/utils/redis_cache.rs:40-54,185-215; services/cache_service.rs:32-56,288-293; bootstrap/service_bootstrap.rs:144-154; middleware/rate_limit.rs; services/auth_service_ops/jti.rs"
                    confidence "high"
                }
            }

            elastic = container "Elasticsearch" "全文检索索引与同步器落点。" "Elasticsearch" {
                tags "SearchStore"
                properties {
                    sourceRefs "backend/src/search/elastic.rs:185-245; bootstrap/service_bootstrap.rs:142 (ensure_indices)"
                    confidence "high"
                }
            }

            kafka = container "Kafka" "事件出站主题，rskafka 纯 Rust 客户端；settings.rs 读 KAFKA_* 环境变量说明运行期有配置面，但启动装配点未见 Kafka producer 初始化，是否真实收发未证实。" "Apache Kafka (rskafka 0.5)" {
                tags "Queue,Inferred"
                properties {
                    sourceRefs "backend/Cargo.toml:139; backend/src/config/settings.rs:1164-1182 (KAFKA_*); backend/src/services/event_kafka.rs; services/event_kafka_payload.rs (1380 行); backend/src/models/event_dead_letter.rs"
                    confidence "medium"
                    validation "确认 bootstrap/service_bootstrap.rs 是否装配 Kafka producer；若无，事件出站实际走 DB outbox（wechat_mp outbox worker 同型）"
                }
            }

            filestore = container "本地文件存储" "上传件与导出件落本机磁盘，后端经 /static/* 与 /bingxi_frontend.* 伺服这些产物。SPA 本体不由后端托管（全库无 ServeDir/RustEmbed），由 nginx 直接伺服 dist。仓库无 S3/OSS/minio 依赖。" "Local filesystem (/opt/bingxi-erp)" {
                tags "FileSystem"
                properties {
                    sourceRefs "backend/src/routes/static.rs; routes/mod.rs:493-506,590; deploy/nginx.conf:39; backend/Cargo.toml (grep s3|oss|minio 零命中); backend/src (grep ServeDir|RustEmbed 零命中)"
                    confidence "high"
                }
            }
        }

        nginx = softwareSystem "Nginx 反向代理" "同机入口层：listen 80，静态伺服前端 dist，反代 /api/v1/erp 到后端 upstream，为 /api/v1/erp/ws/* 透传 WebSocket Upgrade。HTTPS 443 已从主配置移除，需另行 include /etc/nginx/bingxi-ssl.conf。另有一份容器风格 frontend/nginx.conf（8080→backend:8082），两套拓扑并存。" {
            tags "ExternalSystem,Infra"
            properties {
                sourceRefs "deploy/nginx.conf:39,56-66,58,83-86; frontend/nginx.conf:3,19,37; deploy/bingxi-backend.service:9-37"
                confidence "high"
            }
        }

        # ============ 关系：参与者 → 系统 ============
        staff -> erp.spa "日常业务操作" "HTTPS"
        staff -> erp.miniprogram "移动场景询价/单据/打印（已下线）" "微信容器" {
            tags "Offline"
            properties { confidence "low" }
        }
        mpOperator -> erp.miniprogram "使用（已下线）" "微信容器" {
            tags "Inferred,Offline"
            properties { confidence "low" }
        }
        customerUser -> erp.spa "访问客户门户只读面" "HTTPS" {
            tags "Inferred"
            properties { confidence "medium" }
        }
        erp.androidShell -> erp.spa "装载 frontend/dist 产物（同一 SPA，不重写业务）" "WebView"
        erp.androidShell -> erp.backend "网关地址探测后由内嵌 SPA 发请求" "HTTP /api/v1/erp"

        # ============ 关系：入口层（部署期同机） ============
        staff -> nginx "浏览器访问站点入口（listen 80）" "HTTPS(需外部 include ssl 配置)" {
            tags "Inferred"
            properties { sourceRefs "deploy/nginx.conf:39; 443 块已移除 :83-86" confidence "medium" }
        }
        nginx -> erp.spa "静态伺服 dist 产物（root /opt/bingxi-erp/frontend/dist）" "filesystem/http"
        nginx -> erp.backend "反代 /api/v1/erp 到 upstream bingxi_backend（默认 8082）" "HTTP" {
            properties { sourceRefs "deploy/nginx.conf:58; backend/config.yaml.example:14-16; frontend/nginx.conf:37" }
        }
        nginx -> erp.backend "透传 /api/v1/erp/ws/* 的 WebSocket Upgrade" "WebSocket" {
            properties { sourceRefs "deploy/nginx.conf:56-66" }
        }

        # ============ 关系：容器 → 容器 ============
        erp.spa -> erp.backend "调用 REST（baseURL=/api/v1/erp，withCredentials 携带 httpOnly Cookie，401 自动刷新重放）" "JSON/HTTPS" {
            properties { sourceRefs "frontend/src/api/request.ts:125,129,192,236-268" }
        }
        erp.miniprogram -> erp.backend "调用同一 REST 前缀（BINGXI_PREFIX），会话回读 /auth/me（已下线）" "JSON/HTTPS" {
            tags "Offline"
            properties { sourceRefs "miniprogram/libs/utils/apiGateway.js:32; miniprogram/app.js:48; .github/workflows/miniprogram-checks.yml:9" }
        }
        erp.backend -> erp.pg "读写业务数据（SeaORM 连接池 + RLS 会话钩子）" "SQL" {
            properties { sourceRefs "bootstrap/infra_bootstrap.rs:84-116" }
        }
        erp.backend -> erp.redis "缓存读写、限流计数、Pub/Sub 订阅（WS 广播 + 权限失效）" "RESP" {
            properties { sourceRefs "bootstrap/service_bootstrap.rs:144-154; middleware/rate_limit (180 req/min)" }
        }
        erp.backend -> erp.elastic "索引写入与检索查询" "HTTP (ES REST)" {
            properties { sourceRefs "backend/src/search/elastic.rs:185,213,245" }
        }
        erp.backend -> erp.kafka "发布领域事件（路径存在，运行期启用待证）" "Kafka" {
            tags "Inferred"
            properties { sourceRefs "backend/Cargo.toml:139; services/event_kafka.rs" confidence "medium" }
        }
        erp.backend -> erp.filestore "写入导出件/上传件，并从磁盘伺服静态资源" "filesystem"

        # ============ 关系：系统 → 外部 ============
        erp.backend -> emailProvider "发送业务邮件" "SMTP/HTTP"
        erp.backend -> wechatPlatform "下发服务号消息（outbox worker）" "HTTPS"
        erp.backend -> aiService "调用模型能力（供应商与协议未证实）" "HTTPS" {
            tags "Inferred"
            properties { confidence "medium" }
        }
        erp.backend -> paymentChannel "支付交互未证实：仅有渠道配置面，无回调端点证据" "unknown" {
            tags "Unknown"
            properties { confidence "low" }
        }
        erp.miniprogram -> fallbackHost "rootHost 回退域名（用途未证实；已下线）" "HTTPS" {
            tags "Unknown,Offline"
            properties { sourceRefs "miniprogram/envConfig.js:44-77" confidence "low" }
        }

        # ============ 关系：后端内部（组件级） ============
        erp.backend.bootstrapMod -> erp.backend.middlewareChain "组装洋葱链"
        erp.backend.bootstrapMod -> erp.backend.routesLayer "create_router 后 with_state"
        erp.backend.middlewareChain -> erp.backend.permissionGate "在 CSRF 之后鉴权"
        erp.backend.routesLayer -> erp.backend.handlersLayer "nest 到 55 个挂载点"
        erp.backend.handlersLayer -> erp.backend.servicesLayer "委派业务逻辑"
        erp.backend.servicesLayer -> erp.backend.modelsLayer "SeaORM 实体读写"
        erp.backend.handlersLayer -> erp.backend.envelopeLayer "构造 ApiResponse / PaginatedResponse"
        erp.backend.servicesLayer -> erp.backend.appStateContainer "取依赖句柄（db/cache/search/event）"
        erp.backend.schedulersMod -> erp.backend.servicesLayer "周期触发领域服务"
        erp.backend.realtimeMod -> erp.backend.servicesLayer "订阅事件总线推送"
        erp.backend.searchMod -> erp.backend.servicesLayer "同步业务实体到索引"
        erp.backend.cliMod -> erp.backend.servicesLayer "运维路径复用服务层"
        erp.backend.observabilityMod -> erp.backend.middlewareChain "注入 trace_id 与指标"
    }

    views {
        systemContext erp "SystemContext" "谁在用这套 ERP，它直接触达哪些外部系统。Unknown/Inferred 标签即待验证项。" {
            include *
            autoLayout tb
        }

        container erp "Containers" "单仓四端 + 单体后端 + 四类存储的当前态容器视图。" {
            include *
            autoLayout tb
        }

        component erp.backend "BackendComponents" "后端单体内部职责划分（每个组件都有明确父容器与代码证据）。" {
            include *
            autoLayout tb
        }

        styles {
            element "Person" {
                shape person
                background #08427b
                color #ffffff
            }
            element "Employee" {
                shape person
                background #08427b
                color #ffffff
            }
            element "Customer" {
                shape person
                background #2b6a2b
                color #ffffff
            }
            element "ExternalSystem" {
                background #999999
                color #ffffff
            }
            element "Backend" {
                background #1a6b9e
                color #ffffff
            }
            element "WebApp" {
                background #438dd5
                color #ffffff
            }
            element "MobileApp" {
                background #6aa84f
                color #ffffff
            }
            element "Database" {
                shape cylinder
                background #38761d
                color #ffffff
            }
            element "Cache" {
                shape cylinder
                background #b45f06
                color #ffffff
            }
            element "SearchStore" {
                shape cylinder
                background #674ea7
                color #ffffff
            }
            element "Queue" {
                shape queue
                background #666666
                color #ffffff
            }
            element "FileSystem" {
                shape folder
                background #7f6000
                color #ffffff
            }
            element "Infra" {
                shape hexagon
                background #444444
                color #ffffff
            }
            element "Internal" {
                background #cfe2f3
                color #202020
            }
            element "Security" {
                background #fff2cc
                color #202020
            }
            element "Contract" {
                background #fce5cd
                color #202020
            }
            element "Inferred" {
                border #d79b00
                lineStyle dashed
            }
            element "Unknown" {
                border #cc0000
                lineStyle dashed
                opacity 60
            }
        }
    }
}
