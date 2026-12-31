//! 邮件模板内置默认种子：`email_templates` 表此前无任何初始数据，模板管理页首屏为空。
//!
//! 按前端模板表单的 `template_type` 词表（system / order / approval / inventory / custom）
//! 各预置一条可直接编辑启用的默认模板，幂等插入（按 code 判重），不覆盖用户已改数据。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_email_templates_default_seed"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
INSERT INTO "email_templates"
    ("name", "code", "subject_template", "body_template", "template_type",
     "variables", "description", "is_active", "status", "created_by")
SELECT
    '系统通知', 'system_notification',
    '[{{site_name}}] {{title}}',
    '<p>{{content}}</p>',
    'system',
    '["site_name","title","content"]'::jsonb,
    '系统通知默认模板',
    TRUE, 'ACTIVE', 0
WHERE NOT EXISTS (SELECT 1 FROM "email_templates" WHERE "code" = 'system_notification');

INSERT INTO "email_templates"
    ("name", "code", "subject_template", "body_template", "template_type",
     "variables", "description", "is_active", "status", "created_by")
SELECT
    '订单通知', 'order_notification',
    '[{{site_name}}] 订单 {{order_no}} 状态更新',
    '<p>订单 {{order_no}} 状态：{{status}}</p>',
    'order',
    '["site_name","order_no","status"]'::jsonb,
    '销售订单状态通知默认模板',
    TRUE, 'ACTIVE', 0
WHERE NOT EXISTS (SELECT 1 FROM "email_templates" WHERE "code" = 'order_notification');

INSERT INTO "email_templates"
    ("name", "code", "subject_template", "body_template", "template_type",
     "variables", "description", "is_active", "status", "created_by")
SELECT
    '审批通知', 'approval_notification',
    '[{{site_name}}] 待审批：{{title}}',
    '<p>您有一条待审批事项：{{title}}</p><p>{{content}}</p>',
    'approval',
    '["site_name","title","content"]'::jsonb,
    '流程审批待办通知默认模板',
    TRUE, 'ACTIVE', 0
WHERE NOT EXISTS (SELECT 1 FROM "email_templates" WHERE "code" = 'approval_notification');

INSERT INTO "email_templates"
    ("name", "code", "subject_template", "body_template", "template_type",
     "variables", "description", "is_active", "status", "created_by")
SELECT
    '库存预警', 'inventory_alert',
    '[{{site_name}}] 库存预警：{{product_name}}',
    '<p>产品 {{product_name}} 当前库存 {{current_stock}}，低于阈值 {{threshold}}。</p>',
    'inventory',
    '["site_name","product_name","current_stock","threshold"]'::jsonb,
    '库存预警通知默认模板',
    TRUE, 'ACTIVE', 0
WHERE NOT EXISTS (SELECT 1 FROM "email_templates" WHERE "code" = 'inventory_alert');

INSERT INTO "email_templates"
    ("name", "code", "subject_template", "body_template", "template_type",
     "variables", "description", "is_active", "status", "created_by")
SELECT
    '自定义模板', 'custom_default',
    '[{{site_name}}] {{title}}',
    '<p>{{content}}</p>',
    'custom',
    '["site_name","title","content"]'::jsonb,
    '自定义邮件默认模板',
    TRUE, 'ACTIVE', 0
WHERE NOT EXISTS (SELECT 1 FROM "email_templates" WHERE "code" = 'custom_default');
"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"
DELETE FROM "email_templates"
WHERE "code" IN ('system_notification', 'order_notification', 'approval_notification',
                 'inventory_alert', 'custom_default');
"#,
        )
        .await?;
        Ok(())
    }
}
