//! 产品 Service 色号管理子模块（product_ops/color）
//!
//! 批次 D10 拆分：从原 `product_service.rs` 迁移。
//! 包含 `ProductService` 的 4 个产品色号管理方法：
//! - `list_product_colors_with_filter`：获取产品的色号列表（关键词过滤 + 可选分页）
//! - `create_product_color`：创建产品色号
//! - `batch_create_product_colors`：批量创建（内部循环调用 create_product_color）
//! - `update_product_color`：更新（审计日志）
//! - `delete_product_color`：删除（审计日志）

use chrono::Utc;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, EntityTrait, Order, QueryFilter, QueryOrder,
    QuerySelect, Set, TransactionTrait,
};

use crate::models::product_color::{self, Entity as ProductColorEntity};
use crate::services::product_service::{
    CreateProductColorInput, ProductService, UpdateProductColorParams,
};
use crate::utils::error::AppError;
use crate::utils::sql_escape::safe_like_pattern;

impl ProductService {
    /// 获取产品色号列表（支持关键词 + 分页，用于高基数场景如前端 el-select-v2 远程搜索）
    pub async fn list_product_colors_with_filter(
        &self,
        product_id: i32,
        keyword: Option<String>,
        page: Option<u64>,
        page_size: Option<u64>,
    ) -> Result<Vec<product_color::Model>, AppError> {
        let mut query = ProductColorEntity::find()
            .filter(product_color::Column::ProductId.eq(product_id))
            .filter(product_color::Column::IsActive.eq(true));

        if let Some(kw) = &keyword {
            if !kw.is_empty() {
                let pattern = safe_like_pattern(kw);
                query = query.filter(
                    Condition::any()
                        .add(product_color::Column::ColorNo.like(&pattern))
                        .add(product_color::Column::ColorName.like(&pattern)),
                );
            }
        }

        query = query.order_by(product_color::Column::ColorNo, Order::Asc);

        // 分页：仅当传入 page 参数时生效
        let page = page.unwrap_or(0);
        let page_size = page_size.unwrap_or(0).clamp(1, 500);
        if page > 0 {
            let offset = (page - 1) * page_size;
            query = query.offset(offset).limit(page_size);
        }

        query.all(&*self.db).await.map_err(AppError::from)
    }

    /// 创建产品色号
    /// 批次 412 技术债务清理：签名从 7 参数改为 2 参数（product_id + CreateProductColorInput），；复用已有的 `CreateProductColorInput` 参数对象，消除 `clippy::too_many_arguments` 警告。
    pub async fn create_product_color(
        &self,
        product_id: i32,
        input: CreateProductColorInput,
    ) -> Result<product_color::Model, AppError> {
        // 色牢度等级出现时按 GB 18401 九档词表判据把关（与 DB CHECK 单源），缺席或未录入放行。
        crate::services::product_service::validate_product_color_fastness_grade(
            input.color_fastness_grade.as_deref(),
        )?;
        crate::services::product_service::validate_product_color_extra_cost(input.extra_cost)?;
        // 色号唯一性前置判据：product_colors 建表只有 product_id 索引，库级没有
        // (product_id, color_no) 唯一约束，服务层此前也不查重，同一产品下重复色号会静默落多行。
        // P3-4 修复：事务内先对父表 product 行加 lock_exclusive（串行化同一 product_id 下的
        // 并发创建），再在同一事务内复查 (product_id, color_no) 并 insert。并发请求 B 在 A
        // 提交前被行锁阻塞，A 提交后 B 复查命中即拒绝，杜绝双行。不改 DB 约束（存量重复
        // 行会挡建库期，见上方注释）。
        let color_no = input.color_no.clone();

        // 事务 + 对父表 product 行加 lock_exclusive（串行化同一 product_id 下的并发创建）
        let txn = (*self.db).begin().await?;
        let _product_exists = crate::models::product::Entity::find_by_id(product_id)
            .filter(crate::models::product::Column::IsDeleted.eq(false))
            .lock_exclusive()
            .one(&txn)
            .await?
            .ok_or_else(|| AppError::not_found(format!("产品 {} 不存在", product_id)))?;

        let existing = product_color::Entity::find()
            .filter(product_color::Column::ProductId.eq(product_id))
            .filter(product_color::Column::ColorNo.eq(&color_no))
            .one(&txn)
            .await?;
        if existing.is_some() {
            return Err(AppError::business_displayable(format!(
                "色号 {} 在该产品下已存在",
                color_no
            )));
        }
        let active_model = product_color::ActiveModel {
            id: Default::default(),
            product_id: Set(product_id),
            color_no: Set(input.color_no),
            color_name: Set(input.color_name),
            pantone_code: Set(input.pantone_code),
            color_type: Set(input.color_type),
            dye_formula: Set(input.dye_formula),
            extra_cost: Set(input.extra_cost),
            // 色牢度等级（GB 18401 九档，m0106 加列、m0108 收 CHECK），未录入落 NULL
            color_fastness_grade: Set(input.color_fastness_grade),
            is_active: Set(true),
            created_at: Set(Utc::now()),
            updated_at: Set(Utc::now()),
        };

        let result = active_model.insert(&txn).await?;
        txn.commit().await?;
        Ok(result)
    }

    /// 批量创建产品色号
    pub async fn batch_create_product_colors(
        &self,
        product_id: i32,
        colors: Vec<CreateProductColorInput>,
    ) -> Result<Vec<product_color::Model>, AppError> {
        let mut results = Vec::new();

        for input in colors {
            let result = self.create_product_color(product_id, input).await?;
            results.push(result);
        }

        Ok(results)
    }

    /// 更新产品色号（批次 330 v10 复审 P3 修复：使用 UpdateProductColorParams 参数对象替代 8 个独立参数）
    pub async fn update_product_color(
        &self,
        params: UpdateProductColorParams,
    ) -> Result<product_color::Model, AppError> {
        let id = params.id;
        let color_name = params.color_name;
        let pantone_code = params.pantone_code;
        let color_type = params.color_type;
        let dye_formula = params.dye_formula;
        let extra_cost = params.extra_cost;
        let is_active = params.is_active;
        let color_fastness_grade = params.color_fastness_grade;
        let user_id = params.user_id;

        // 色牢度等级出现时按词表判据把关（与创建侧共用同一函数），键缺席不判。
        crate::services::product_service::validate_product_color_fastness_grade(
            color_fastness_grade.as_deref(),
        )?;

        let mut color: product_color::ActiveModel = ProductColorEntity::find_by_id(id)
            .one(&*self.db)
            .await?
            .ok_or_else(|| AppError::not_found(format!("产品色号 ID {} 不存在", id)))?
            .into();

        if let Some(cn) = color_name {
            color.color_name = Set(cn);
        }
        if let Some(pc) = pantone_code {
            color.pantone_code = Set(Some(pc));
        }
        if let Some(ct) = color_type {
            color.color_type = Set(ct);
        }
        if let Some(df) = dye_formula {
            color.dye_formula = Set(Some(df));
        }
        if let Some(ec) = extra_cost {
            crate::services::product_service::validate_product_color_extra_cost(ec)?;
            color.extra_cost = Set(ec);
        }
        if let Some(active) = is_active {
            color.is_active = Set(active);
        }
        // 色牢度等级单层条件更新：键缺席即不改。出现值时去掉两端空白后为空视为清空该列（落 NULL），
        // 非空按去空白后的规范档落库，避免带空白的 " 3 " 撞 DB CHECK 的词表字面量。
        if let Some(grade) = color_fastness_grade {
            let trimmed = grade.trim().to_string();
            color.color_fastness_grade = Set(if trimmed.is_empty() {
                None
            } else {
                Some(trimmed)
            });
        }

        color.updated_at = Set(Utc::now());

        let result = crate::services::audit_log_service::AuditLogService::update_with_audit(
            &*self.db,
            "auto_audit",
            color,
            // 批次 94 P2-10：原 Some(0) 占位改为真实操作人 user_id，便于审计追踪
            Some(user_id),
        )
        .await?;
        Ok(result)
    }

    /// 删除产品色号
    pub async fn delete_product_color(&self, id: i32, user_id: i32) -> Result<(), AppError> {
        // P0 8-3 修复：delete 操作补审计日志
        // 批次 94 P2-10：原 Some(0) 占位改为真实操作人 user_id，便于审计追踪
        crate::services::audit_log_service::AuditLogService::delete_with_audit::<
            ProductColorEntity,
            _,
        >(&*self.db, "product_color", id, Some(user_id))
        .await
    }
}
