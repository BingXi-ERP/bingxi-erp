//! 内置纺织常用质量标准种子：quality_standards 表默认无预置标准，质量标准页首屏为空。
//!
//! 按美标四分/十分制、针织外观与内在合格线、机织外观、染色色牢度预置可直接查看与
//! 复用的质量标准，按 standard_code 判重幂等插入，不覆盖用户已编辑内容。版本与
//! previous_version_id 字段支撑服务层发布时归档旧版本、固化标准快照。

use sea_orm_migration::prelude::*;

pub struct Migration;

impl MigrationName for Migration {
    fn name(&self) -> &'static str {
        "m_quality_standards_textile_seed"
    }
}

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        let conn = manager.get_connection();
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '美标四分制验布标准', 'US_4_POINT', 'product', '1.0',
                   '按每卷布逐码检验，单处疵点按宽度与长度计 1~4 分，超过 3 英寸或破洞直接计 4 分；每 100 平方码累计扣分不超过 20 分为一等品，超过 20 分降等。',
                   '单处疵点扣分：宽度≤1英寸按每码1分，1~2英寸2分，2~3英寸3分，>3英寸4分；破洞、明显油污、色档计4分；同一码累计不超过4分。',
                   'ASTM D5430 四分制外观检验，北光或等效 750~1000 lux 照明，检验速度按卷长均匀控制。',
                   '每 100 平方码扣分 ≤20 为一等品；21~40 为二等品；>40 为等外品；单匹破洞或整幅色差直接判等外品。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'US_4_POINT');"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '美标十分制验布标准', 'US_10_POINT', 'product', '1.0',
                   '按疵点长度与严重度计 1~10 分，每 100 平方码扣分上限按订单等级设定，适合针织与轻薄面料外观判定。',
                   '1~3英寸按1~3分，3~6英寸按4~6分，6~9英寸按7~9分，>9英寸或破洞计10分；严重污渍与破洞直接计10分。',
                   'ASTM D5430 十分制外观检验，验布机台面照度 750~1000 lux，逐匹记录疵点位置与扣分。',
                   '每 100 平方码扣分 ≤20 为一等品；21~40 为二等品；>40 为等外品；单处 10 分项须开剪降等。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'US_10_POINT');"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '针织面料外观质量标准', 'KNITTED_APPEARANCE', 'product', '1.0',
                   '针对纬编与经编针织物的外观合格线，覆盖断纱、跳花、油污、横档、折痕与边撑疵，按四分制扣分并留痕。',
                   '断经/断纬>1英寸计2分，跳花与稀密档按长度计1~4分，油污与色档按面积计3~4分，破洞计4分且开剪降等。',
                   '四分制外观检验，平铺放松 4 小时后验布，避免张力导致横档误判。',
                   '每 100 平方码扣分 ≤20 为一等品；同一匹连续 3 码以上横档或破洞降等；边撑疵宽度不得超过 1 cm。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'KNITTED_APPEARANCE');"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '针织面料内在质量标准', 'KNITTED_INTRINSIC', 'product', '1.0',
                   '针织面料克重、幅宽、缩水率、色牢度与顶破强力的内在合格线，按批抽检固化检验结果。',
                   '克重偏差 ±5%，幅宽偏差 ±2 cm，水洗尺寸变化率直向 ±5%/横向 ±5%，耐摩擦干摩擦 ≥3 级、湿摩擦 ≥2~3 级，耐汗渍 ≥3 级。',
                   '克重按 GB/T 4669 圆刀取样，幅宽按 GB/T 4666，缩水率按 GB/T 8629，色牢度按 GB/T 3920 与 GB/T 3922。',
                   '克重与幅宽抽检验收合格率 100%，任一关键内在指标越线即整批不合格并复检确认；检验快照随批次留存。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'KNITTED_INTRINSIC');"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '机织面料外观质量标准', 'WOVEN_APPEARANCE', 'product', '1.0',
                   '机织坯布与成品布外观合格线，覆盖断经、断纬、筘痕、停车档、纬斜与色档，按四分制判定。',
                   '断经/断纬每处计 1~4 分，筘痕与停车档按长度计 2~4 分，纬斜超过 3% 判降等，色档按灰卡 4 级为界。',
                   'ASTM D5430 四分制外观检验，按匹号逐卷记录疵点位置、长度与扣分。',
                   '每 100 平方码扣分 ≤20 为一等品；纬斜 ≤3%；色差灰卡 ≥4 级；整幅色档或破洞直接降等。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'WOVEN_APPEARANCE');"#,
        )
        .await?;
        conn.execute_unprepared(
            r#"INSERT INTO "quality_standards"
                ("standard_name", "standard_code", "standard_type", "version", "content",
                 "technical_requirements", "testing_methods", "acceptance_criteria",
                 "effective_date", "status")
            SELECT '染色色差与色牢度标准', 'DYE_COLOR_FASTNESS', 'process', '1.0',
                   '染色缸批色差（ΔE）、缸差、色牢度与对色光源的统一判定口径，作为验布与成品入库的颜色合格线。',
                   '同缸色差 ΔE ≤1.0，缸间色差 ΔE ≤1.5，对色灰卡 ≥4 级，耐水洗色牢度 ≥3~4 级，耐摩擦干 ≥3 级、湿 ≥2~3 级。',
                   'D65 标准光源箱对色，ΔE 按 CIELAB 色差公式测定，色牢度按 GB/T 3920 与 GB/T 3921 执行。',
                   'ΔE 或灰卡任一越线判不合格，须返修回染并重新对色留档；色牢度不合格不得放行入库。',
                   '2026-01-01'::date, 'active'
            WHERE NOT EXISTS (SELECT 1 FROM "quality_standards" WHERE "standard_code" = 'DYE_COLOR_FASTNESS');"#,
        )
        .await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared(
                r#"DELETE FROM "quality_standards" WHERE "standard_code" IN (
                    'US_4_POINT', 'US_10_POINT', 'KNITTED_APPEARANCE',
                    'KNITTED_INTRINSIC', 'WOVEN_APPEARANCE', 'DYE_COLOR_FASTNESS'
                );"#,
            )
            .await?;
        Ok(())
    }
}
