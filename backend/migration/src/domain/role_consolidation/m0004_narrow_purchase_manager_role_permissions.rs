//! purchase_manager 采购主管职责收窄的存量库同步：回收执行类越界/幽界授权。
//!
//! 职责分离重排：采购主管只审批+只读监督，执行权归 purchase_clerk。init 对存量库
//! 只补不删，以下已落库行需显式回收：
//! - purchase-orders:update/delete（改删归 clerk）
//! - sku-mappings:update/delete/import（对照表维护归 clerk；delete 无端点是幽灵授权）
//! - supplier-products:update / supplier-product-colors:update（目录维护归 clerk）
//! - suppliers:*/supplier-evaluations:* 通配（收窄为 read，建改归 clerk）
//! - contract-templates:update（模板维护归 system_admin）
//!
//! 幂等：精确 (resource, action) 删除，缺行 DELETE 0 属正常；read 补插用 NOT EXISTS。
//! down 恢复被回收行，不删补插的 read。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0004_narrow_purchase_manager_role_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_mgr INTEGER;
    v_revoked INTEGER;
    v_reads INTEGER;
BEGIN
    SELECT id INTO v_mgr FROM "roles" WHERE "code" = 'purchase_manager' LIMIT 1;
    IF v_mgr IS NULL THEN
        RAISE NOTICE 'purchase_manager 不存在，本次未处理';
        RETURN;
    END IF;

    DELETE FROM "role_permissions" p
     USING (VALUES ('purchase-orders','update'),('purchase-orders','delete'),
                   ('sku-mappings','update'),('sku-mappings','delete'),('sku-mappings','import'),
                   ('supplier-products','update'),('supplier-product-colors','update'),
                   ('suppliers','*'),('supplier-evaluations','*'),
                   ('contract-templates','update')) AS v(res, act)
     WHERE p."role_id" = v_mgr AND p."resource_type" = v.res AND p."action" = v.act;
    GET DIAGNOSTICS v_revoked = ROW_COUNT;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_mgr, v.res, 'read', TRUE, NOW(), NOW()
      FROM (VALUES ('suppliers'),('supplier-evaluations')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_mgr AND q."resource_type" = v.res
              AND q."action" = 'read' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_reads = ROW_COUNT;

    RAISE NOTICE 'purchase_manager 收窄：回收 % 行、补只读 % 行', v_revoked, v_reads;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_mgr INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_mgr FROM "roles" WHERE "code" = 'purchase_manager' LIMIT 1;
    IF v_mgr IS NULL THEN
        RAISE NOTICE 'purchase_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_mgr, v.res, v.act, TRUE, NOW(), NOW()
      FROM (VALUES ('purchase-orders','update'),('purchase-orders','delete'),
                   ('sku-mappings','update'),('sku-mappings','delete'),('sku-mappings','import'),
                   ('supplier-products','update'),('supplier-product-colors','update'),
                   ('suppliers','*'),('supplier-evaluations','*'),
                   ('contract-templates','update')) AS v(res, act)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_mgr AND q."resource_type" = v.res
              AND q."action" = v.act AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'purchase_manager down：恢复 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
