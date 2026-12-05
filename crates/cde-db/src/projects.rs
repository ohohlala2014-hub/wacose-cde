use cde_domain::{NamingScheme, Role};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::types::Json;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Project {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub naming: Json<NamingScheme>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Member {
    pub user_id: Uuid,
    pub email: String,
    pub display_name: String,
    pub role: String,
}

/// Tạo dự án; người tạo trở thành Admin.
pub async fn create(
    pool: &PgPool,
    code: &str,
    name: &str,
    naming: &NamingScheme,
    owner: Uuid,
) -> DbResult<Project> {
    let mut tx = pool.begin().await?;
    let p = sqlx::query_as::<_, Project>(
        "INSERT INTO projects (id, code, name, naming) VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(code.trim())
    .bind(name.trim())
    .bind(Json(naming))
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("INSERT INTO project_members (project_id, user_id, role) VALUES ($1, $2, 'admin')")
        .bind(p.id)
        .bind(owner)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(p)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Project>> {
    Ok(
        sqlx::query_as::<_, Project>("SELECT * FROM projects WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn list_for_user(pool: &PgPool, user_id: Uuid) -> DbResult<Vec<Project>> {
    Ok(sqlx::query_as::<_, Project>(
        "SELECT p.* FROM projects p JOIN project_members m ON m.project_id = p.id
         WHERE m.user_id = $1 ORDER BY p.created_at DESC",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?)
}

pub async fn member_role(pool: &PgPool, project_id: Uuid, user_id: Uuid) -> DbResult<Option<Role>> {
    let r: Option<String> = sqlx::query_scalar(
        "SELECT role FROM project_members WHERE project_id = $1 AND user_id = $2",
    )
    .bind(project_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?;
    Ok(match r {
        Some(s) => Some(s.parse()?),
        None => None,
    })
}

/// Đặt vai trò; `None` gỡ người dùng khỏi dự án.
pub async fn set_member(
    pool: &PgPool,
    project_id: Uuid,
    user_id: Uuid,
    role: Option<Role>,
) -> DbResult<()> {
    match role {
        Some(r) => {
            sqlx::query(
                "INSERT INTO project_members (project_id, user_id, role) VALUES ($1, $2, $3)
                 ON CONFLICT (project_id, user_id) DO UPDATE SET role = EXCLUDED.role",
            )
            .bind(project_id)
            .bind(user_id)
            .bind(r.as_str())
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("DELETE FROM project_members WHERE project_id = $1 AND user_id = $2")
                .bind(project_id)
                .bind(user_id)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

pub async fn members(pool: &PgPool, project_id: Uuid) -> DbResult<Vec<Member>> {
    Ok(sqlx::query_as::<_, Member>(
        "SELECT u.id AS user_id, u.email, u.display_name, m.role FROM project_members m
         JOIN users u ON u.id = m.user_id WHERE m.project_id = $1 ORDER BY u.display_name",
    )
    .bind(project_id)
    .fetch_all(pool)
    .await?)
}

pub async fn is_admin_anywhere(pool: &PgPool, user_id: Uuid) -> DbResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM project_members WHERE user_id = $1 AND role = 'admin')",
    )
    .bind(user_id)
    .fetch_one(pool)
    .await?)
}
