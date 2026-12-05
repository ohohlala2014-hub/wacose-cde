use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use cde_db::DbError;
use cde_domain::DomainError;
use cde_storage::StorageError;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct ApiError {
    #[serde(skip)]
    pub status: StatusCode,
    pub code: &'static str,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

pub type ApiResult<T> = Result<T, ApiError>;

impl ApiError {
    pub fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self {
            status,
            code,
            message: message.into(),
            field: None,
        }
    }
    pub fn unauthorized() -> Self {
        Self::new(
            StatusCode::UNAUTHORIZED,
            "unauthorized",
            "Vui lòng đăng nhập",
        )
    }
    pub fn forbidden() -> Self {
        Self::new(
            StatusCode::FORBIDDEN,
            "forbidden",
            "Bạn không có quyền thực hiện thao tác này",
        )
    }
    pub fn not_found() -> Self {
        Self::new(StatusCode::NOT_FOUND, "not_found", "Không tìm thấy")
    }
    pub fn conflict(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, code, message)
    }
    pub fn invalid(code: &'static str, message: impl Into<String>) -> Self {
        Self::new(StatusCode::UNPROCESSABLE_ENTITY, code, message)
    }
    fn internal(e: impl std::fmt::Display) -> Self {
        tracing::error!("lỗi nội bộ: {e}");
        Self::new(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal",
            "Lỗi máy chủ, vui lòng thử lại",
        )
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.status, Json(&self)).into_response()
    }
}

impl From<DomainError> for ApiError {
    fn from(e: DomainError) -> Self {
        let msg = e.to_string();
        match e {
            DomainError::InvalidName { field, .. } => {
                let mut err = ApiError::invalid("invalid_name", msg);
                err.field = Some(field);
                err
            }
            DomainError::NonAscii | DomainError::WrongFieldCount { .. } => {
                let mut err = ApiError::invalid("invalid_name", msg);
                err.field = Some("document_name".into());
                err
            }
            DomainError::NotLatestVersion => ApiError::conflict("not_latest_version", msg),
            DomainError::InvalidTransition { .. } => ApiError::invalid("invalid_transition", msg),
            DomainError::InvalidSuitability(_) => ApiError::invalid("invalid_suitability", msg),
            _ => ApiError::invalid("invalid", msg),
        }
    }
}

impl From<DbError> for ApiError {
    fn from(e: DbError) -> Self {
        if cde_db::is_unique_violation(&e) {
            return ApiError::conflict("already_exists", "Đã tồn tại");
        }
        match e {
            DbError::Domain(d) => d.into(),
            DbError::NotFound => ApiError::not_found(),
            other => ApiError::internal(other),
        }
    }
}

impl From<StorageError> for ApiError {
    fn from(e: StorageError) -> Self {
        ApiError::internal(e)
    }
}
