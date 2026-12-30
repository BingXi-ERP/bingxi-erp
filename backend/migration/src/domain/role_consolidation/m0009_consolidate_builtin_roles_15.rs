//! 内置角色精简（31→15）的存量库回收：把 16 个细分/经理岗的用户与授权并到各域正主，
//! 再删角色行，并同步 role_conflicts 互斥对的编码。
//!
//! ## 为什么合并
//! 内置角色按业务域粗合并到 15 个：管理员（含系统管理员/运维）、总经理（含副总/部门经理）、
//! 财务（含会计）、出纳、人事（含专员）、采购（含采购经理）、销售管理（含总监/CRM经理）、
//! 销售执行（含CRM专员）、生产（含染色主管）、操作员、仓储（含库存经理）、物流、
//! 质量安全（含质检经理/安全）、审计分析（含数据分析）、客户外部。合并只收敛角色定义与
//! 授权矩阵，账号实际权限、审计与行级约束仍以账号自身授权为准。
//!
//! ## 合并对（旧岗 → 正主）
//! 系统管理员/运维→admin、副总/部门经理→gm、会计→finance、人事专员→hr、
//! 采购经理/采购员→purchase、销售总监/CRM经理→sales_manager、CRM专员→sales_rep、
//! 生产经理/染色主管→production、行政助理→operator、库存经理/仓管→warehouse、
//! 物流协调→logistics、质检经理/检验员/安全员→quality_safety、数据分析→auditor。
//!
//! ## 三条通道都要动（与 m0001 同口径）
//! 1. `users.role_id`（登录态实际读取列，FK NO ACTION）
//! 2. `user_role` 关联表（uniq_user_role 唯一键，FK CASCADE）——先删"用户已同时挂别名与正主"的重复行再改
//! 3. `role_permissions`——把别名岗的授权行**并入正主**（正主已有同 (resource_type,resource_id,action)
//!    则删别名行防重复，否则改 role_id 指向正主），而不是像零授权别名岗那样直接删。
//!
//! ## 先建正主再并岗（顺序契约）
//! 7 枚新正主码（finance/hr/purchase/production/warehouse/logistics/quality_safety）在存量库
//! 可能不存在，**必须先 INSERT 正主角色行**（ON CONFLICT DO NOTHING），再执行并岗，否则
//! "把人并进不存在的角色"比留着更糟。正主不存在时 RAISE EXCEPTION 中止。
//!
//! ## role_conflicts 同步
//! 互斥对改码按 CONSOLIDATE_PAIRS **全量映射**（单条数据修改 CTE：DELETE 涉及任意别名码的
//! 行 RETURNING → LEAST/GREATEST 归一字典序并丢弃自对 → DISTINCT ON 去重 →
//! INSERT ... ON CONFLICT DO NOTHING）。会计/财务经理、采购员/采购经理并入后保留
//! (cashier,finance)、(cashier,purchase)、(cashier,sales_manager) 三对；生产/质量等域的
//! 旧码对同样改到正主码。字典序由 LEAST/GREATEST 保证满足 chk_role_order，
//! 改码途中不产生自对或重复对，不撞 uniq_role_pair。
//!
//! ## 不销毁人工配置
//! `data_permissions` / `field_permissions` 对 roles 是 NO ACTION 外键且存人工配置。别名岗若在
//! 这两张表有行，保留角色行并 RAISE WARNING 点名交人工处置；无行时才删角色行。
//!
//! ## 幂等
//! 别名岗不存在（新装库已不播种或本域已跑过）→ RAISE NOTICE 跳过。正主不存在 → RAISE EXCEPTION
//! 中止。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0009_consolidate_builtin_roles_15"
    }
}

/// (别名岗码, 正主岗码)
const CONSOLIDATE_PAIRS: &[(&str, &str)] = &[
    ("system_admin", "admin"),
    ("ops", "admin"),
    ("deputy_gm", "gm"),
    ("manager", "gm"),
    ("accountant", "finance"),
    ("finance_manager", "finance"),
    ("hr_specialist", "hr"),
    ("hr_manager", "hr"),
    ("purchase_clerk", "purchase"),
    ("purchase_manager", "purchase"),
    ("sales_director", "sales_manager"),
    ("crm_manager", "sales_manager"),
    ("crm_rep", "sales_rep"),
    ("production_manager", "production"),
    ("dyeing_master", "production"),
    ("admin_assistant", "operator"),
    ("inventory_manager", "warehouse"),
    ("warehouse_keeper", "warehouse"),
    ("logistics_coordinator", "logistics"),
    ("qc_manager", "quality_safety"),
    ("quality_inspector", "quality_safety"),
    ("safety_officer", "quality_safety"),
    ("data_analyst", "auditor"),
];

/// 7 枚新正主码的属性：(code, name, description, data_scope)。
const NEW_CANONICAL_ROLES: &[(&str, &str, &str, &str)] = &[
    ("finance", "财务", "财务管理与凭证处理", "dept"),
    ("hr", "人事", "员工管理与考勤工资", "dept"),
    ("purchase", "采购", "采购业务管理与执行", "dept"),
    ("production", "生产", "生产计划与染色执行", "dept"),
    ("warehouse", "仓储", "库存管理与仓库收发", "dept"),
    ("logistics", "物流", "运单管理与物流跟踪", "self"),
    (
        "quality_safety",
        "质量安全",
        "质量体系管理与安全环保合规",
        "dept",
    ),
];

/// role_conflicts 改码不再单列映射表：up 的数据修改 CTE 直接按 CONSOLIDATE_PAIRS
/// 全量映射（旧实现只覆盖四枚财务/采购旧码，漏 production_manager/qc_manager/
/// dyeing_master/quality_inspector 等在互斥对里出现的旧码）。

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1. 先建 7 枚新正主角色行（存量库可能不存在）。
        //    行间 join 补逗号：与 down 同修——逐行拼尾逗号会让末行紧跟 ON CONFLICT 成语法错。
        let rows: Vec<String> = NEW_CANONICAL_ROLES
            .iter()
            .map(|(code, name, desc, scope)| {
                format!(
                    "('{}', '{}', '{}', NULL, true, '{}', NOW(), NOW())",
                    name, code, desc, scope
                )
            })
            .collect();
        let insert_sql = format!(
            r#"INSERT INTO "roles" ("name", "code", "description", "permissions", "is_system", "data_scope", "created_at", "updated_at")
               VALUES {}
               ON CONFLICT ("code") DO NOTHING"#,
            rows.join(", ")
        );
        manager
            .get_connection()
            .execute_unprepared(&insert_sql)
            .await?;

        // 2. role_conflicts 互斥对改码 + 去重（单条数据修改 CTE，语句内原子完成）。
        //    旧写法逐码 UPDATE 会在改码途中撞 uniq_role_pair（accountant/finance_manager
        //    两枚旧码都指向 finance 时，原 (accountant, X)/(finance_manager, X) 两行 UPDATE
        //    后并成同一对），自对 (finance, finance) 又先撞 chk_role_order 字典序 CHECK，
        //    且 CONFLICT_CODE_REMAP 只覆盖四枚旧码、漏 production_manager/qc_manager/
        //    dyeing_master/quality_inspector。改为：先按 CONSOLIDATE_PAIRS 全量映射 DELETE
        //    旧行 RETURNING，LEAST/GREATEST 归一字典序并丢弃自对，DISTINCT ON 去重，
        //    INSERT ... SELECT ... ON CONFLICT DO NOTHING（幂等：与未改码行并存也不撞唯一键）。
        manager
            .get_connection()
            .execute_unprepared(&format!(
                r#"
WITH pairs(code, canon) AS (
    VALUES {pairs}
),
old_rows AS (
    DELETE FROM "role_conflicts" c
     WHERE c."role_a_code" IN (SELECT code FROM pairs)
        OR c."role_b_code" IN (SELECT code FROM pairs)
    RETURNING c."id" AS id, c."role_a_code" AS a, c."role_b_code" AS b,
              c."conflict_type" AS conflict_type, c."description" AS description
),
remapped AS (
    SELECT
        LEAST(
            COALESCE((SELECT canon FROM pairs WHERE code = o.a), o.a),
            COALESCE((SELECT canon FROM pairs WHERE code = o.b), o.b)
        ) AS a,
        GREATEST(
            COALESCE((SELECT canon FROM pairs WHERE code = o.a), o.a),
            COALESCE((SELECT canon FROM pairs WHERE code = o.b), o.b)
        ) AS b,
        o.id, o.conflict_type, o.description
    FROM old_rows o
),
normalized AS (
    SELECT a, b, conflict_type, description, id
    FROM remapped
    WHERE a <> b
),
dedup AS (
    SELECT DISTINCT ON (a, b) a, b, conflict_type, description
    FROM normalized
    ORDER BY a, b, id
)
INSERT INTO "role_conflicts" ("role_a_code", "role_b_code", "conflict_type", "description", "created_at", "updated_at")
SELECT a, b, conflict_type, description, NOW(), NOW()
FROM dedup
ON CONFLICT ("role_a_code", "role_b_code") DO NOTHING;
"#,
                pairs = CONSOLIDATE_PAIRS
                    .iter()
                    .map(|(alias, canon)| format!("('{}', '{}')", alias, canon))
                    .collect::<Vec<_>>()
                    .join(",\n    ")
            ))
            .await?;

        // 3. 逐对并岗：改 user_role / users / role_permissions，再删别名角色行。
        for (alias, canonical) in CONSOLIDATE_PAIRS {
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
        RAISE NOTICE '内置角色合并：别名岗 {alias} 当前库不存在，本次未处理（新装库已不播种或本域已执行过均属正常）';
        RETURN;
    END IF;

    SELECT id INTO v_canon FROM "roles" WHERE "code" = '{canonical}' LIMIT 1;
    IF v_canon IS NULL THEN
        RAISE EXCEPTION '内置角色合并：正主岗 {canonical} 不存在，中止迁移（不能把人并进不存在的角色）';
    END IF;

    DELETE FROM "user_role" ur
     WHERE ur."role_id" = v_alias
       AND EXISTS (SELECT 1 FROM "user_role" x WHERE x."user_id" = ur."user_id" AND x."role_id" = v_canon);
    GET DIAGNOSTICS v_dupe = ROW_COUNT;

    UPDATE "user_role" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_moved = ROW_COUNT;

    UPDATE "users" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_users = ROW_COUNT;

    DELETE FROM "role_permissions" a
     WHERE a."role_id" = v_alias
       AND EXISTS (
           SELECT 1 FROM "role_permissions" b
            WHERE b."role_id" = v_canon
              AND b."resource_type" = a."resource_type"
              AND COALESCE(b."resource_id", -1) = COALESCE(a."resource_id", -1)
              AND b."action" = a."action"
       );
    GET DIAGNOSTICS v_merged = ROW_COUNT;

    UPDATE "role_permissions" SET "role_id" = v_canon, "updated_at" = NOW() WHERE "role_id" = v_alias;
    GET DIAGNOSTICS v_dropped = ROW_COUNT;

    SELECT COUNT(*) INTO v_cfg FROM "data_permissions" WHERE "role_id" = v_alias;
    IF v_cfg > 0 THEN
        RAISE WARNING '内置角色合并：别名岗 {alias} 在 data_permissions 有人工配置，保留角色行交人工处置';
        RETURN;
    END IF;
    SELECT COUNT(*) INTO v_cfg FROM "field_permissions" WHERE "role_id" = v_alias;
    IF v_cfg > 0 THEN
        RAISE WARNING '内置角色合并：别名岗 {alias} 在 field_permissions 有人工配置，保留角色行交人工处置';
        RETURN;
    END IF;

    DELETE FROM "roles" WHERE "id" = v_alias;
    RAISE NOTICE '内置角色合并：% -> % 完成（关联改向 user_role=% users=% 授权并入=% 授权改指=% 重复关联清理=%）', '{alias}', '{canonical}', v_moved, v_users, v_merged, v_dropped, v_dupe;
END $$;
"#,
            );
            manager.get_connection().execute_unprepared(&sql).await?;
        }

        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 逆序重建被删的 23 枚别名角色行（按 role.rs 撤销前的种子属性），并恢复互斥对。
        // 用户/授权改指是一次性收敛，库内没有保留"谁原先挂哪一枚"的历史，故不回迁用户指向。
        let alias_attrs: &[(&str, &str, &str, &str)] = &[
            ("system_admin", "系统管理员", "系统管理与配置", "all"),
            ("ops", "运维", "系统运维", "all"),
            ("deputy_gm", "副总经理", "经营分析与协助总经理", "all"),
            ("manager", "部门经理", "部门业务管理与监督", "dept"),
            ("accountant", "会计", "凭证制单与记账", "dept"),
            ("finance_manager", "财务经理", "财务审核与复核", "dept"),
            ("hr_specialist", "人事专员", "员工与考勤执行", "self"),
            ("hr_manager", "人事经理", "人事审批与监督", "dept"),
            ("purchase_clerk", "采购员", "采购建单与执行", "self"),
            ("purchase_manager", "采购经理", "采购审批与监督", "dept"),
            ("sales_director", "销售总监", "销售策略与转移审批", "dept"),
            ("crm_manager", "CRM经理", "客户关系管理与授信", "dept"),
            ("crm_rep", "CRM专员", "线索商机与客户执行", "self"),
            ("production_manager", "生产经理", "生产计划与审批", "dept"),
            ("dyeing_master", "染色主管", "染色执行与配方", "self"),
            ("admin_assistant", "行政助理", "行政与人事辅助", "self"),
            ("inventory_manager", "库存经理", "库存审批与监督", "dept"),
            ("warehouse_keeper", "仓管", "仓库收发与执行", "self"),
            (
                "logistics_coordinator",
                "物流协调",
                "运单与报关协调",
                "self",
            ),
            ("qc_manager", "质检经理", "质量体系与审批", "dept"),
            ("quality_inspector", "检验员", "质量检验执行", "self"),
            ("safety_officer", "安全员", "安全与环保合规", "dept"),
            ("data_analyst", "数据分析", "数据分析与报表", "all"),
        ];
        // 逐行收集再 join：旧写法每行都拼尾逗号、末行也多一个，VALUES 后紧跟
        // ON CONFLICT 成 SQL 语法错；join 天然只在行间断逗号。
        let rows: Vec<String> = alias_attrs
            .iter()
            .map(|(code, name, desc, scope)| {
                format!(
                    "('{}', '{}', '{}', NULL, true, '{}', NOW(), NOW())",
                    name, code, desc, scope
                )
            })
            .collect();
        let insert_sql = format!(
            r#"INSERT INTO "roles" ("name", "code", "description", "permissions", "is_system", "data_scope", "created_at", "updated_at")
               VALUES {}
               ON CONFLICT ("code") DO NOTHING"#,
            rows.join(", ")
        );
        manager
            .get_connection()
            .execute_unprepared(&insert_sql)
            .await?;

        // 恢复互斥对：先删合并后的三对，再按旧码插回（ON CONFLICT DO NOTHING 防重复）。
        manager
            .get_connection()
            .execute_unprepared(
                r#"
DELETE FROM "role_conflicts" WHERE ("role_a_code", "role_b_code") IN
    (('cashier','finance'), ('cashier','purchase'), ('cashier','sales_manager'));
INSERT INTO "role_conflicts" ("role_a_code", "role_b_code", "conflict_type", "description", "created_at", "updated_at") VALUES
    ('accountant','cashier','sod','财务制单与出纳互斥'),
    ('accountant','finance_manager','sod','财务制单与审核互斥'),
    ('cashier','finance_manager','sod','财务审核与出纳互斥'),
    ('cashier','purchase_clerk','sod','采购执行与付款互斥'),
    ('cashier','purchase_manager','sod','采购审批与付款互斥'),
    ('cashier','sales_manager','sod','销售审批与收款互斥')
ON CONFLICT ("role_a_code", "role_b_code") DO NOTHING;
"#,
            )
            .await?;

        Ok(())
    }
}
