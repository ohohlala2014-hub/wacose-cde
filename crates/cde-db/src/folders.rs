use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Folder {
    pub id: Uuid,
    pub project_id: Uuid,
    pub parent_id: Option<Uuid>,
    pub name: String,
    pub created_at: DateTime<Utc>,
}

pub async fn create(
    pool: &PgPool,
    project_id: Uuid,
    parent: Option<Uuid>,
    name: &str,
) -> DbResult<Folder> {
    Ok(sqlx::query_as::<_, Folder>(
        "INSERT INTO folders (id, project_id, parent_id, name) VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(project_id)
    .bind(parent)
    .bind(name.trim())
    .fetch_one(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Folder>> {
    Ok(
        sqlx::query_as::<_, Folder>("SELECT * FROM folders WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

/// Mọi thư mục của dự án; giao diện tự dựng cây từ `parent_id`.
pub async fn tree(pool: &PgPool, project_id: Uuid) -> DbResult<Vec<Folder>> {
    Ok(
        sqlx::query_as::<_, Folder>("SELECT * FROM folders WHERE project_id = $1 ORDER BY name")
            .bind(project_id)
            .fetch_all(pool)
            .await?,
    )
}
