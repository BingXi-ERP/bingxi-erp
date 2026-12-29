//! 客户类型词表替换为纺织行业八类 + 客户编码 9 位化（测试方 2026-12-28 拍板，旧五类作废）。
//!
//! 三件事（顺序契约：先放宽约束、再改数据、最后加新约束）：
//! 1) 备份表 + 先 DROP 旧五值 CHECK + 存量类型重写：retail→ret、wholesale→mid、
//!    distributor→mid、manufacturer→gar、other→oth（旧值备份到 customer_code_nine_digit
//!    同风格的备份表，down 可还原）。旧约束不先 DROP，UPDATE 写入 ret/mid/gar/oth 等新值
//!    会立即违约（带存量数据的库必违约；空库 UPDATE 0 行不触发）。
//! 2) CHECK 替换：DROP 旧 `chk_customers_customer_type`（m0078 引入的五值）已上移到
//!    「1)」段数据重写之前（先放宽后改数据）；ADD 八值同名约束放在改数之后
//!    （禁止 NOT VALID，收尾自证约束存在且 convalidated，参照 m0078）；
//!    列缺省改 `SET DEFAULT 'oth'`，COMMENT 同步新词表。
//! 3) 编码重写 + 规则注册：存量客户编码按新类型前缀重写为「前缀+6位流水」9 位
//!    （每前缀独立流水，基数取该前缀既有 6 位号最大值，避免撞号；旧码同表备份）；
//!    system_number_rules 登记八行（GAR/TRD/MID/BRD/HOM/DES/RET/OTH，seq_width=6、
//!    reset_mode=never）并补 version 1 修订快照，此后服务端按类型前缀取 9 位码。
//!
//! 链尾独立域：customers 所在 business 域在复用库上已记账，并入会被整体跳过。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_customer_type_eight_class"
    }
}

/// 旧五类 → 新八类映射（测试方 2026-12-28 口径；manufacturer 归服装厂为最大类推断，
/// 映射口径已与测试方确认，如需调整可改本映射后重跑迁移）
const TYPE_MAP: &[(&str, &str)] = &[
    ("retail", "ret"),
    ("wholesale", "mid"),
    ("distributor", "mid"),
    ("manufacturer", "gar"),
    ("other", "oth"),
];

/// CHECK 取值唯一种子（与 `constants/customer_type.rs` 的 ALLOWED 逐值同源）；
/// 词表契约锁测试（contract_wave11_customer_type_check_test.rs）按本字面量解析迁移原文
/// 期望值，改词表必须两侧同步。
pub const ALLOWED_SQL: &str = "'gar','trd','mid','brd','hom','des','ret','oth'";

/// 新八类 token → 编码 3 位大写前缀（与 constants/customer_type.rs code_prefix 逐值同源）
const PREFIX_MAP: &[(&str, &str)] = &[
    ("gar", "GAR"),
    ("trd", "TRD"),
    ("mid", "MID"),
    ("brd", "BRD"),
    ("hom", "HOM"),
    ("des", "DES"),
    ("ret", "RET"),
    ("oth", "OTH"),
];

fn type_map_rows() -> String {
    TYPE_MAP
        .iter()
        .map(|(old, new)| format!("('{}', '{}')", old, new))
        .collect::<Vec<String>>()
        .join(",\n                ")
}

fn prefix_map_rows() -> String {
    PREFIX_MAP
        .iter()
        .map(|(token, prefix)| format!("('{}', '{}')", token, prefix))
        .collect::<Vec<String>>()
        .join(",\n                ")
}

fn rule_values_rows() -> String {
    PREFIX_MAP
        .iter()
        .map(|(_, prefix)| {
            format!(
                "('{}', '客户编码-{}', '{}', 6, 'never', 1)",
                prefix, prefix, prefix
            )
        })
        .collect::<Vec<String>>()
        .join(",\n            ")
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let type_rows = type_map_rows();
        let prefix_rows = prefix_map_rows();
        let rules_rows = rule_values_rows();
        let eight_list = PREFIX_MAP
            .iter()
            .map(|(token, _)| format!("'{token}'"))
            .collect::<Vec<String>>()
            .join(", ");
        let sql = format!(
            r#"
-- 1) 备份表 + 先放宽旧五值 CHECK + 存量类型重写（旧值备份，down 可还原）
CREATE TABLE IF NOT EXISTS "customer_type_eight_class_backup" (
    "customer_id" INTEGER PRIMARY KEY,
    "old_type" VARCHAR(50),
    "old_code" VARCHAR(255) NOT NULL,
    "new_type" VARCHAR(50) NOT NULL,
    "new_code" VARCHAR(50) NOT NULL
);

-- 顺序契约：旧 CHECK（m0078 五值）仍在位时，下方的类型重写会写入 ret/mid/gar/oth
-- 等词表外新值并立即违约。必须先 DROP 放宽约束，再改数据，最后在「-- 3)」加八值约束。
ALTER TABLE "customers" DROP CONSTRAINT IF EXISTS "chk_customers_customer_type";

DO $$
DECLARE
    v_rows INTEGER;
BEGIN
    UPDATE "customers" c
       SET "customer_type" = m.new_type
      FROM (VALUES
                {type_rows}
      ) AS m(old_type, new_type)
     WHERE c."customer_type" = m.old_type;
    GET DIAGNOSTICS v_rows = ROW_COUNT;
    RAISE NOTICE '客户类型八类化：存量类型按映射重写 % 行（retail→ret、wholesale/distributor→mid、manufacturer→gar、other→oth）', v_rows;

    -- 词表外脏值（历史旁路写入）显式暴露并归入 oth，不静默丢弃
    UPDATE "customers"
       SET "customer_type" = 'oth'
     WHERE "customer_type" NOT IN ({eight_list});
    GET DIAGNOSTICS v_rows = ROW_COUNT;
    IF v_rows > 0 THEN
        RAISE WARNING '客户类型八类化：发现词表外脏值 % 行，已归入 oth（类型未知）', v_rows;
    END IF;
END
$$;

-- 2) 存量编码重写为「类型前缀+6位流水」9 位（旧码备份；已是 9 位且前缀匹配的行不动）
DO $$
DECLARE
    v_prefix TEXT;
    v_token TEXT;
    v_base INTEGER;
    v_target INTEGER;
    v_rows INTEGER;
BEGIN
    FOR v_token, v_prefix IN SELECT * FROM (VALUES
                {prefix_rows}
    ) AS p(type_token, code_prefix) LOOP
        SELECT COUNT(*) INTO v_target
          FROM "customers"
         WHERE "customer_type" = v_token
           AND "customer_code" !~ ('^' || v_prefix || '[0-9]{{6}}$');
        IF v_target = 0 THEN
            CONTINUE;
        END IF;

        SELECT COALESCE(MAX(substring("customer_code" FROM 4)::INTEGER), 0)
          INTO v_base
          FROM "customers"
         WHERE "customer_code" ~ ('^' || v_prefix || '[0-9]{{6}}$');

        IF v_base + v_target > 999999 THEN
            RAISE EXCEPTION '客户编码 9 位化：前缀 % 基数 % 加待重写 % 行超出 6 位流水上限，拒绝执行',
                v_prefix, v_base, v_target;
        END IF;

        WITH ranked AS (
            SELECT "id", "customer_code", "customer_type",
                   v_base + ROW_NUMBER() OVER (ORDER BY "id") AS new_seq
              FROM "customers"
             WHERE "customer_type" = v_token
               AND "customer_code" !~ ('^' || v_prefix || '[0-9]{{6}}$')
        ), rewritten AS (
            UPDATE "customers" c
               SET "customer_code" = v_prefix || lpad(r.new_seq::text, 6, '0')
              FROM ranked r
             WHERE c."id" = r."id"
             RETURNING c."id" AS customer_id, r."customer_code" AS old_code,
                       r."customer_type" AS old_type, c."customer_code" AS new_code,
                       r."customer_type" AS new_type
        )
        INSERT INTO "customer_type_eight_class_backup"
            ("customer_id", "old_type", "old_code", "new_type", "new_code")
        SELECT customer_id, old_type, old_code, new_type, new_code FROM rewritten
        ON CONFLICT ("customer_id") DO NOTHING;
        GET DIAGNOSTICS v_rows = ROW_COUNT;
        RAISE NOTICE '客户编码 9 位化：前缀 % 重写 % 行为 前缀+6位流水，旧码已备份', v_prefix, v_rows;
    END LOOP;
END
$$;

-- 3) CHECK 替换为八值 + 缺省改 oth + COMMENT 同步
-- （旧约束已在「-- 1)」段先 DROP：先放宽后改数据，避免存量重写新值违约旧五值 CHECK）
ALTER TABLE "customers"
    ADD CONSTRAINT "chk_customers_customer_type"
    CHECK ("customer_type" IN ({allowed}));
ALTER TABLE "customers" ALTER COLUMN "customer_type" SET DEFAULT 'oth';
ALTER TABLE "customers" ALTER COLUMN "customer_type" SET NOT NULL;
COMMENT ON COLUMN "customers"."customer_type" IS
    '客户类型（纺织行业八类）- gar/trd/mid/brd/hom/des/ret/oth；权威词表 backend/src/constants/customer_type.rs，DB 侧约束 chk_customers_customer_type';

-- 4) 收尾自证：约束必须存在、为 CHECK、且 convalidated（NOT VALID 会放行脏行，不算收口）
DO $$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conrelid = 'customers'::regclass
          AND conname = 'chk_customers_customer_type'
          AND contype = 'c'
          AND convalidated
    ) THEN
        RAISE EXCEPTION '客户类型八类化收尾自证失败：chk_customers_customer_type 不存在、非 CHECK 或 convalidated=false';
    END IF;
    RAISE NOTICE '客户类型八类化：chk_customers_customer_type 八值约束已生效（convalidated=true）';
END
$$;

-- 5) 注册取号规则：八前缀 × seq_width=6 × never（输出 9 位码）
INSERT INTO "system_number_rules"
    ("rule_key", "name", "prefix", "seq_width", "reset_mode", "version")
VALUES
            {rules_rows}
ON CONFLICT ("rule_key") DO NOTHING;
INSERT INTO "system_number_rule_revisions"
    ("rule_id", "version", "config", "change_reason", "changed_by")
SELECT
    r."id",
    1,
    jsonb_build_object(
        'prefix', r."prefix",
        'seq_width', r."seq_width",
        'reset_mode', r."reset_mode"
    ),
    '客户编码收敛为 9 位（类型前缀+6位流水，纺织行业八类）',
    0
FROM "system_number_rules" AS r
WHERE r."rule_key" IN ('GAR', 'TRD', 'MID', 'BRD', 'HOM', 'DES', 'RET', 'OTH')
AND NOT EXISTS (
    SELECT 1
    FROM "system_number_rule_revisions" AS rev
    WHERE rev."rule_id" = r."id" AND rev."version" = 1
)
ON CONFLICT ("rule_id", "version") DO NOTHING;
"#,
            type_rows = type_rows,
            prefix_rows = prefix_rows,
            eight_list = eight_list,
            allowed = ALLOWED_SQL,
            rules_rows = rules_rows,
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let eight_list_old = "'retail', 'wholesale', 'distributor', 'manufacturer', 'other'";
        let sql = format!(
            r#"
-- 还原类型与编码（按备份），再恢复旧五值 CHECK 与缺省，最后删八前缀规则
-- （revisions/sequences 外键级联；级联删除在触发器深度>1 时放行）
DO $$
DECLARE
    v_rows INTEGER;
BEGIN
    -- 顺序契约：八值 CHECK 仍在位时，下方还原会写入 retail/other 等旧值并立即
    -- 违约。必须先 DROP 放宽约束，再还原数据，最后在本块尾恢复五值 CHECK。
    ALTER TABLE "customers" DROP CONSTRAINT IF EXISTS "chk_customers_customer_type";

    IF EXISTS (
        SELECT 1 FROM information_schema.tables
        WHERE table_name = 'customer_type_eight_class_backup'
    ) THEN
        UPDATE "customers" c
           SET "customer_type" = COALESCE(b."old_type", c."customer_type"),
               "customer_code" = b."old_code"
          FROM "customer_type_eight_class_backup" b
         WHERE c."id" = b."customer_id";
        GET DIAGNOSTICS v_rows = ROW_COUNT;
        RAISE NOTICE '客户类型八类化回退：按备份还原类型与编码 % 行', v_rows;
        DROP TABLE "customer_type_eight_class_backup";
    ELSE
        RAISE WARNING '客户类型八类化回退：无备份表，跳过数据还原';
    END IF;

    -- 未被备份覆盖的 oth 行（原 other 之外新增者）还原为 other，保证旧 CHECK 可加
    UPDATE "customers" SET "customer_type" = 'other'
     WHERE "customer_type" NOT IN ({eight_list_old});

    -- （八值约束已在块首 DROP 放宽，此处只需恢复五值约束）
    ALTER TABLE "customers"
        ADD CONSTRAINT "chk_customers_customer_type"
        CHECK ("customer_type" IN ({eight_list_old}));
    ALTER TABLE "customers" ALTER COLUMN "customer_type" SET DEFAULT 'other';

    DELETE FROM "system_number_rules"
     WHERE "rule_key" IN ('GAR', 'TRD', 'MID', 'BRD', 'HOM', 'DES', 'RET', 'OTH');
END
$$;
"#,
            eight_list_old = eight_list_old,
        );
        manager.get_connection().execute_unprepared(&sql).await?;
        Ok(())
    }
}
