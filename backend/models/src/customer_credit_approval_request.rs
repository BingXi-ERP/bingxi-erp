use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use sea_orm::entity::prelude::*;
use serde::{Deserialize, Serialize};

/// 客户信用额度审批请求（pending/approved/rejected），生效时间仅在审批通过时落值。
#[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
#[sea_orm(table_name = "customer_credit_approval_requests")]
pub struct Model {
    #[sea_orm(primary_key)]
    pub id: i32,
    pub customer_id: i32,
    pub requested_limit: Decimal,
    pub previous_limit: Decimal,
    pub status: String,
    pub applicant_id: i32,
    pub approver_id: Option<i32>,
    pub approval_reason: Option<String>,
    pub reject_reason: Option<String>,
    pub effective_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
