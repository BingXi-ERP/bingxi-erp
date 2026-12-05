//! RLS 显式模式迁移（双轨兼容第一阶段）
//!
//! 在 finance/rls_dept 已建立的 5 表策略上增加 `app.rls_mode` 放行分支：
//! - system：后台周期任务、CLI、Setup 等无请求身份的可信路径
//! - admin：显式全范围请求
//! 原有 `current_setting('app.user_id', true) IS NULL` 分支保留，旧后端/旧连接
//! 未设置模式时行为完全不变（fail-open + 应用层 apply_data_scope 兜底）。
//!
//! 本迁移不收紧任何谓词，只增加显式模式入口；逐表 fail-closed 属后续独立切片。
use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_rls_mode_domain"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
-- customers：owner_id=0 为公海行；显式 system/admin 模式整表放行
DROP POLICY IF EXISTS customers_isolation ON customers;
CREATE POLICY customers_isolation ON customers
  FOR ALL
  USING (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR owner_id = 0
    OR department_id = ANY(app_dept_ids())
  )
  WITH CHECK (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR owner_id = 0
    OR department_id = ANY(app_dept_ids())
  );

-- suppliers：历史 created_by NULL 读侧放行；写侧仍要求归属
DROP POLICY IF EXISTS suppliers_isolation ON suppliers;
CREATE POLICY suppliers_isolation ON suppliers
  FOR ALL
  USING (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR created_by IS NULL
    OR created_by = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  )
  WITH CHECK (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR created_by = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  );

-- sales_orders：历史 created_by NULL 读侧放行；写侧仍要求归属
DROP POLICY IF EXISTS sales_orders_isolation ON sales_orders;
CREATE POLICY sales_orders_isolation ON sales_orders
  FOR ALL
  USING (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR created_by IS NULL
    OR created_by = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  )
  WITH CHECK (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR created_by = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  );

-- crm_lead：lead_status='pool' 为公海读侧放行
DROP POLICY IF EXISTS crm_lead_isolation ON crm_lead;
CREATE POLICY crm_lead_isolation ON crm_lead
  FOR ALL
  USING (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR lead_status = 'pool'
    OR department_id = ANY(app_dept_ids())
  )
  WITH CHECK (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  );

-- crm_opportunity：无公海态
DROP POLICY IF EXISTS crm_opportunity_isolation ON crm_opportunity;
CREATE POLICY crm_opportunity_isolation ON crm_opportunity
  FOR ALL
  USING (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  )
  WITH CHECK (
    current_setting('app.rls_mode', true) IN ('system', 'admin')
    OR current_setting('app.user_id', true) IS NULL
    OR owner_id = current_setting('app.user_id', true)::int
    OR department_id = ANY(app_dept_ids())
  );
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 回滚到 rls_dept 的原策略：仅去掉 rls_mode 分支，保持其余谓词不变。
        let sql = r#"
DROP POLICY IF EXISTS customers_isolation ON customers;
CREATE POLICY customers_isolation ON customers FOR ALL
USING (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR owner_id = 0 OR department_id = ANY(app_dept_ids()))
WITH CHECK (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR owner_id = 0 OR department_id = ANY(app_dept_ids()));
DROP POLICY IF EXISTS suppliers_isolation ON suppliers;
CREATE POLICY suppliers_isolation ON suppliers FOR ALL
USING (current_setting('app.user_id', true) IS NULL OR created_by IS NULL OR created_by = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()))
WITH CHECK (current_setting('app.user_id', true) IS NULL OR created_by = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()));
DROP POLICY IF EXISTS sales_orders_isolation ON sales_orders;
CREATE POLICY sales_orders_isolation ON sales_orders FOR ALL
USING (current_setting('app.user_id', true) IS NULL OR created_by IS NULL OR created_by = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()))
WITH CHECK (current_setting('app.user_id', true) IS NULL OR created_by = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()));
DROP POLICY IF EXISTS crm_lead_isolation ON crm_lead;
CREATE POLICY crm_lead_isolation ON crm_lead FOR ALL
USING (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR lead_status = 'pool' OR department_id = ANY(app_dept_ids()))
WITH CHECK (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()));
DROP POLICY IF EXISTS crm_opportunity_isolation ON crm_opportunity;
CREATE POLICY crm_opportunity_isolation ON crm_opportunity FOR ALL
USING (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()))
WITH CHECK (current_setting('app.user_id', true) IS NULL OR owner_id = current_setting('app.user_id', true)::int OR department_id = ANY(app_dept_ids()));
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
