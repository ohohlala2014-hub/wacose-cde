use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct AuditEntry {
    pub id: i64,
    pub project_id: Option<Uuid>,
    pub actor: Uuid,
    pub actor_name: String,
    pub action: String,
    pub target: serde_json::Value,
    pub at: DateTime<Utc>,
}

pub async fn append<'e, E>(
    exec: E,
    project_id: Option<Uuid>,
    actor: Uuid,
    action: &str,
    target: serde_json::Value,
) -> DbResult<()>
where
    E: sqlx::PgExecutor<'e>,
{
    sqlx::query(
        "INSERT INTO audit_log (project_id, actor, action, target) VALUES ($1, $2, $3, $4)",
    )
    .bind(project_id)
    .bind(actor)
    .bind(action)
    .bind(target)
    .execute(exec)
    .await?;
    Ok(())
}

pub async fn list(pool: &PgPool, project_id: Uuid, limit: i64) -> DbResult<Vec<AuditEntry>> {
    Ok(sqlx::query_as::<_, AuditEntry>(
        "SELECT a.id, a.project_id, a.actor, u.display_name AS actor_name, a.action, a.target, a.at
         FROM audit_log a JOIN users u ON u.id = a.actor
         WHERE a.project_id = $1 ORDER BY a.id DESC LIMIT $2",
    )
    .bind(project_id)
    .bind(limit.clamp(1, 1000))
    .fetch_all(pool)
    .await?)
}
