//! Tìm kiếm hồ sơ và số liệu tổng quan của dự án.
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct SearchHit {
    pub container_id: Uuid,
    pub folder_id: Uuid,
    pub folder_name: String,
    pub name: String,
    pub title: String,
    pub revision: Option<String>,
    pub state: String,
    pub original_filename: String,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Tìm theo tên hồ sơ, tiêu đề hoặc tên file gốc (không phân biệt hoa thường).
pub async fn search(
    pool: &PgPool,
    project_id: Uuid,
    q: &str,
    include_wip: bool,
) -> DbResult<Vec<SearchHit>> {
    let pattern = format!(
        "%{}%",
        q.replace('\\', "\\\\")
            .replace('%', "\\%")
            .replace('_', "\\_")
    );
    Ok(sqlx::query_as::<_, SearchHit>(
        "SELECT c.id AS container_id, c.folder_id, f.name AS folder_name, c.name, c.title, v.revision, v.state,
                v.original_filename, v.ready_at AS updated_at
         FROM containers c
         JOIN folders f ON f.id = c.folder_id
         JOIN LATERAL (
            SELECT * FROM versions v WHERE v.container_id = c.id AND v.status = 'ready' AND ($3 OR v.state <> 'wip')
            ORDER BY v.seq DESC LIMIT 1
         ) v ON true
         WHERE c.project_id = $1 AND (c.name ILIKE $2 OR c.title ILIKE $2 OR v.original_filename ILIKE $2)
         ORDER BY c.name LIMIT 100",
    )
    .bind(project_id)
    .bind(pattern)
    .bind(include_wip)
    .fetch_all(pool)
    .await?)
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct Dashboard {
    pub documents_by_state: Vec<(String, i64)>,
    pub pending_reviews: i64,
    pub my_pending_reviews: i64,
    pub open_issues: i64,
    pub overdue_issues: i64,
    pub my_open_issues: i64,
    pub transmittals: i64,
    pub unacknowledged_for_me: i64,
}

pub async fn dashboard(
    pool: &PgPool,
    project_id: Uuid,
    user_id: Uuid,
    include_wip: bool,
) -> DbResult<Dashboard> {
    let documents_by_state: Vec<(String, i64)> = sqlx::query_as(
        "SELECT v.state, count(*) FROM containers c
         JOIN LATERAL (
            SELECT state FROM versions v WHERE v.container_id = c.id AND v.status = 'ready' AND ($2 OR v.state <> 'wip')
            ORDER BY v.seq DESC LIMIT 1
         ) v ON true
         WHERE c.project_id = $1 GROUP BY v.state",
    )
    .bind(project_id)
    .bind(include_wip)
    .fetch_all(pool)
    .await?;
    let row: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT
           (SELECT count(*) FROM reviews WHERE project_id = $1 AND status = 'pending'),
           (SELECT count(*) FROM reviews WHERE project_id = $1 AND status = 'pending' AND reviewer_id = $2),
           (SELECT count(*) FROM issues WHERE project_id = $1 AND status IN ('open', 'in_progress')),
           (SELECT count(*) FROM issues WHERE project_id = $1 AND status IN ('open', 'in_progress') AND due_date < current_date),
           (SELECT count(*) FROM issues WHERE project_id = $1 AND status IN ('open', 'in_progress') AND assignee_id = $2),
           (SELECT count(*) FROM transmittals WHERE project_id = $1),
           (SELECT count(*) FROM transmittal_recipients r JOIN transmittals t ON t.id = r.transmittal_id
              WHERE t.project_id = $1 AND r.user_id = $2 AND r.acknowledged_at IS NULL)",
    )
    .bind(project_id)
    .bind(user_id)
    .fetch_one(pool)
    .await?;
    Ok(Dashboard {
        documents_by_state,
        pending_reviews: row.0,
        my_pending_reviews: row.1,
        open_issues: row.2,
        overdue_issues: row.3,
        my_open_issues: row.4,
        transmittals: row.5,
        unacknowledged_for_me: row.6,
    })
}
