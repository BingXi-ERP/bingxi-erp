//! 角色编码 9 位格式校验的纯函数契约锁（不连库、不起服务）。
//!
//! 锁定口径：角色编码必须是「前 3 位字母 + 后 6 位数字」共 9 位；
//! 任何长度、字母位、数字位不符的编码都必须返回 ValidationErrorDisplayable（HTTP 400），
//! 且 create_role 写入口必须调用同一校验函数，避免只在界面提示、后端放过。

use bingxi_backend::services::role_permission_service::validate_role_code_format;
use bingxi_backend::utils::error::AppError;

const ROLE_PERMISSION_SERVICE_SRC: &str =
    include_str!("../src/services/role_permission_service.rs");

#[test]
fn accepts_three_letters_followed_by_six_digits() {
    for code in ["SAL000001", "abc123456", "AdM999000"] {
        assert!(
            validate_role_code_format(code).is_ok(),
            "合法 9 位编码被拒: {code}"
        );
    }
}

#[test]
fn rejects_any_code_not_matching_nine_char_shape() {
    let invalid = [
        "admin",          // 旧语义码，5 位
        "SAL00001",       // 8 位
        "SAL0000001",     // 10 位
        "SA1000001",      // 前 3 位含数字
        "SAL00000A",      // 后 6 位含字母
        "SAL_00001",      // 含下划线
        "SAL 00001",      // 含空格
        "123456789",      // 全数字
        "ABCDEFGHI",      // 全字母
        "角色编码123456", // 非 ASCII
        "",               // 空串
    ];
    for code in invalid {
        let err = validate_role_code_format(code).expect_err(&format!("非法编码被放过: {code}"));
        assert!(
            matches!(err, AppError::ValidationErrorDisplayable(_)),
            "非法编码必须返回可外显 400 校验错误: {code}"
        );
    }
}

#[test]
fn create_role_entry_calls_the_format_validator() {
    let create_role_start = ROLE_PERMISSION_SERVICE_SRC
        .find("pub async fn create_role")
        .expect("未找到 create_role 写入口，锁前提失效");
    let create_role_body = &ROLE_PERMISSION_SERVICE_SRC[create_role_start..];
    let update_role_start = create_role_body
        .find("pub async fn update_role")
        .expect("未找到 update_role 边界，锁前提失效");
    assert!(
        create_role_body[..update_role_start].contains("validate_role_code_format(&request.code)"),
        "create_role 必须在入库前调用 validate_role_code_format"
    );
}
