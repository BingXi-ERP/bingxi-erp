//! 路径白名单（单一真相源）
//!
//! 安全原则：最小化公开端点，仅保留认证必需和基础设施健康检查。
//! 所有业务端点必须经过 JWT 验证。
//!
//! 三类清单语义不同，均集中在此模块维护，避免各中间件各存一份副本而产生豁免漂移：
//! - [`PUBLIC_PATHS`]：完全匿名，跳过 JWT 认证
//! - [`AUTH_ONLY_PATHS`]：仍需 JWT 认证，但跳过 CSRF 一次性 token 消费与 RBAC 权限码校验
//! - [`SELF_SERVICE_PATHS`]：仍需 JWT 认证与 CSRF 校验，仅跳过 RBAC 权限码校验

pub const PUBLIC_PATHS: &[&str] = &[
    // 基础设施健康检查（负载均衡器 / 监控探针，无需认证）
    "/health",
    "/ready",
    "/live",
    "/api/v1/erp/health",
    "/api/v1/erp/ready",
    "/api/v1/erp/live",
    "/health/liveness",
    "/health/readiness",
    // 认证流程必需端点
    "/api/v1/erp/auth/login",
    "/api/v1/erp/auth/refresh",
    // 安全审计 P1-08-1：登录页 handleUsernameBlur 预检查账号锁定状态
    // （GET /security/lock-status），属登录前公开接口（未登录时无 cookie），
    // 必须放行否则 401 → axios refresh 拦截 → UI 被刷新流程阻塞（登录按钮 click 超时）
    "/api/v1/erp/lock-status",
    // 路由守卫 checkInitStatus 在每次导航调 GET /init/status 判断系统是否初始化，
    // 属公开只读接口（仅返回布尔值，不泄露敏感信息），未登录/登录后均需访问。
    // 未放行时 401 → 守卫判 initialized=false → 重定向 /setup → 页面内容不渲染
    "/api/v1/erp/init/status",
    //  P0-1：Webhook 回调端点（第三方平台调用，无法持有 JWT）
    // 安全等价：handle_generic_callback 内部通过 HMAC-SHA256 签名验证替代认证
    // （X-Webhook-Signature 头 + webhook_secret 密钥校验）
    "/api/v1/erp/webhooks/integrations/callback",
    //  修复：初始化高危接口放行 JWT 认证，由 init_token_middleware
    // 用 X-Init-Token（恒定时间比较）替代认证。
    // 设计意图：系统首次部署时数据库无 users 表，无法登录获取 JWT，
    // 需用 X-Init-Token 替代。只放行 initialize 系列（高危接口已受
    // init_token_middleware 保护），只读接口（status/test-database/
    // task-status）仍需 JWT 认证。
    "/api/v1/erp/init/initialize",
    "/api/v1/erp/init/initialize-with-db",
    "/api/v1/erp/init/initialize-with-db-async",
    // Setup 向导"测试数据库连接"：未初始化时无用户体系可登录获取 JWT，
    // 原"仍需 JWT"设计使向导必然 401（Cookie=false/false/Header=false）。
    // 安全边界由 handler 门禁保证：validate_not_initialized（初始化后拒绝）
    // + 已初始化时 validate_admin_role（仅限管理员）。handler 内认证上下文
    // 改为 OptionalAuthContext（未初始化时匿名通过，已初始化必须有 admin 身份）。
    "/api/v1/erp/init/test-database",
];

/// 公开路径白名单（跳过 JWT 认证）；⚠️ **安全约束**： 1. 仅放行真正不需要身份认证的端点（健康检查、登录、静态资源、初始化） 2.
/// **业务端点（如 `/dashboard`、`/sales`、`/inventory` 等）必须经过 JWT 验证** 3. 任何新增条目都必须经过安全评审
pub fn is_public_path(path: &str) -> bool {
    // P1-03-2 修复：严格精确匹配，删除子路径前缀匹配
    // 原 starts_with + 子路径匹配会放行 /api/v1/erp/auth/login/anything 等子路径，
    // 若未来新增 /api/v1/erp/auth/login/{id} 等业务接口将绕过认证。
    // 改为仅精确匹配，如确需子路径公开，单独显式登记到 PUBLIC_PATHS。
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    PUBLIC_PATHS.contains(&clean_path)
}

/// 认证豁免清单：已通过 JWT 认证后，额外跳过 CSRF 一次性 token 消费与 RBAC 权限码校验。
///
/// ⚠️ **安全约束**：新增条目必须经安全评审，且必须逐条论证"无业务写副作用"——
/// 豁免 CSRF 意味着该端点接受跨站携带 cookie 的请求，任何真实的写操作都可能被伪造。
///
/// - `/audit-logs/record-print`：前端打印审计埋点，仅追加一条 PRINT 审计记录，
///   不改动任何业务数据；任何已认证用户均可上报。
/// - `/ws/ticket`：WebSocket 一次性票据签发。票据本身即属"鉴权材料"而非业务写操作，
///   鉴权强依赖 JWT。若不豁免，WS 重连风暴（1~30s 退避）会与页面其它 POST 争抢
///   一次性 CSRF token，把并发请求全部打成 CSRF_TOKEN_INVALID。
/// - `/auth/me`：自服务身份端点（`get_current_user` 仅按 `auth.user_id` 回读调用者本人的
///   UserInfo + permissions，`handler=Extension<AuthContext>`，无任何越权/跨用户读、无写副作用）。
///   它按 URL 段推导出资源名 `me`/动作 `read`（`auth` 为模块前缀，`me` 走 `_ => resource` 兜底），
///   若照常过 RBAC，则要求业务权限码 `me:read`；而 `me:read` 从不在任何角色种子
///   （`init_service_ops/permission.rs` SHELL_PERMISSIONS 仅 dashboard/notifications，业务角色亦无）
///   中出现 → 任何非 admin 角色整页刷新时守卫 fetchUserInfo(GET /auth/me) 必 403，
///   被 request.ts 拦截器踢回 /login，用户彻底无法进入任何受保护页（admin 靠 `*:*` 掩盖此缺口）。
///   这正是本端点 ` v6 P0-2` 注释要根治的"刷新后 permissions 缺失→403 跳转"回归。
///   安全等价：GET 无 CSRF 消费面，返回体只含调用者自身数据无越权面，故仅需认证、免 RBAC。
/// - `/users/change-password`：自助改密端点（`handlers/user_handler.rs::change_password`）。
///   与 `/auth/me` 同族——按 URL 段推导出的业务资源是 `users`（POST → action=create），
///   要求权限码 `users:create`，而它属"管理员建用户"面，普通员工（含未分配角色的
///   一次性账号）本就不该持有 ⇒ 自助改密必 403。定性依据（逐条对 handler 体核实）：
///   ① 目标行**只能是调用者自己**——handler 只用 `auth.user_id` 取用户
///     （`find_by_id(auth.user_id)`），请求体里没有、也不接受任何 user_id 参数；
///   ② 属**有副作用的写**（更新自身 password_hash + 吊销旧会话 + 落审计行），
///     因此豁免 CSRF 必须给出等价防线：**请求体强制 `old_password` 并与库中哈希校验**
///     （不匹配 401「原密码不正确」并记失败审计）。跨站伪造表单既无法得知受害者原密码，
///     也读不到任何响应，构造不出可通过校验的改密请求；且新密码还要过强度/历史/
///     不得含用户名片段三道门。即"改密的授权凭证是原密码本身"，与 RBAC 权限码无关，
///     故免 RBAC 不放松任何授权；
///   ③ 无需 role_id：改密不查任何角色面（`permission.rs` 已把本判定提到 role 校验之前，
///     否则未分配角色的账号连自助改密都会被"没有关联角色"固定 403 锁死）。
///   拒绝出参仍为固定脱敏常量（权限文案永久脱敏是硬令，不因本条目松动）。
///   ⚠️ 同前缀的 `/users/reset-password`（`init_handler::reset_admin_password`，管理员
///   重置他人密码）**不在**本清单：它有跨用户写面，必须继续过 RBAC 与 CSRF。
/// - `/company-profile`：公司档案公开投影（`handlers/company_profile_handler.rs::
///   get_company_profile`）。逐条论证"无业务写副作用"：handler 只读 `company_profile`
///   单例行并出**硬投影** `CompanyProfilePublic{name, short_name, logo}` 三键，
///   敏感列（信用代码/法人/税务登记号/开户行/账号/纳税人类型）在类型层即不存在、
///   不经本端点出入；GET 无写面、无 CSRF 消费面，logo 本身即抬头公开物料。
///   ⚠️ 路径形态是安全边界：本清单为**精确路径、方法无关**匹配（`is_auth_only_path`
///   在 RBAC/白名单前 return），故全量读写面**必须**另占精确路径 `/company-profile/full`
///   （正常 RBAC：GET→company-profile:read、PUT→company-profile:update）——若 GET 与
///   PUT 同挂 `/company-profile`，PUT 会连同本豁免被任意登录者调用。同前缀的
///   `/company-profile/full` **不在**本清单。
pub const AUTH_ONLY_PATHS: &[&str] = &[
    "/api/v1/erp/audit-logs/record-print",
    "/api/v1/erp/ws/ticket",
    "/api/v1/erp/auth/me",
    // 登出与 /auth/me 同族——自服务身份端点，handler 只吊销调用者自己的 token
    // （process_logout_token 仅取 auth.user_id 黑名单化），无跨用户数据面；
    // 若按 URL 段走 RBAC 会派生出 auth:logout 权限码，无该权限码的角色登出必 403，
    // 导致所有非特权账号无法退出登录。
    "/api/v1/erp/auth/logout",
    "/api/v1/erp/users/change-password",
    "/api/v1/erp/company-profile",
];

/// 自服务路径：仅跳过 RBAC，不跳过 CSRF。
///
/// 这些端点都只按 `auth.user_id` 读写调用者本人数据，但 `/user/profile` 与 `/user/avatar`
/// 是写操作，必须继续消费 CSRF 令牌；不能放进 `AUTH_ONLY_PATHS`。普通员工也不应被迫持有
/// `users:create/update` 等管理员权限才能维护自己的资料。
pub const SELF_SERVICE_PATHS: &[&str] = &[
    "/api/v1/erp/users/me",
    "/api/v1/erp/user/profile",
    "/api/v1/erp/user/avatar",
];

/// 路径是否仅需认证的自服务端点（精确匹配，不做前缀放行）。
pub fn is_self_service_path(path: &str) -> bool {
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    SELF_SERVICE_PATHS.contains(&clean_path)
}

/// 客户门户只读路径（独立于 [`AUTH_ONLY_PATHS`] 的精确清单）。
///
/// 安全边界：只放行 GET，且只覆盖已落地的八个门户读端点与订单详情的数字 ID 形态。
/// 未来该前缀若新增写端点，不会因本函数被误放行；服务层仍以
/// `role.code == "customer"` 与 `users.customer_id` 绑定做双重硬门。
pub fn is_customer_portal_read_path(path: &str, method: &str) -> bool {
    if !method.eq_ignore_ascii_case("GET") {
        return false;
    }
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    let Some(rest) = clean_path.strip_prefix("/api/v1/erp/customer-portal/") else {
        return false;
    };
    const EXACT_PATHS: &[&str] = &[
        "orders",
        "sales-orders",
        "sales-returns",
        "payments",
        "reconciliations",
        "ar-reconciliations",
        "products",
        "color-cards",
        "dashboard",
    ];
    if EXACT_PATHS.contains(&rest) {
        return true;
    }
    match rest.strip_prefix("sales-orders/") {
        Some(id) => !id.is_empty() && !id.contains('/') && id.bytes().all(|b| b.is_ascii_digit()),
        None => false,
    }
}

/// 路径是否仅需认证（严格精确匹配，语义与 [`is_public_path`] 一致，不做子路径前缀放行）
pub fn is_auth_only_path(path: &str) -> bool {
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    AUTH_ONLY_PATHS.contains(&clean_path)
}

/// 基础参照数据只读资源清单：所有已认证角色的表单下拉都需要的公共主数据。
///
/// 用户口径（2026-12-25 #1589）：「有权限功能所需基础数据（产品/客户/仓库/部门/供应商）
/// 必须可读可选」。此前这些资源的 `read` 权限按角色逐个配，导致采购/销售/财务等
/// 非管理角色建单时下拉恒空（403 被前端静默为「无数据」），单据无法提交。
/// 本清单只放行列表/详情 GET（不含写、不含导出），写操作仍走各自 RBAC 键。
pub fn is_reference_data_read_path(path: &str, method: &str) -> bool {
    if !method.eq_ignore_ascii_case("GET") {
        return false;
    }
    let clean_path = path.split(['?', '#']).next().unwrap_or(path);
    let Some(rest) = clean_path.strip_prefix("/api/v1/erp/") else {
        return false;
    };
    const REFERENCE_PREFIXES: &[&str] = &[
        "departments",
        "warehouses",
        "products",
        "customers",
        "suppliers",
    ];
    let segments: Vec<&str> = rest.split('/').filter(|s| !s.is_empty()).collect();
    if segments.is_empty() || !REFERENCE_PREFIXES.contains(&segments[0]) {
        return false;
    }
    // 列表（无后续段）或详情（一个纯数字 ID 段，无更深层）
    if segments.len() == 1
        || (segments.len() == 2 && segments[1].bytes().all(|b| b.is_ascii_digit()))
    {
        return true;
    }
    // 产品色号子资源（/products/{id}/colors）：采购/报价表单的色号下拉所需
    if segments[0] == "products"
        && segments.len() == 3
        && segments[1].bytes().all(|b| b.is_ascii_digit())
        && segments[2] == "colors"
    {
        return true;
    }
    false
}
