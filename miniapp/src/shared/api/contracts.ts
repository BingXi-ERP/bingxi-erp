/**
 * miniapp 与后端的契约常量单一来源（阶段1 Task 3 产出，Task 5 apiClient / Task 6 会话库消费）。
 *
 * 路径一律写成 /api/v1/erp 全量形态：运行时 apiBaseUrl 只是主机地址，base 之后的相对路径
 * 不会被任何一层补全，CI 静态门 scripts/ci/miniapp-contract-check.mjs 对非全量形态直接判 MISS。
 * 本文件的导出常量按端点登记表校验：以 '/' 起头的常量逐条对 frontend/scripts/route-snapshot.txt
 * 核对（任意方法注册即算存在），写错前缀或未注册路由都会被判红，不等它被页面消费；
 * 常量定义必须留在 AST 可解析的子集内（字符串字面量或 `${已解析常量}/段` 模板），
 * 不可解析的导出常量显式判 UNRESOLVED，不提供集合或函数调用的豁免。
 * 端点在此单点定义，页面与 store 只消费常量（直接引用常量名，或经相对路径具名导入引用；
 * 同名常量出现在多个文件且本文件无声明/导入绑定时按歧义判 UNRESOLVED —— 同名那条即使其值来自
 * 函数调用等不可解析形态也算一条绑定，会连带把合法常量的引用判红）。
 * 新增端点常量前先确认快照里有对应行；
 * 例外：MINIAPP_LOGIN_PATH 对应的后端路由由阶段1计划的后续后端任务注册并进入快照，
 * 在后任务落地刷新快照前，门会对该常量判 MISS CONSTANT（契约先行的既定红，非判定器缺陷）。
 */
export const API_BASE_PATH = '/api/v1/erp'

/**
 * 分页信封的四个字段由后端 PaginatedResponse 定义；唯一严格解析点在 shared/trade.ts，
 * 任何页面与 service 读分页都必须走它，禁止探测 content/pageNo/totalPage 旧键。
 */

/** Search is an endpoint-specific exception: q/from/size in; hits/total/took_ms out.
 * The search feature strictly parses that DTO and explicitly adapts UI offsets, not page keys.
 */
export const SEARCH_PRODUCTS_PATH = `${API_BASE_PATH}/search/products`

export const SEARCH_CUSTOMERS_PATH = `${API_BASE_PATH}/search/customers`

export const SEARCH_SALES_ORDERS_PATH = `${API_BASE_PATH}/search/sales-orders`

export const SEARCH_DOC_TYPES_PATH = `${API_BASE_PATH}/search/doc-types`

export const AUTH_LOGIN_PATH = `${API_BASE_PATH}/auth/login`

export const AUTH_LOGOUT_PATH = `${API_BASE_PATH}/auth/logout`

export const AUTH_ME_PATH = `${API_BASE_PATH}/auth/me`

export const MINIAPP_LOGIN_PATH = `${API_BASE_PATH}/auth/miniapp/login`

export const USER_ME_PATH = `${API_BASE_PATH}/users/me`

export const USER_CHANGE_PASSWORD_PATH = `${API_BASE_PATH}/users/change-password`

export const USER_AVATAR_PATH = `${API_BASE_PATH}/user/avatar`
export const USER_PROFILE_PATH = `${API_BASE_PATH}/user/profile`

export const DASHBOARD_OVERVIEW_PATH = `${API_BASE_PATH}/dashboard/overview`

/** Read-only aggregates: none of these endpoints returns page/page_size/total.
 * BI retains a code:0/message/data envelope inside ApiResponse; parse both layers separately.
 */
export const BI_SALES_BY_TIME_PATH = `${API_BASE_PATH}/bi/sales/by-time`

export const BI_SALES_KPI_PATH = `${API_BASE_PATH}/bi/sales/kpi`

export const BI_SALES_BY_CUSTOMER_PATH = `${API_BASE_PATH}/bi/sales/by-customer`

export const BI_SALES_BY_PRODUCT_PATH = `${API_BASE_PATH}/bi/sales/by-product`

export const PAGE_VIEW_DAILY_PATH = `${API_BASE_PATH}/page-view/stats/by-day`

export const COLOR_CARD_DAILY_PATH = `${API_BASE_PATH}/color-cards/statistics/daily`

export const DASHBOARD_SALES_STATS_PATH = `${API_BASE_PATH}/dashboard/sales-stats`

export const CUSTOMERS_PATH = `${API_BASE_PATH}/crm/customers`

export const CUSTOMER_DETAIL_PATH = `${CUSTOMERS_PATH}/{id}`

export const CUSTOMER_SELECT_PATH = `${CUSTOMERS_PATH}/select`

export const CUSTOMER_FOLLOW_UPS_PATH = `${CUSTOMER_DETAIL_PATH}/follow-ups`

export const PRODUCTS_PATH = `${API_BASE_PATH}/products`

export const PRODUCT_COLORS_PATH = `${API_BASE_PATH}/products/{id}/colors`

export const PRODUCT_COLOR_DETAIL_PATH = `${PRODUCT_COLORS_PATH}/{color_id}`

export const PRODUCT_DETAIL_PATH = `${API_BASE_PATH}/products/{id}`

export const PRODUCT_SELECT_PATH = `${API_BASE_PATH}/products/select`

export const WAREHOUSE_SELECT_PATH = `${API_BASE_PATH}/warehouses/select`

export const AR_CUSTOMER_OUTSTANDING_PATH = `${API_BASE_PATH}/ar/invoices/customer-outstanding`

export const COLOR_CARDS_PATH = `${API_BASE_PATH}/color-cards`

export const COLOR_CARD_DETAIL_PATH = `${COLOR_CARDS_PATH}/{id}`

export const COLOR_CARD_ITEMS_PATH = `${COLOR_CARD_DETAIL_PATH}/items`

export const COLOR_CARD_ITEM_DETAIL_PATH = `${COLOR_CARD_ITEMS_PATH}/{item_id}`

export const ORDERS_PATH = `${API_BASE_PATH}/sales/orders`

export const ORDER_DETAIL_PATH = `${ORDERS_PATH}/{id}`

export const ORDER_SUBMIT_PATH = `${ORDER_DETAIL_PATH}/submit`

export const ORDER_APPROVE_PATH = `${ORDER_DETAIL_PATH}/approve`

export const ORDER_REJECT_PATH = `${ORDER_DETAIL_PATH}/reject`

export const ORDER_CANCEL_PATH = `${ORDER_DETAIL_PATH}/cancel`

export const ORDER_SHIP_PATH = `${ORDER_DETAIL_PATH}/ship`

export const ORDER_COMPLETE_PATH = `${ORDER_DETAIL_PATH}/complete`

export const ORDER_PRINT_PATH = `${ORDER_DETAIL_PATH}/print`

export const ORDER_DELIVERIES_PATH = `${ORDER_DETAIL_PATH}/deliveries`
export const ORDER_DELIVERY_CANCEL_PATH = `${ORDER_DETAIL_PATH}/deliveries/{delivery_id}/cancel`
export const ORDER_DELIVERY_SIGN_PATH = `${ORDER_DETAIL_PATH}/deliveries/{delivery_id}/sign`

export const PAYMENTS_PATH = `${API_BASE_PATH}/ar/payments`

export const PAYMENT_DETAIL_PATH = `${PAYMENTS_PATH}/{id}`

export const PAYMENT_CONFIRM_PATH = `${PAYMENT_DETAIL_PATH}/confirm`

export const PAYMENT_CANCEL_PATH = `${PAYMENT_DETAIL_PATH}/cancel`

export const AR_COLLECTION_PRINT_PATH = `${API_BASE_PATH}/ar/collections/{id}/print`

export const PRINT_TASKS_PATH = `${API_BASE_PATH}/print-tasks`

export const PRINT_TASK_DETAIL_PATH = `${PRINT_TASKS_PATH}/{id}`

export const SALES_RETURNS_PATH = `${API_BASE_PATH}/sales/sales-returns`

export const SALES_RETURN_DETAIL_PATH = `${SALES_RETURNS_PATH}/{id}`

export const SALES_RETURN_ITEMS_PATH = `${SALES_RETURN_DETAIL_PATH}/items`

export const SALES_RETURN_SUBMIT_PATH = `${SALES_RETURN_DETAIL_PATH}/submit`

export const SALES_RETURN_APPROVE_PATH = `${SALES_RETURN_DETAIL_PATH}/approve`

export const SALES_RETURN_REJECT_PATH = `${SALES_RETURN_DETAIL_PATH}/reject`

export const SALES_RETURN_EXECUTE_PATH = `${SALES_RETURN_DETAIL_PATH}/execute`

export const SALES_RETURN_PRINT_PATH = `${SALES_RETURN_DETAIL_PATH}/print`

export const NOTIFICATIONS_PATH = `${API_BASE_PATH}/notifications`

export const NOTIFICATION_DETAIL_PATH = `${NOTIFICATIONS_PATH}/{id}`

export const NOTIFICATION_UNREAD_COUNT_PATH = `${NOTIFICATIONS_PATH}/unread-count`

export const NOTIFICATION_READ_PATH = `${NOTIFICATION_DETAIL_PATH}/read`

export const NOTIFICATION_BATCH_READ_PATH = `${NOTIFICATIONS_PATH}/batch-read`

export const NOTIFICATION_READ_ALL_PATH = `${NOTIFICATIONS_PATH}/read-all`

export const OA_ANNOUNCEMENTS_PATH = `${API_BASE_PATH}/oa-announcements`

export const OA_ANNOUNCEMENT_DETAIL_PATH = `${OA_ANNOUNCEMENTS_PATH}/{id}`

export const REPLENISHMENT_SUGGESTIONS_PATH = `${API_BASE_PATH}/material-shortage/replenishment`

export const SHORTAGE_THRESHOLD_PATH = `${API_BASE_PATH}/material-shortage/threshold`

export const COMPANY_PROFILE_PATH = `${API_BASE_PATH}/company-profile`
