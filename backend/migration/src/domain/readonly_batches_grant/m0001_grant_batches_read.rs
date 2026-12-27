//! 库存批次只读补授：给八角色中的七个非仓管角色补 `batches:read`（存量库通道）。
//!
//! 测试方实测「库存批次仅仓库账号返回 200，销售/物流等返回 403」，根因是
//! `/inventory/batches` 读键 `batches:read` 仅授予 warehouse_keeper。按测试方口径
//! 库存列表/批次/可用量只读端点对销售等岗位放行、写端点仍 403，故只补 read 一键，
//! 不授 create/update/delete。三通道同口径：通道① `init_service_ops/permission.rs`
//! 七角色分组；通道② 本迁移（按 roles.code 反查 id、ON CONFLICT DO NOTHING 幂等）；
//! 通道③ `frontend/e2e/global-setup.ts` 的 SHELL_PERMISSIONS。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0001_grant_batches_read"
    }
}

/// 受授角色码（`init_service_ops/role.rs` 种子码，按码反查 id，不硬编 id）
const ROLE_CODES: &[&str] = &[
    "sales_manager",
    "sales_rep",
    "logistics_coordinator",
    "production_manager",
    "quality_inspector",
    "finance_manager",
    "purchase_clerk",
];

/// 授予的 (resource_type, action) 单枚，逐字符同于通道① 的 APPROVER_KEYS
const APPROVER_KEYS: &[(&str, &str)] = &[("batches", "read")];

/// 角色码写成 SQL 数组字面量
fn sql_array(codes: &[&str]) -> String {
    let items: Vec<String> = codes.iter().map(|c| format!("'{c}'")).collect();
    format!("ARRAY[{}]::text[]", items.join(", "))
}

/// (resource_type, action) 写成 VALUES 行（供补授循环遍历）
fn values_rows(rows: &[(&str, &str)]) -> String {
    rows.iter()
        .map(|(res, act)| format!("('{}', '{}')", res, act))
        .collect::<Vec<String>>()
        .join(",\n                ")
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let arr = sql_array(ROLE_CODES);
        let rows = values_rows(APPROVER_KEYS);
        let sql = format!(
            r#"
-- 1) 非致命可见化：命中角色数与缺失角色码（0 命中属新装库正常时序，不判失败）
DO $$
DECLARE
    hit INTEGER;
    miss TEXT;
BEGIN
    SELECT COUNT(*) INTO hit FROM "roles" WHERE "code" = ANY({arr});
    SELECT string_agg(t, ', ' ORDER BY t)
      INTO miss
      FROM (
        SELECT a AS t FROM unnest({arr}) a
         WHERE NOT EXISTS (SELECT 1 FROM "roles" r WHERE r."code" = a)
      ) m;
    IF hit = 0 THEN
        RAISE NOTICE '库存批次只读补授：目标角色码在当前库一个都不存在，本次未授予任何权限。若是「迁移早于系统初始化建角色」的新装库属正常时序（通道① init 角色矩阵按同口径授予），否则请核对 roles.code 是否被改名。';
    ELSE
        RAISE NOTICE '库存批次只读补授：命中 % 个角色；当前库不存在的角色码：%（自动跳过，不静默丢弃）', hit, COALESCE(miss, '无');
    END IF;
END
$$;

-- 2) 只读键 × 命中角色的幂等补授（冲突目标 = uq_role_permissions_role_resource_action 的真实列集合）
DO $$
DECLARE
    v_role RECORD;
    v_key RECORD;
    v_rows INTEGER;
    v_denied INTEGER;
BEGIN
    FOR v_role IN SELECT "id" AS role_id, "code" AS role_code
                    FROM "roles"
                   WHERE "code" = ANY({arr})
                   ORDER BY "code"
    LOOP
        FOR v_key IN SELECT * FROM (VALUES
                {rows}
        ) AS k(res_name, act_name)
        LOOP
            INSERT INTO "role_permissions"
                ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
            VALUES (v_role.role_id, v_key.res_name, v_key.act_name, true, NOW(), NOW())
            ON CONFLICT ("role_id", "resource_type", "action") DO NOTHING;
            GET DIAGNOSTICS v_rows = ROW_COUNT;
            IF v_rows > 0 THEN
                RAISE NOTICE '库存批次只读补授：角色=% 键=%:% 实写 % 行',
                    v_role.role_code, v_key.res_name, v_key.act_name, v_rows;
            ELSE
                SELECT COUNT(*) INTO v_denied FROM "role_permissions" x
                 WHERE x."role_id" = v_role.role_id
                   AND x."resource_type" = v_key.res_name
                   AND x."action" = v_key.act_name
                   AND x."allowed" = false;
                IF v_denied > 0 THEN
                    RAISE WARNING '库存批次只读补授：角色=% 键=%:% 库里已是同键显式拒绝行（allowed=false），按不覆盖人工裁定的口径保留现状',
                        v_role.role_code, v_key.res_name, v_key.act_name;
                ELSE
                    RAISE NOTICE '库存批次只读补授：角色=% 键=%:% 既有 allowed=true 授权行，幂等跳过',
                        v_role.role_code, v_key.res_name, v_key.act_name;
                END IF;
            END IF;
        END LOOP;
    END LOOP;
END
$$;
"#,
            arr = arr,
            rows = rows,
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let arr = sql_array(ROLE_CODES);
        let pairs = values_rows(APPROVER_KEYS);
        let sql = format!(
            r#"
-- 只回收「目标角色码 × 本域只读键」的授权行：其它角色、其它动作、通配授予一律不动。
DO $$
DECLARE
    v_rows INTEGER;
BEGIN
    DELETE FROM "role_permissions" rp
     USING "roles" r
     WHERE r."id" = rp."role_id"
       AND r."code" = ANY({arr})
       AND (rp."resource_type", rp."action") IN (
                {pairs}
       );
    GET DIAGNOSTICS v_rows = ROW_COUNT;
    RAISE NOTICE '库存批次只读补授回退：按角色码与只读键收窄回收，实删 % 行', v_rows;
END
$$;
"#,
            arr = arr,
            pairs = pairs,
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }
}
