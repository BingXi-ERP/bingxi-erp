//! 合同模板体系种子：19 枚条款库正文 + 十类合同模板骨架。
//!
//! 功能：为 clause_library 播种 16 枚必备条款 + 3 枚专章条款的中文正文骨架，
//!   并为 contract_type 词表十类各建一份 draft 模板，每份引用 16 枚必备条款项。
//! 为什么是骨架：条款正文属法律文本，本迁移只落「要素齐全、措辞中性」的待复核文本，
//!   全部以 draft/pending 落库，启用与逐条复核必须经法务在管理面留痕，迁移不伪造审核人。
//! 调用方：contract_template_schema 域 migrations() 链尾（四表与补列之后）。
//! 入参：无。传给谁：无下游，仅种子行。存哪里：clause_library / contract_templates /
//!   contract_template_clauses 三表。
//! 幂等：三条 INSERT 均带 ON CONFLICT DO NOTHING（code 全表唯一 / 模板 code+version 唯一），
//!   重跑不覆盖人工改过的正文。

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

/// (条款码, 标题, 正文骨架)。数量溢短装按用户裁定取 ±5%。
const CLAUSES: &[(&str, &str, &str)] = &[
    (
        "subject_and_spec",
        "标的与规格",
        "标的物名称、货号、品种、规格型号、成分含量、纱支、克重（g/m²）、门幅、组织、颜色及色号以本合同附件（封样/技术协议/色卡）为准。双方确认封样为验收依据，封样与正文不一致时以附件约定为准。",
    ),
    (
        "quantity_and_tolerance",
        "数量与溢短装",
        "订购数量及计量单位按合同载明执行；允许溢短装比例为 ±5%，溢短装部分按合同单价结算。整匹交货与零布拼匹的约定以附件为准。",
    ),
    (
        "price_and_adjustment",
        "价格与调价",
        "单价是否含税、币种及报价有效期按合同载明。主要原料市场价格波动超过约定幅度时，任何一方均可书面提出调价，经双方书面确认后生效；未确认前仍按原单价履行。",
    ),
    (
        "payment_and_invoice",
        "付款与发票",
        "付款节点（预付款/发货款/验收款）、账期及发票类型按合同载明。卖方按约定开具合法有效的增值税发票，买方按约定节点付款；发票与付款不一致时以双方书面对账为准。",
    ),
    (
        "delivery_and_risk",
        "交货与风险",
        "交货期限、地点、运输方式及包装要求按合同载明。货物风险自交付至约定地点并经签收后转移至买方；运输途中的毁损灭失由承担运输的一方按约定负责。",
    ),
    (
        "acceptance_and_objection",
        "验收与异议",
        "买方应于收货后约定期限内按封样及约定标准验收，色差、缩水率、克重等品质公差以附件约定为准。逾期未提出书面异议视为验收合格；发现不符的，买方应在异议期内书面通知并保留实物与照片证据。",
    ),
    (
        "ip_and_sample_confidentiality",
        "知识产权与样品保密",
        "一方提供的花型、版型、技术资料、样衣样布及客户信息归提供方所有，接收方仅限于履行本合同使用，不得复制、仿制、转售或向第三方披露。合同终止后仍应继续保密。",
    ),
    (
        "breach_liability_and_loss",
        "违约责任与损失",
        "任何一方未按约履行，应向守约方支付违约金并赔偿实际损失；逾期交货或逾期付款的违约金按合同载明标准计算。质量不合格的，违约方负责退换或折价赔偿。",
    ),
    (
        "force_majeure_and_change_of_circumstance",
        "不可抗力与情势变更",
        "因不可抗力不能履行合同的，受影响方应及时通知对方并在合理期限内提供证明，可部分或全部免除责任。因情势变更继续履行显失公平的，双方应协商变更或解除。",
    ),
    (
        "termination_and_continued_performance",
        "解除与继续履行",
        "一方严重违约经书面催告后仍未改正的，守约方有权解除合同。合同解除不影响违约方承担违约责任，亦不免除双方在解除前已发生的履行义务。",
    ),
    (
        "dispute_resolution_and_governing_law",
        "争议解决与准据法",
        "因本合同发生的争议，双方应先友好协商；协商不成的，按合同载明的管辖法院或仲裁机构解决，适用中华人民共和国法律（出口合同另有约定的从其约定）。",
    ),
    (
        "notice_and_service",
        "通知与送达",
        "双方的通知以合同载明的地址、邮箱或约定方式送达，自送达之日起生效。地址变更应提前书面通知对方，未通知的按原地址送达即视为有效。",
    ),
    (
        "taxes_and_documents",
        "税费与单证",
        "本合同项下各项税费按法律规定及合同约定由各方分别承担。卖方应按约定提供质检证明、装箱单、原产地证明等单证；单证缺失或不实造成的责任由提供方承担。",
    ),
    (
        "integrity_and_personal_info",
        "廉洁与个人信息",
        "双方不得向对方人员提供回扣、贿赂或其他不正当利益。处理对方员工及客户个人信息时，应遵守适用的个人信息保护法规，仅为履行本合同目的使用。",
    ),
    (
        "effectiveness_and_signature",
        "生效与签署",
        "本合同经双方授权代表签字并加盖公章后生效，合同载明生效日另有约定的从其约定。合同一式若干份，双方各执若干份，具有同等法律效力。",
    ),
    (
        "annex_and_priority",
        "附件与效力顺位",
        "合同附件（技术协议、色卡、封样确认单、订单等）为本合同不可分割的组成部分。附件与正文约定不一致时，以签署时间在后的文件或双方书面确认为准。",
    ),
    (
        "export_special_terms",
        "出口专章",
        "出口业务采用合同载明的贸易术语（Incoterms），结汇币种及汇率基准日、报关主体与单证责任、出口退税收益归属按合同约定执行。",
    ),
    (
        "mandatory_safety_standard",
        "强制安全标准",
        "产品应符合国家强制性标准（如 GB 18401 纺织产品基本安全技术规范）及合同约定的环保、禁用染料要求；婴幼儿及儿童纺织品的特殊要求按适用标准执行。",
    ),
    (
        "export_control_screening",
        "出口管制筛查",
        "出口前应按适用法规对目的地、最终用户及实体清单进行筛查，不得向受限制的对象出口或转移受控物项；筛查结果由出口方留存备查。",
    ),
];

/// (模板编码, 合同类别, 我方立场, 标题, 专章条款码列表)
const TEMPLATES: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "TPL-DOMESTIC-SALES",
        "domestic_sales",
        "seller",
        "内销销售合同",
        &[],
    ),
    (
        "TPL-EXPORT-SALES",
        "export_sales",
        "seller",
        "出口销售合同",
        &["export_special_terms", "export_control_screening"],
    ),
    (
        "TPL-FABRIC-YARN-PURCHASE",
        "fabric_yarn_purchase",
        "buyer",
        "面料与纱线采购合同",
        &["mandatory_safety_standard"],
    ),
    (
        "TPL-ACCESSORY-PACKAGING",
        "accessory_packaging_purchase",
        "buyer",
        "辅料与包装物采购合同",
        &[],
    ),
    (
        "TPL-OUTSOURCING",
        "outsourcing_processing",
        "both",
        "外协加工合同",
        &[],
    ),
    (
        "TPL-DYEING-FINISHING",
        "dyeing_finishing",
        "both",
        "染整加工合同",
        &["mandatory_safety_standard"],
    ),
    (
        "TPL-LABOR",
        "labor_employment",
        "both",
        "劳务与用工合同",
        &[],
    ),
    (
        "TPL-FREIGHT",
        "freight_transport",
        "both",
        "货物运输合同",
        &[],
    ),
    (
        "TPL-WAREHOUSING",
        "warehousing_storage",
        "both",
        "仓储与堆存合同",
        &[],
    ),
    (
        "TPL-CONFIDENTIALITY",
        "confidentiality_framework",
        "both",
        "保密与年度框架协议",
        &[],
    ),
];

/// 必备条款码（顺序即 sort 1..16），与词表 MANDATORY 逐项同源。
const MANDATORY_CODES: &[&str] = &[
    "subject_and_spec",
    "quantity_and_tolerance",
    "price_and_adjustment",
    "payment_and_invoice",
    "delivery_and_risk",
    "acceptance_and_objection",
    "ip_and_sample_confidentiality",
    "breach_liability_and_loss",
    "force_majeure_and_change_of_circumstance",
    "termination_and_continued_performance",
    "dispute_resolution_and_governing_law",
    "notice_and_service",
    "taxes_and_documents",
    "integrity_and_personal_info",
    "effectiveness_and_signature",
    "annex_and_priority",
];

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 1) 条款库正文骨架
        for (code, title, body) in CLAUSES {
            let sql = format!(
                "INSERT INTO clause_library (clause_code, title, body, status, created_by) \
                 VALUES ('{}', '{}', '{}', 'draft', 0) \
                 ON CONFLICT (clause_code) DO NOTHING",
                code.replace('\'', "''"),
                title.replace('\'', "''"),
                body.replace('\'', "''")
            );
            manager.get_connection().execute_unprepared(&sql).await?;
        }

        // 2) 十类模板（draft，approved_by 留空，符合 active 需审核人的 CHECK）
        for (code, contract_type, party_side, title, _special) in TEMPLATES {
            let sql = format!(
                "INSERT INTO contract_templates \
                 (template_code, contract_type, party_side, version, title, status, created_by) \
                 VALUES ('{}', '{}', '{}', 1, '{}', 'draft', 0) \
                 ON CONFLICT (template_code, version) DO NOTHING",
                code.replace('\'', "''"),
                contract_type.replace('\'', "''"),
                party_side.replace('\'', "''"),
                title.replace('\'', "''")
            );
            manager.get_connection().execute_unprepared(&sql).await?;
        }

        // 3) 每模板的 16 枚必备条款项 + 该类专章条款（引用条款库，sort 续后）
        for (code, _type, _side, _title, special) in TEMPLATES {
            let mut sort = 1i16;
            for clause_code in MANDATORY_CODES.iter().chain(special.iter()) {
                let sql = format!(
                    "INSERT INTO contract_template_clauses \
                     (template_id, clause_code, title, library_clause_id, required, sort) \
                     SELECT t.id, '{}', l.title, l.id, {}, {} \
                     FROM contract_templates t JOIN clause_library l ON l.clause_code = '{}' \
                     WHERE t.template_code = '{}' AND t.version = 1 \
                     AND NOT EXISTS (SELECT 1 FROM contract_template_clauses c \
                       WHERE c.template_id = t.id AND c.clause_code = '{}')",
                    clause_code.replace('\'', "''"),
                    if MANDATORY_CODES.contains(clause_code) {
                        "true"
                    } else {
                        "false"
                    },
                    sort,
                    clause_code.replace('\'', "''"),
                    code.replace('\'', "''"),
                    clause_code.replace('\'', "''")
                );
                manager.get_connection().execute_unprepared(&sql).await?;
                sort += 1;
            }
        }
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        // 只撤本种子写入的骨架行，不碰人工后续新增的模板/条款。
        manager
            .get_connection()
            .execute_unprepared(
                "DELETE FROM contract_template_clauses WHERE legal_review_status = 'pending' \
                 AND legal_reviewed_by IS NULL AND template_id IN \
                 (SELECT id FROM contract_templates WHERE template_code LIKE 'TPL-%' AND created_by = 0)",
            )
            .await?;
        manager
            .get_connection()
            .execute_unprepared(
                "DELETE FROM contract_templates WHERE template_code LIKE 'TPL-%' \
                 AND created_by = 0 AND status = 'draft'",
            )
            .await?;
        manager
            .get_connection()
            .execute_unprepared(
                "DELETE FROM clause_library WHERE created_by = 0 AND status = 'draft'",
            )
            .await?;
        Ok(())
    }
}
