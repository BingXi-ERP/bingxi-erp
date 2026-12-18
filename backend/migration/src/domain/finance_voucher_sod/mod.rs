//! 财务域凭证建审分离的存量库同步（会计制单岗 / 财务经理复核记账岗）。
//!
//! ## 为什么是独立顶层域
//! 角色收窄的存量迁移必须落在**链尾新顶层域**：并入已应用的 `role_consolidation` 域
//! 在复用库上会因台账已按域名记账被整体跳过，收窄动作永不执行。本域只做财务域一条，
//! 与人事域、质检域等各域迁移彼此独立、顺序无关。
//!
//! 职责分离重排：凭证建单/改单/删/提交归 accountant 会计，
//! finance_manager 财务经理只做复核(review)、记账(post)、反记账(unpost) + 只读监督。
//! init 对存量库只补不删，两角色的 `vouchers:*` 通配在存量库里仍吞掉全部动作，
//! 同岗自建自审违反建审分离，必须显式回收并换成显式键。
//!
//! 动作键来源：middleware/permission.rs 的 PATH_ACTION_KEYWORDS 已登记
//! review/post/unpost，使 POST /vouchers/{id}/review|post|unpost 不再塌缩成 create。
//!
//! 幂等：精确通配删除，补插用 NOT EXISTS。down 恢复通配，不删补插的显式键
//! （显式键是职责分离后的正式口径，down 只把通配补回去，多出的显式键不影响通配语义）。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_finance_voucher_sod"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let sql = r#"
DO $$
DECLARE
    v_fm INTEGER;
    v_ac INTEGER;
    v_fm_revoked INTEGER;
    v_ac_revoked INTEGER;
    v_fm_added INTEGER;
    v_ac_added INTEGER;
BEGIN
    SELECT id INTO v_fm FROM "roles" WHERE "code" = 'finance_manager' LIMIT 1;
    SELECT id INTO v_ac FROM "roles" WHERE "code" = 'accountant' LIMIT 1;

    IF v_fm IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         WHERE p."role_id" = v_fm AND p."resource_type" = 'vouchers' AND p."action" = '*';
        GET DIAGNOSTICS v_fm_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_fm, 'vouchers', v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('read'),('review'),('post'),('unpost'),('print'),('export')) AS v(act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_fm AND q."resource_type" = 'vouchers'
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_fm_added = ROW_COUNT;
    ELSE
        RAISE NOTICE 'finance_manager 不存在，本次未处理其凭证授权';
    END IF;

    IF v_ac IS NOT NULL THEN
        DELETE FROM "role_permissions" p
         WHERE p."role_id" = v_ac AND p."resource_type" = 'vouchers' AND p."action" = '*';
        GET DIAGNOSTICS v_ac_revoked = ROW_COUNT;

        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_ac, 'vouchers', v.act, TRUE, NOW(), NOW()
          FROM (VALUES ('read'),('create'),('update'),('delete'),('submit'),('print'),('export')) AS v(act)
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_ac AND q."resource_type" = 'vouchers'
                  AND q."action" = v.act AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_ac_added = ROW_COUNT;
    ELSE
        RAISE NOTICE 'accountant 不存在，本次未处理其凭证授权';
    END IF;

    RAISE NOTICE '财务凭证建审分离：finance_manager 回收 % 行/补 % 行；accountant 回收 % 行/补 % 行',
        v_fm_revoked, v_fm_added, v_ac_revoked, v_ac_added;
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
    v_fm INTEGER;
    v_ac INTEGER;
    v_fm_restored INTEGER;
    v_ac_restored INTEGER;
BEGIN
    SELECT id INTO v_fm FROM "roles" WHERE "code" = 'finance_manager' LIMIT 1;
    SELECT id INTO v_ac FROM "roles" WHERE "code" = 'accountant' LIMIT 1;

    IF v_fm IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_fm, 'vouchers', '*', TRUE, NOW(), NOW()
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_fm AND q."resource_type" = 'vouchers'
                  AND q."action" = '*' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_fm_restored = ROW_COUNT;
    END IF;

    IF v_ac IS NOT NULL THEN
        INSERT INTO "role_permissions" ("role_id", "resource_type", "action", "allowed", "created_at", "updated_at")
        SELECT v_ac, 'vouchers', '*', TRUE, NOW(), NOW()
         WHERE NOT EXISTS (
               SELECT 1 FROM "role_permissions" q
                WHERE q."role_id" = v_ac AND q."resource_type" = 'vouchers'
                  AND q."action" = '*' AND q."allowed" = TRUE
         );
        GET DIAGNOSTICS v_ac_restored = ROW_COUNT;
    END IF;

    RAISE NOTICE '财务凭证建审分离 down：finance_manager 恢复通配 % 行；accountant 恢复通配 % 行',
        v_fm_restored, v_ac_restored;
END
$$;
"#;
        manager.get_connection().execute_unprepared(sql).await?;
        Ok(())
    }
}
