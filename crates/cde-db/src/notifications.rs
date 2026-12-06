use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Notification {
    pub id: Uuid,
    pub user_id: Uuid,
    pub project_id: Option<Uuid>,
    pub kind: String,
    pub title: String,
    pub link: String,
    pub read_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

pub async fn push<'e, E: sqlx::PgExecutor<'e>>(
    exec: E,
    user_id: Uuid,
    project_id: Option<Uuid>,
    kind: &str,
    title: &str,
    link: &str,
) -> DbResult<()> {
    sqlx::query("INSERT INTO notifications (id, user_id, project_id, kind, title, link) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(Uuid::new_v4())
        .bind(user_id)
        .bind(project_id)
        .bind(kind)
        .bind(title)
        .bind(link)
        .execute(exec)
        .await?;
    Ok(())
}

pub async fn list(pool: &PgPool, user_id: Uuid, limit: i64) -> DbResult<Vec<Notification>> {
    Ok(sqlx::query_as::<_, Notification>(
        "SELECT * FROM notifications WHERE user_id = $1 ORDER BY created_at DESC LIMIT $2",
    )
    .bind(user_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(pool)
    .await?)
}

pub async fn unread_count(pool: &PgPool, user_id: Uuid) -> DbResult<i64> {
    Ok(sqlx::query_scalar(
        "SELECT count(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?)
}

/// Đánh dấu đã đọc; `id = None` đánh dấu tất cả. Chỉ tác động tới thông báo của chính người dùng.
pub async fn mark_read(pool: &PgPool, user_id: Uuid, id: Option<Uuid>) -> DbResult<()> {
    sqlx::query(
        "UPDATE notifications SET read_at = now()
         WHERE user_id = $1 AND read_at IS NULL AND ($2::uuid IS NULL OR id = $2)",
    )
    .bind(user_id)
    .bind(id)
    .execute(pool)
    .await?;
    Ok(())
}
