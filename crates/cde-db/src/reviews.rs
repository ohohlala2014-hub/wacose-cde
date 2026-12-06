use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{DbError, DbResult};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Review {
    pub id: Uuid,
    pub project_id: Uuid,
    pub version_id: Uuid,
    pub target_state: String,
    pub target_suitability: String,
    pub message: String,
    pub requested_by: Uuid,
    pub reviewer_id: Uuid,
    pub status: String,
    pub comment: String,
    pub result_version_id: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

/// Yêu cầu duyệt kèm thông tin để hiển thị.
#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ReviewRow {
    pub id: Uuid,
    pub version_id: Uuid,
    pub container_id: Uuid,
    pub document_name: String,
    pub revision: Option<String>,
    pub from_state: String,
    pub target_state: String,
    pub target_suitability: String,
    pub message: String,
    pub requested_by: Uuid,
    pub requester_name: String,
    pub reviewer_id: Uuid,
    pub reviewer_name: String,
    pub status: String,
    pub comment: String,
    pub created_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

pub struct NewReview<'a> {
    pub project_id: Uuid,
    pub version_id: Uuid,
    pub target_state: &'a str,
    pub target_suitability: &'a str,
    pub message: &'a str,
    pub requested_by: Uuid,
    pub reviewer_id: Uuid,
}

pub async fn create(pool: &PgPool, r: NewReview<'_>) -> DbResult<Review> {
    Ok(sqlx::query_as::<_, Review>(
        "INSERT INTO reviews (id, project_id, version_id, target_state, target_suitability, message, requested_by, reviewer_id)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(r.project_id)
    .bind(r.version_id)
    .bind(r.target_state)
    .bind(r.target_suitability)
    .bind(r.message)
    .bind(r.requested_by)
    .bind(r.reviewer_id)
    .fetch_one(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Review>> {
    Ok(
        sqlx::query_as::<_, Review>("SELECT * FROM reviews WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Đóng các yêu cầu còn chờ của hồ sơ khi hồ sơ có phiên bản mới hoặc đổi trạng thái.
pub async fn supersede_for_container<'e, E: sqlx::PgExecutor<'e>>(
    exec: E,
    container_id: Uuid,
) -> DbResult<u64> {
    Ok(sqlx::query(
        "UPDATE reviews SET status = 'superseded', decided_at = now()
         WHERE status = 'pending' AND version_id IN (SELECT id FROM versions WHERE container_id = $1)",
    )
    .bind(container_id)
    .execute(exec)
    .await?
    .rows_affected())
}

/// Khóa yêu cầu còn chờ (để duyệt); `None` nếu đã được xử lý.
pub async fn lock_pending(conn: &mut PgConnection, id: Uuid) -> DbResult<Option<Review>> {
    Ok(sqlx::query_as::<_, Review>(
        "SELECT * FROM reviews WHERE id = $1 AND status = 'pending' FOR UPDATE",
    )
    .bind(id)
    .fetch_optional(conn)
    .await?)
}

/// Ghi kết quả. Người gọi phải giữ khóa từ `lock_pending` trong cùng giao dịch.
pub async fn decide(
    conn: &mut PgConnection,
    id: Uuid,
    approved: bool,
    comment: &str,
    result_version_id: Option<Uuid>,
) -> DbResult<Review> {
    sqlx::query_as::<_, Review>(
        "UPDATE reviews SET status = $2, comment = $3, result_version_id = $4, decided_at = now()
         WHERE id = $1 RETURNING *",
    )
    .bind(id)
    .bind(if approved { "approved" } else { "rejected" })
    .bind(comment)
    .bind(result_version_id)
    .fetch_optional(conn)
    .await?
    .ok_or(DbError::NotFound)
}

const ROW_SQL: &str = "SELECT r.id, r.version_id, v.container_id, c.name AS document_name, v.revision, v.state AS from_state,
        r.target_state, r.target_suitability, r.message, r.requested_by, rq.display_name AS requester_name,
        r.reviewer_id, rv.display_name AS reviewer_name, r.status, r.comment, r.created_at, r.decided_at
    FROM reviews r
    JOIN versions v ON v.id = r.version_id
    JOIN containers c ON c.id = v.container_id
    JOIN users rq ON rq.id = r.requested_by
    JOIN users rv ON rv.id = r.reviewer_id";

/// `only_user`: chỉ yêu cầu do người này gửi hoặc cần người này duyệt.
pub async fn list(
    pool: &PgPool,
    project_id: Uuid,
    only_user: Option<Uuid>,
    status: Option<&str>,
) -> DbResult<Vec<ReviewRow>> {
    Ok(sqlx::query_as::<_, ReviewRow>(&format!(
        "{ROW_SQL} WHERE r.project_id = $1
           AND ($2::uuid IS NULL OR r.requested_by = $2 OR r.reviewer_id = $2)
           AND ($3::text IS NULL OR r.status = $3)
         ORDER BY r.created_at DESC LIMIT 200"
    ))
    .bind(project_id)
    .bind(only_user)
    .bind(status)
    .fetch_all(pool)
    .await?)
}

pub async fn pending_for_version(pool: &PgPool, version_id: Uuid) -> DbResult<Option<ReviewRow>> {
    Ok(sqlx::query_as::<_, ReviewRow>(&format!(
        "{ROW_SQL} WHERE r.version_id = $1 AND r.status = 'pending'"
    ))
    .bind(version_id)
    .fetch_optional(pool)
    .await?)
}
