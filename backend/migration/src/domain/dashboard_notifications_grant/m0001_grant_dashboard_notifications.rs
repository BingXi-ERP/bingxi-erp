//! 仪表盘/通知基础可用补授：给八角色补 dashboard:read、notifications:read、notifications:delete（存量库通道）。
//!
//! 测试方 258 项清单中八角色均有仪表盘读取、通知读取/删除，属既有实测记录而非新增扩权。
//! 按口径八角色登录均可进仪表盘、可读可删本人通知（不得删他人通知），无权限入口不显示、
//! 直访拦截不变。三通道同口径：通道① init_service_ops/permission.rs 八角色分组；通道② 本迁移
//! （按 roles.code 反查 id、ON CONFLICT DO NOTHING 幂等、allowed=false 显式拒绝行不覆盖）；
//! 通道③ frontend/e2e/global-setup.ts 的 SHELL_PERMISSIONS。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0001_grant_dashboard_notifications"
    }
}

/// 受授角色码（`init_service_ops/role.rs` 种子码，按码反查 id，不硬编 id）
const ROLE_CODES: &[&str] = &[
    "sales_manager",
    "sales_rep",
    "production_manager",
    "quality_inspector",
    "warehouse_keeper",
    "logistics_coordinator",
    "finance_manager",
    "purchase_clerk",
];

/// 授予的 (resource_type, action) 单枚，逐字符同于通道① 的键
const GRANTED_KEYS: &[(&str, &str)] = &[
    ("dashboard", "read"),
    ("notifications", "read"),
    ("notifications", "delete"),
];

fn sql_array(codes: &[&str]) -> String {
    let items: Vec<String> = codes.iter().map(|c| format!("'{c}'")).collect();
    format!("ARRAY[{}]::text[]", items.join(", "))
}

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
        let rows = values_rows(GRANTED_KEYS);
        let sql = format!(
            r#"
-- 1) 非致命可见化：命中角色数与缺失角色码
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
        RAISE NOTICE '仪表盘/通知补授：目标角色码在当前库一个都不存在，本次未授予任何权限（新装库时序，通道①按同口径授予）。';
    ELSE
        RAISE NOTICE '仪表盘/通知补授：命中 % 个角色；当前库不存在的角色码：%（自动跳过，不静默丢弃）', hit, COALESCE(miss, '无');
    END IF;
END
$$;

-- 2) 基础键 × 命中角色的幂等补授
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
                RAISE NOTICE '仪表盘/通知补授：角色=% 键=%:% 实写 % 行',
                    v_role.role_code, v_key.res_name, v_key.act_name, v_rows;
            ELSE
                SELECT COUNT(*) INTO v_denied FROM "role_permissions" x
                 WHERE x."role_id" = v_role.role_id
                   AND x."resource_type" = v_key.res_name
                   AND x."action" = v_key.act_name
                   AND x."allowed" = false;
                IF v_denied > 0 THEN
                    RAISE WARNING '仪表盘/通知补授：角色=% 键=%:% 已是同键显式拒绝行（allowed=false），保留现状不覆盖',
                        v_role.role_code, v_key.res_name, v_key.act_name;
                ELSE
                    RAISE NOTICE '仪表盘/通知补授：角色=% 键=%:% 既有 allowed=true 授权行，幂等跳过',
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
        let pairs = values_rows(GRANTED_KEYS);
        let sql = format!(
            r#"
-- 只回收「目标角色码 × 本域基础键」的授权行：其它角色、其它动作、通配授予一律不动。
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
    RAISE NOTICE '仪表盘/通知补授回退：按角色码与基础键收窄回收，实删 % 行', v_rows;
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
