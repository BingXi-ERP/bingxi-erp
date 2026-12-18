//! manager 部门经理职责收窄的存量库同步：回收四枚 * 通配、补齐只读面。
//!
//! ## 为什么需要本迁移
//! 权限矩阵（init_service_ops/permission.rs）的 manager 组已收窄为只读监督 +
//! 导出审批申请人（职责分离重排：不持业务资源执行权与审批权）。init 播种对存量库
//! 只"补缺失、不删已有"，manager 的四枚 * 通配（products/orders/customers/suppliers）
//! 在存量库里仍然在册——它们同时吞掉建/改/审全部动作，与各域专职岗职责重叠，
//! 违反"不用同一角色做矩阵"的裁定，必须显式回收。
//!
//! ## 动作
//! 1. 回收 manager 的 products:*/orders:*/customers:*/suppliers:* 四行通配授权；
//! 2. 补齐四资源的 read 行（新矩阵口径），保证"看得全"的监督面不缩水；
//! 3. 其余既有键（users/roles/departments 等读面与 export-approvals）不动。
//!
//! ## 幂等
//! 通配行不存在（新装库按新矩阵播种、或本域已跑过）时 DELETE 0 行属正常；
//! read 补插用 WHERE NOT EXISTS 防重，与 role_alias_withdrawal 同口径。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0002_narrow_manager_role_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_role INTEGER;
    v_revoked INTEGER;
    v_added INTEGER;
    v_export INTEGER;
BEGIN
    SELECT id INTO v_role FROM "roles" WHERE "code" = 'manager' LIMIT 1;
    IF v_role IS NULL THEN
        RAISE NOTICE 'manager 角色不存在（新装库未播种或已停用），本次未处理';
        RETURN;
    END IF;

    DELETE FROM "role_permissions"
     WHERE "role_id" = v_role
       AND "resource_type" = ANY(ARRAY['products','orders','customers','suppliers'])
       AND "action" = '*';
    GET DIAGNOSTICS v_revoked = ROW_COUNT;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_role, r.res, 'read', TRUE, NOW(), NOW()
      FROM (VALUES ('products'),('orders'),('customers'),('suppliers')) AS r(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" p
            WHERE p."role_id" = v_role AND p."resource_type" = r.res
              AND p."action" = 'read' AND p."allowed" = TRUE
     );
    GET DIAGNOSTICS v_added = ROW_COUNT;

    -- 导出申请人面：经理是敏感导出审批链申请人本人，消费 customers/products/reports
    -- 三个 export 键必须 RBAC 放行；回收 * 通配后须逐枚补回，否则存量库申请人本人导出被拦。
    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_role, r.res, 'export', TRUE, NOW(), NOW()
      FROM (VALUES ('customers'),('products'),('reports')) AS r(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" p
            WHERE p."role_id" = v_role AND p."resource_type" = r.res
              AND p."action" = 'export' AND p."allowed" = TRUE
     );
    GET DIAGNOSTICS v_export = ROW_COUNT;

    RAISE NOTICE 'manager 职责收窄：回收通配 % 行，补只读 % 行、补导出 % 行', v_revoked, v_added, v_export;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // down 侧恢复通配行（职责收窄的逆向），不删除收窄后补的 read 行——
        // read 是通配的真子集，恢复通配后 read 行冗余但无害，避免 down 把
        // 新矩阵口径的 read 也删掉造成"回滚后比改动前更少"。
        let sql = r#"
DO $$
DECLARE
    v_role INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_role FROM "roles" WHERE "code" = 'manager' LIMIT 1;
    IF v_role IS NULL THEN
        RAISE NOTICE 'manager 角色不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_role, r.res, '*', TRUE, NOW(), NOW()
      FROM (VALUES ('products'),('orders'),('customers'),('suppliers')) AS r(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" p
            WHERE p."role_id" = v_role AND p."resource_type" = r.res
              AND p."action" = '*' AND p."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'manager down：恢复通配 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
