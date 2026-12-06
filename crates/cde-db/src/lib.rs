//! Truy cập PostgreSQL cho CDE.
pub mod audit;
pub mod containers;
pub mod folders;
pub mod insights;
pub mod issues;
pub mod notifications;
pub mod projects;
pub mod reviews;
pub mod transmittals;
pub mod users;
pub mod versions;

pub use sqlx::PgPool;

use cde_domain::DomainError;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlx(#[from] sqlx::Error),
    #[error(transparent)]
    Domain(#[from] DomainError),
    #[error("không tìm thấy")]
    NotFound,
}

pub type DbResult<T> = Result<T, DbError>;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// Lỗi vi phạm ràng buộc UNIQUE của Postgres.
pub fn is_unique_violation(e: &DbError) -> bool {
    matches!(e, DbError::Sqlx(sqlx::Error::Database(d)) if d.code().as_deref() == Some("23505"))
}
