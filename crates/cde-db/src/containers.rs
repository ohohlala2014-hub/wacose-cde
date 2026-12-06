use cde_domain::DocumentName;
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Container {
    pub id: Uuid,
    pub project_id: Uuid,
    pub folder_id: Uuid,
    pub name: String,
    pub title: String,
    pub created_at: DateTime<Utc>,
}

/// Hồ sơ cùng tên trong dự án là một; tải lên lần sau tạo phiên bản mới.
pub async fn get_or_create(
    pool: &PgPool,
    project_id: Uuid,
    folder_id: Uuid,
    name: &DocumentName,
) -> DbResult<Container> {
    sqlx::query(
        "INSERT INTO containers (id, project_id, folder_id, name) VALUES ($1, $2, $3, $4)
         ON CONFLICT (project_id, name) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(project_id)
    .bind(folder_id)
    .bind(&name.full)
    .execute(pool)
    .await?;
    Ok(sqlx::query_as::<_, Container>(
        "SELECT * FROM containers WHERE project_id = $1 AND name = $2",
    )
    .bind(project_id)
    .bind(&name.full)
    .fetch_one(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Container>> {
    Ok(
        sqlx::query_as::<_, Container>("SELECT * FROM containers WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ContainerSummary {
    pub id: Uuid,
    pub folder_id: Uuid,
    pub name: String,
    pub title: String,
    pub revision: Option<String>,
    pub state: Option<String>,
    pub suitability: Option<String>,
    pub updated_at: Option<DateTime<Utc>>,
}

/// Hồ sơ trong một thư mục kèm phiên bản mới nhất mà vai trò được phép thấy.
/// `include_wip = false` chỉ xét phiên bản Shared trở lên.
pub async fn list_in_folder(
    pool: &PgPool,
    folder_id: Uuid,
    include_wip: bool,
) -> DbResult<Vec<ContainerSummary>> {
    Ok(sqlx::query_as::<_, ContainerSummary>(
        "SELECT c.id, c.folder_id, c.name, c.title, v.revision, v.state, v.suitability, v.ready_at AS updated_at
         FROM containers c
         JOIN LATERAL (
            SELECT * FROM versions v WHERE v.container_id = c.id AND v.status = 'ready'
              AND ($2 OR v.state <> 'wip')
            ORDER BY v.seq DESC LIMIT 1
         ) v ON true
         WHERE c.folder_id = $1 ORDER BY c.name",
    )
    .bind(folder_id)
    .bind(include_wip)
    .fetch_all(pool)
    .await?)
}

/// Chuyển hồ sơ sang thư mục khác nếu nó chưa có phiên bản nào hoàn tất; trả về hồ sơ sau cùng.
pub async fn move_if_empty(pool: &PgPool, id: Uuid, folder_id: Uuid) -> DbResult<Container> {
    sqlx::query(
        "UPDATE containers SET folder_id = $2 WHERE id = $1
         AND NOT EXISTS (SELECT 1 FROM versions v WHERE v.container_id = $1 AND v.status = 'ready')",
    )
    .bind(id)
    .bind(folder_id)
    .execute(pool)
    .await?;
    get(pool, id).await?.ok_or(crate::DbError::NotFound)
}

/// Đặt tiêu đề hồ sơ (mô tả dễ đọc bên cạnh mã ISO 19650), nếu tiêu đề mới không rỗng.
pub async fn set_title(pool: &PgPool, id: Uuid, title: &str) -> DbResult<()> {
    if title.trim().is_empty() {
        return Ok(());
    }
    sqlx::query("UPDATE containers SET title = $2 WHERE id = $1")
        .bind(id)
        .bind(title.trim())
        .execute(pool)
        .await?;
    Ok(())
}
