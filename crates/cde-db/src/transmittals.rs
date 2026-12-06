use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Transmittal {
    pub id: Uuid,
    pub project_id: Uuid,
    pub number: i32,
    pub subject: String,
    pub message: String,
    pub sender_id: Uuid,
    pub sender_name: String,
    pub created_at: DateTime<Utc>,
    pub item_count: i64,
    pub recipient_count: i64,
    pub acknowledged_count: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Item {
    pub version_id: Uuid,
    pub container_id: Uuid,
    pub document_name: String,
    pub revision: Option<String>,
    pub state: String,
    pub suitability: String,
    pub original_filename: String,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Recipient {
    pub user_id: Uuid,
    pub display_name: String,
    pub email: String,
    pub acknowledged_at: Option<DateTime<Utc>>,
}

/// Tạo phiếu với số thứ tự tiếp theo của dự án (TR-0001, TR-0002...), trong một giao dịch.
pub async fn create(
    pool: &PgPool,
    project_id: Uuid,
    subject: &str,
    message: &str,
    sender: Uuid,
    version_ids: &[Uuid],
    recipients: &[Uuid],
) -> DbResult<Uuid> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM projects WHERE id = $1 FOR UPDATE")
        .bind(project_id)
        .execute(&mut *tx)
        .await?;
    let number: i32 = sqlx::query_scalar(
        "SELECT COALESCE(max(number), 0) + 1 FROM transmittals WHERE project_id = $1",
    )
    .bind(project_id)
    .fetch_one(&mut *tx)
    .await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO transmittals (id, project_id, number, subject, message, sender_id) VALUES ($1, $2, $3, $4, $5, $6)")
        .bind(id)
        .bind(project_id)
        .bind(number)
        .bind(subject)
        .bind(message)
        .bind(sender)
        .execute(&mut *tx)
        .await?;
    for v in version_ids {
        sqlx::query("INSERT INTO transmittal_items (transmittal_id, version_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(v)
            .execute(&mut *tx)
            .await?;
    }
    for u in recipients {
        sqlx::query("INSERT INTO transmittal_recipients (transmittal_id, user_id) VALUES ($1, $2) ON CONFLICT DO NOTHING")
            .bind(id)
            .bind(u)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await?;
    Ok(id)
}

const LIST_SQL: &str = "SELECT t.id, t.project_id, t.number, t.subject, t.message, t.sender_id, u.display_name AS sender_name, t.created_at,
        (SELECT count(*) FROM transmittal_items i WHERE i.transmittal_id = t.id) AS item_count,
        (SELECT count(*) FROM transmittal_recipients r WHERE r.transmittal_id = t.id) AS recipient_count,
        (SELECT count(*) FROM transmittal_recipients r WHERE r.transmittal_id = t.id AND r.acknowledged_at IS NOT NULL) AS acknowledged_count
    FROM transmittals t JOIN users u ON u.id = t.sender_id";

/// `only_user`: chỉ phiếu người này gửi hoặc nhận.
pub async fn list(
    pool: &PgPool,
    project_id: Uuid,
    only_user: Option<Uuid>,
) -> DbResult<Vec<Transmittal>> {
    Ok(sqlx::query_as::<_, Transmittal>(&format!(
        "{LIST_SQL} WHERE t.project_id = $1 AND ($2::uuid IS NULL OR t.sender_id = $2
            OR EXISTS (SELECT 1 FROM transmittal_recipients r WHERE r.transmittal_id = t.id AND r.user_id = $2))
         ORDER BY t.number DESC"
    ))
    .bind(project_id)
    .bind(only_user)
    .fetch_all(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Transmittal>> {
    Ok(
        sqlx::query_as::<_, Transmittal>(&format!("{LIST_SQL} WHERE t.id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn items(pool: &PgPool, id: Uuid) -> DbResult<Vec<Item>> {
    Ok(sqlx::query_as::<_, Item>(
        "SELECT v.id AS version_id, v.container_id, c.name AS document_name, v.revision, v.state, v.suitability, v.original_filename
         FROM transmittal_items i JOIN versions v ON v.id = i.version_id JOIN containers c ON c.id = v.container_id
         WHERE i.transmittal_id = $1 ORDER BY c.name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

pub async fn recipients(pool: &PgPool, id: Uuid) -> DbResult<Vec<Recipient>> {
    Ok(sqlx::query_as::<_, Recipient>(
        "SELECT u.id AS user_id, u.display_name, u.email, r.acknowledged_at
         FROM transmittal_recipients r JOIN users u ON u.id = r.user_id WHERE r.transmittal_id = $1 ORDER BY u.display_name",
    )
    .bind(id)
    .fetch_all(pool)
    .await?)
}

/// Trả `false` nếu người này không phải người nhận.
pub async fn acknowledge(pool: &PgPool, id: Uuid, user_id: Uuid) -> DbResult<bool> {
    let r = sqlx::query(
        "UPDATE transmittal_recipients SET acknowledged_at = COALESCE(acknowledged_at, now())
         WHERE transmittal_id = $1 AND user_id = $2",
    )
    .bind(id)
    .bind(user_id)
    .execute(pool)
    .await?;
    Ok(r.rows_affected() == 1)
}

/// Phiên bản người này được xem qua phiếu chuyển giao (người nhận được xem cả khi là Khách xem).
pub async fn user_received_version(
    pool: &PgPool,
    user_id: Uuid,
    version_id: Uuid,
) -> DbResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM transmittal_items i JOIN transmittal_recipients r ON r.transmittal_id = i.transmittal_id
                        WHERE i.version_id = $1 AND r.user_id = $2)",
    )
    .bind(version_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?)
}
