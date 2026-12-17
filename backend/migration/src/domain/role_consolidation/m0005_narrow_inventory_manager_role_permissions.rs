//! inventory_manager 库存经理收窄 + warehouse_keeper 仓管补执行权的存量库同步。
//!
//! 职责分离重排（库存域，与销售/采购同构）：库存经理只审批+只读监督，
//! 建/改/删执行权归仓管。init 对存量库只补不删，以下需显式同步：
//! - 回收 inventory_manager 的 inventory/stock/transfers/adjustments/reservations/
//!   counts/batches/piece-split/stock-alerts 九枚通配，改为 read（transfers/adjustments/
//!   counts 另保留 approve/reject 审批键，本迁移不动已存在的审批行）；
//! - 删除 stock-alerts:* 悬空键（/inventory/stock/alerts 派生 stock:read，无独立资源）；
//! - 给 warehouse_keeper 补 stock:delete、transfers/counts/adjustments/batches 的改删、
//!   reservations 的建删、piece-split:create、counts:submit 执行键（端点均在册）。
//!
//! 幂等：回收用精确通配删除，补插用 NOT EXISTS。down 恢复通配，不删补插的 read/执行行。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m0005_narrow_inventory_manager_role_permissions"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_im INTEGER;
    v_wk INTEGER;
    v_revoked INTEGER;
    v_stale INTEGER;
    v_greige INTEGER;
    v_reads INTEGER;
    v_wk_added INTEGER;
BEGIN
    SELECT id INTO v_im FROM "roles" WHERE "code" = 'inventory_manager' LIMIT 1;
    SELECT id INTO v_wk FROM "roles" WHERE "code" = 'warehouse_keeper' LIMIT 1;

    IF v_im IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         USING (VALUES ('inventory','*'),('stock','*'),('transfers','*'),('adjustments','*'),
                       ('reservations','*'),('counts','*'),('batches','*'),
                       ('stock-alerts','*'),('piece-split','*')) AS v(res, act)
         WHERE p."role_id" = v_im AND p."resource_type" = v.res AND p."action" = v.act;
        GET DIAGNOSTICS v_revoked = ROW_COUNT;

        -- 调拨只有 /approve 端点，存量库若存在 reject 行属悬空授权，显式回收。
        DELETE FROM "role_permissions" p
         WHERE p."role_id" = v_im AND p."resource_type" = 'transfers' AND p."action" = 'reject';
        GET DIAGNOSTICS v_stale = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_im, v.res, 'read', TRUE, NOW(), NOW()
          FROM (VALUES ('inventory'),('stock'),('transfers'),('adjustments'),
                       ('reservations'),('counts'),('batches'),('piece-split')) AS v(res)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_im AND q."resource_type" = v.res
                  AND q."action" = 'read' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_reads = ROW_COUNT;

        -- 仓库经理并入本岗带来的坯布建档建单权，补成与矩阵同口径。
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_im, 'greige-fabrics', 'create', TRUE, NOW(), NOW()
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_im AND q."resource_type" = 'greige-fabrics'
                  AND q."action" = 'create' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_greige = ROW_COUNT;
    END IF;

    IF v_wk IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_wk, v.res, v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('stock','delete'),('transfers','update'),('transfers','delete'),
                       ('counts','update'),('counts','delete'),('counts','submit'),
                       ('adjustments','read'),('adjustments','create'),('adjustments','update'),('adjustments','delete'),
                       ('batches','read'),('batches','create'),('batches','update'),('batches','delete'),
                       ('reservations','read'),('reservations','create'),('reservations','delete'),
                       ('piece-split','create')) AS v(res, act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_wk AND q."resource_type" = v.res
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_wk_added = ROW_COUNT;
    END IF;

    RAISE NOTICE '库存职责分离：IM 回收通配 % 行/悬空 reject % 行/补只读 % 行/补坯布建 % 行；WK 补执行 % 行',
        v_revoked, v_stale, v_reads, v_greige, v_wk_added;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 恢复 IM 通配（不含 stock-alerts 悬空键，down 也不恢复死键）；
        // 不删补插的 read/WK 执行行（冗余但无害）。
        let sql = r#"
DO $$
DECLARE
    v_im INTEGER;
    v_restored INTEGER;
BEGIN
    SELECT id INTO v_im FROM "roles" WHERE "code" = 'inventory_manager' LIMIT 1;
    IF v_im IS NULL THEN
        RAISE NOTICE 'inventory_manager 不存在，down 无动作';
        RETURN;
    END IF;

    INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
    SELECT v_im, v.res, '*', TRUE, NOW(), NOW()
      FROM (VALUES ('inventory'),('stock'),('transfers'),('adjustments'),
                   ('reservations'),('counts'),('batches'),('piece-split')) AS v(res)
     WHERE NOT EXISTS (
           SELECT 1 FROM "role_permissions" q
            WHERE q."role_id" = v_im AND q."resource_type" = v.res
              AND q."action" = '*' AND q."allowed" = TRUE
     );
    GET DIAGNOSTICS v_restored = ROW_COUNT;

    RAISE NOTICE 'inventory_manager down：恢复通配 % 行', v_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
