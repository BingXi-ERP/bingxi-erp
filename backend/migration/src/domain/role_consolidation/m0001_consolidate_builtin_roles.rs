//! 内置角色精简（41→29）的存量库回收：把 12 个细分执行岗的用户与授权并到各域正主，再删角色行。
//!
//! ## 为什么合并
//! 面料纺织 ERP 原先按岗位细分播种了 41 个内置角色，其中 12 个是"经理岗之外的细分执行岗"
//! （如寻源专员/仓库经理/后整理主管/化验室技术员/染色配方主管/胚布管理员/染化料管理员/
//! 设备维护主管/验布员/成本会计/报关专员/客户服务）。细分过细导致角色膨胀、权限矩阵维护成本高。
//! 本次按业务域粗合并到 29 个：执行岗并入同域经理岗或主执行岗，授权行一并带过去。
//!
//! ## 合并对（细分岗 → 正主）
//! customer_service→sales_rep、sourcing_specialist→purchase_clerk、
//! warehouse_manager→inventory_manager、finishing_master/lab_technician/dye_recipe_master→dyeing_master、
//! greige_manager/chemical_manager/maintenance_supervisor→production_manager、
//! fabric_inspector→quality_inspector、cost_accountant→accountant、customs_specialist→logistics_coordinator。
//!
//! ## 三条通道都要动（与 role_alias_withdrawal 同口径）
//! 1. `users.role_id`（登录态实际读取列，FK NO ACTION）
//! 2. `user_role` 关联表（uniq_user_role 唯一键，FK CASCADE）——先删"用户已同时挂别名与正主"的重复行再改
//! 3. `role_permissions`——把别名岗的授权行**并入正主**（正主已有同 (resource_type,resource_id,action)
//!    则删别名行防重复，否则改 role_id 指向正主），而不是像零授权别名岗那样直接删。
//!
//! ## 不销毁人工配置
//! `data_permissions` / `field_permissions` 对 roles 是 NO ACTION 外键且存人工配置。别名岗若在
//! 这两张表有行，保留角色行并 RAISE WARNING 点名交人工处置；无行时才删角色行。
//!
//! ## 幂等
//! 别名岗不存在（新装库已不播种或本域已跑过）→ RAISE NOTICE 跳过。正主不存在 → RAISE EXCEPTION
//! 中止（把人并进不存在的角色比留着更糟）。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0001_consolidate_builtin_roles"
    }
}

/// (别名岗码, 正主岗码, 别名岗名称, 别名岗描述, 别名岗 data_scope)
/// 名称与描述取 init_service_ops/role.rs 撤销前的种子原值，供 down 重建时逐字恢复。
const CONSOLIDATE_PAIRS: &[(&str, &str, &str, &str, &str)] = &[
    (
        "customer_service",
        "sales_rep",
        "客户服务",
        "客户服务与售后跟进",
        "self",
    ),
    (
        "sourcing_specialist",
        "purchase_clerk",
        "寻源专员",
        "供应商开发与寻源询价",
        "self",
    ),
    (
        "warehouse_manager",
        "inventory_manager",
        "仓库经理",
        "仓库业务管理与调拨审批",
        "dept",
    ),
    (
        "finishing_master",
        "dyeing_master",
        "后整理主管",
        "定型预缩柔软等后整理工序",
        "self",
    ),
    (
        "lab_technician",
        "dyeing_master",
        "化验室技术员",
        "打样配方开发与颜色管理",
        "self",
    ),
    (
        "dye_recipe_master",
        "dyeing_master",
        "染色配方主管",
        "染色配方管理与审批发布",
        "self",
    ),
    (
        "greige_manager",
        "production_manager",
        "胚布管理员",
        "胚布采购库存与委托加工",
        "self",
    ),
    (
        "chemical_manager",
        "production_manager",
        "染化料管理员",
        "染料助剂化学品采购存储领用",
        "self",
    ),
    (
        "maintenance_supervisor",
        "production_manager",
        "设备维护主管",
        "设备管理与维修计划",
        "self",
    ),
    (
        "fabric_inspector",
        "quality_inspector",
        "验布员",
        "面料检验与十项物理指标检测",
        "self",
    ),
    (
        "cost_accountant",
        "accountant",
        "成本会计",
        "成本核算与成本分析",
        "self",
    ),
    (
        "customs_specialist",
        "logistics_coordinator",
        "报关专员",
        "进出口报关与贸易合规",
        "self",
    ),
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (alias, canonical, _name, _desc, _scope) in CONSOLIDATE_PAIRS {
            let sql = format!(
                r#"
DO $$
DECLARE
    v_alias INTEGER;
    v_canon INTEGER;
    v_dupe INTEGER;
    v_moved INTEGER;
    v_users INTEGER;
    v_merged INTEGER;
    v_dropped INTEGER;
    v_cfg INTEGER;
BEGIN
    SELECT id INTO v_alias FROM "roles" WHERE "code" = '{alias}' LIMIT 1;
    IF v_alias IS NULL THEN
        RAISE NOTICE '细分岗 {alias} 合并：当前库不存在该角色码，本次未处理（新装库已不播种或本域已执行过均属正常）';
        RETURN;
    END IF;

    SELECT id INTO v_canon FROM "roles" WHERE "code" = '{canonical}' LIMIT 1;
    IF v_canon IS NULL THEN
        RAISE EXCEPTION '细分岗 {alias} 合并：正主岗 {canonical} 不存在，中止迁移（不能把人并进不存在的角色）';
    END IF;

    DELETE FROM "user_role" ur
     WHERE ur."role_id" = v_alias
       AND EXISTS (SELECT 1 FROM "user_role" x WHERE x."user_id" = ur."user_id" AND x."role_id" = v_canon);
    GET DIAGNOSTICS v_dupe = ROW_COUNT;

    UPDATE "user_role" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_moved = ROW_COUNT;

    UPDATE "users" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_users = ROW_COUNT;

    -- 授权并入正主：正主已有同 (resource_type,resource_id,action) 的，删别名行防重复；
    -- 其余把 role_id 改指正主（保住 allowed 取值）。
    DELETE FROM "role_permissions" a
     WHERE a."role_id" = v_alias
       AND EXISTS (
           SELECT 1 FROM "role_permissions" b
            WHERE b."role_id" = v_canon
              AND b."resource_type" = a."resource_type"
              AND COALESCE(b."resource_id", -1) = COALESCE(a."resource_id", -1)
              AND b."action" = a."action"
       );
    GET DIAGNOSTICS v_dropped = ROW_COUNT;

    UPDATE "role_permissions" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_merged = ROW_COUNT;

    SELECT COUNT(*) INTO v_cfg FROM (
        SELECT 1 FROM "data_permissions" WHERE "role_id" = v_alias
        UNION ALL
        SELECT 1 FROM "field_permissions" WHERE "role_id" = v_alias
    ) c;

    IF v_cfg > 0 THEN
        RAISE WARNING '细分岗 {alias} 合并停在删角色前：该岗在 data_permissions 或 field_permissions 里有 % 行人工配置（外键为 NO ACTION，删角色会连带失败）。已改指向正主 {canonical} users=% 行、user_role=% 行（另删重复关联 % 行），授权并入正主 % 行（删重复 % 行），角色行保留待人工处置',
            v_cfg, v_users, v_moved, v_dupe, v_merged, v_dropped;
    ELSE
        DELETE FROM "roles" WHERE "id" = v_alias;
        RAISE NOTICE '细分岗 {alias} 已合并入 {canonical} 并删除：用户改指向 users=% 行、user_role=% 行（另删重复关联 % 行），授权并入正主 % 行（删重复 % 行），删除角色行 1 行',
            v_users, v_moved, v_dupe, v_merged, v_dropped;
    END IF;
END
$$;
"#,
                alias = alias,
                canonical = canonical,
            );
            manager.get_connection().execute_unprepared(&sql).await?;
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for (alias, _canonical, name, desc, scope) in CONSOLIDATE_PAIRS {
            let sql = format!(
                r#"
INSERT INTO "roles" ("name", "code", "description", "is_system", "is_deleted", "data_scope", "created_at", "updated_at")
VALUES ('{name}', '{alias}', '{desc}', TRUE, FALSE, '{scope}', NOW(), NOW())
ON CONFLICT ("code") DO NOTHING;
"#,
                name = name,
                alias = alias,
                desc = desc,
                scope = scope,
            );
            manager.get_connection().execute_unprepared(&sql).await?;
        }
        Ok(())
    }
}
