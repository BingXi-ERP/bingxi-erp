//! m0151：销售/生产订单审批首节点旧单人配置同步为岗位或签。
use sea_orm_migration::prelude::*;

/// 构造单节点或签配置的更新 SQL（start → approve_task → end + node_modes）。
///
/// 入参 `role_code` 为岗位角色编码；`assignee_ids` 与 `assignee_value` 均在 SQL 内按当前启用
/// 用户实时聚合，避免把用户集合冻结在迁移文本里。
fn sync_sales_order_definition_sql(role_code: &str) -> String {
    format!(
        r#"
UPDATE "bpm_process_definition" AS d
SET "config" = jsonb_build_object(
    'nodes', jsonb_build_array(
        jsonb_build_object('id', 'start', 'name', '提交审批', 'type', 'start_event'),
        jsonb_build_object(
            'id', 'approve_task',
            'name', '人工审批',
            'type', 'user_task',
            'assignee_type', 'user',
            'assignee_value', (SELECT min(u."id") FROM "users" u JOIN "roles" r ON r."id" = u."role_id" WHERE r."code" = '{role_code}' AND u."is_active"),
            'assignee_ids', (SELECT jsonb_agg(u."id" ORDER BY u."id") FROM "users" u JOIN "roles" r ON r."id" = u."role_id" WHERE r."code" = '{role_code}' AND u."is_active")
        ),
        jsonb_build_object('id', 'end', 'name', '完成', 'type', 'end_event')
    ),
    'edges', jsonb_build_array(
        jsonb_build_object('source', 'start', 'target', 'approve_task'),
        jsonb_build_object('source', 'approve_task', 'target', 'end')
    ),
    'node_modes', jsonb_build_object('approve_task', 'orsign')
),
"updated_at" = now()
WHERE d."code" = 'sales_order_approval'
  AND EXISTS (SELECT 1 FROM jsonb_array_elements(d."config"->'nodes') n
              WHERE n->>'id' = 'approve_task' AND n->'assignee_ids' IS NULL)
  AND (d."config"->'node_modes' IS NULL
       OR d."config"->'node_modes'->>'approve_task' IS NULL
       OR d."config"->'node_modes'->>'approve_task' <> 'orsign')
  AND EXISTS (
      SELECT 1 FROM "users" u JOIN "roles" r ON r."id" = u."role_id"
      WHERE r."code" = '{role_code}' AND u."is_active"
  );
"#
    )
}

fn sync_production_order_definition_sql(role_code: &str) -> String {
    format!(
        r#"
UPDATE "bpm_process_definition" AS d
SET "config" = jsonb_build_object(
    'nodes', jsonb_build_array(
        jsonb_build_object('id', 'start', 'name', '提交审批', 'type', 'start_event'),
        jsonb_build_object(
            'id', 'approve_task',
            'name', '人工审批',
            'type', 'user_task',
            'assignee_type', 'user',
            'assignee_value', (SELECT min(u."id") FROM "users" u JOIN "roles" r ON r."id" = u."role_id" WHERE r."code" = '{role_code}' AND u."is_active"),
            'assignee_ids', (SELECT jsonb_agg(u."id" ORDER BY u."id") FROM "users" u JOIN "roles" r ON r."id" = u."role_id" WHERE r."code" = '{role_code}' AND u."is_active")
        ),
        jsonb_build_object('id', 'end', 'name', '完成', 'type', 'end_event')
    ),
    'edges', jsonb_build_array(
        jsonb_build_object('source', 'start', 'target', 'approve_task'),
        jsonb_build_object('source', 'approve_task', 'target', 'end')
    ),
    'node_modes', jsonb_build_object('approve_task', 'orsign')
),
"updated_at" = now()
WHERE d."code" = 'production_order_approval'
  AND EXISTS (SELECT 1 FROM jsonb_array_elements(d."config"->'nodes') n
              WHERE n->>'id' = 'approve_task' AND n->'assignee_ids' IS NULL)
  AND (d."config"->'node_modes' IS NULL
       OR d."config"->'node_modes'->>'approve_task' IS NULL
       OR d."config"->'node_modes'->>'approve_task' <> 'orsign')
  AND EXISTS (
      SELECT 1 FROM "users" u JOIN "roles" r ON r."id" = u."role_id"
      WHERE r."code" = '{role_code}' AND u."is_active"
  );
"#
    )
}

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0151_bpm_assignee_sync"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(&sync_sales_order_definition_sql("sales_manager"))
            .await?;
        conn.execute_unprepared(&sync_production_order_definition_sql("production_manager"))
            .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 数据同步无可逆快照：回滚仅确认连接可用，不反向改写已同步的或签配置。
        manager
            .get_connection()
            .execute_unprepared("SELECT 1;")
            .await?;
        Ok(())
    }
}
