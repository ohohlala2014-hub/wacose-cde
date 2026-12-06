use chrono::{DateTime, NaiveDate, Utc};
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::DbResult;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Issue {
    pub id: Uuid,
    pub project_id: Uuid,
    pub number: i32,
    pub kind: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub assignee_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub container_id: Option<Uuid>,
    pub document_name: Option<String>,
    pub version_id: Option<Uuid>,
    pub ifc_guid: Option<String>,
    pub created_by: Uuid,
    pub creator_name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub comment_count: i64,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Comment {
    pub id: Uuid,
    pub author_id: Uuid,
    pub author_name: String,
    pub body: String,
    pub created_at: DateTime<Utc>,
}

pub struct NewIssue<'a> {
    pub project_id: Uuid,
    pub kind: &'a str,
    pub title: &'a str,
    pub description: &'a str,
    pub priority: &'a str,
    pub assignee_id: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    pub container_id: Option<Uuid>,
    pub version_id: Option<Uuid>,
    pub ifc_guid: Option<&'a str>,
    pub created_by: Uuid,
}

const SQL: &str = "SELECT i.id, i.project_id, i.number, i.kind, i.title, i.description, i.status, i.priority,
        i.assignee_id, a.display_name AS assignee_name, i.due_date, i.container_id, c.name AS document_name,
        i.version_id, i.ifc_guid, i.created_by, cb.display_name AS creator_name, i.created_at, i.updated_at,
        (SELECT count(*) FROM issue_comments ic WHERE ic.issue_id = i.id) AS comment_count
    FROM issues i
    LEFT JOIN users a ON a.id = i.assignee_id
    LEFT JOIN containers c ON c.id = i.container_id
    JOIN users cb ON cb.id = i.created_by";

pub async fn create(pool: &PgPool, n: NewIssue<'_>) -> DbResult<Issue> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT id FROM projects WHERE id = $1 FOR UPDATE")
        .bind(n.project_id)
        .execute(&mut *tx)
        .await?;
    let number: i32 =
        sqlx::query_scalar("SELECT COALESCE(max(number), 0) + 1 FROM issues WHERE project_id = $1")
            .bind(n.project_id)
            .fetch_one(&mut *tx)
            .await?;
    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO issues (id, project_id, number, kind, title, description, priority, assignee_id, due_date,
                             container_id, version_id, ifc_guid, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
    )
    .bind(id)
    .bind(n.project_id)
    .bind(number)
    .bind(n.kind)
    .bind(n.title)
    .bind(n.description)
    .bind(n.priority)
    .bind(n.assignee_id)
    .bind(n.due_date)
    .bind(n.container_id)
    .bind(n.version_id)
    .bind(n.ifc_guid)
    .bind(n.created_by)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(get(pool, id).await?.expect("just inserted"))
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Issue>> {
    Ok(
        sqlx::query_as::<_, Issue>(&format!("{SQL} WHERE i.id = $1"))
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

pub async fn list(
    pool: &PgPool,
    project_id: Uuid,
    status: Option<&str>,
    container_id: Option<Uuid>,
) -> DbResult<Vec<Issue>> {
    Ok(sqlx::query_as::<_, Issue>(&format!(
        "{SQL} WHERE i.project_id = $1 AND ($2::text IS NULL OR i.status = $2)
           AND ($3::uuid IS NULL OR i.container_id = $3)
         ORDER BY i.number DESC LIMIT 500"
    ))
    .bind(project_id)
    .bind(status)
    .bind(container_id)
    .fetch_all(pool)
    .await?)
}

#[derive(Debug, Default)]
pub struct IssuePatch {
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    /// `Some(None)` bỏ giao việc.
    pub assignee_id: Option<Option<Uuid>>,
    pub due_date: Option<Option<NaiveDate>>,
}

pub async fn update(pool: &PgPool, id: Uuid, p: &IssuePatch) -> DbResult<Issue> {
    sqlx::query(
        "UPDATE issues SET
            title = COALESCE($2, title),
            description = COALESCE($3, description),
            status = COALESCE($4, status),
            priority = COALESCE($5, priority),
            assignee_id = CASE WHEN $6 THEN $7 ELSE assignee_id END,
            due_date = CASE WHEN $8 THEN $9 ELSE due_date END,
            updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&p.title)
    .bind(&p.description)
    .bind(&p.status)
    .bind(&p.priority)
    .bind(p.assignee_id.is_some())
    .bind(p.assignee_id.flatten())
    .bind(p.due_date.is_some())
    .bind(p.due_date.flatten())
    .execute(pool)
    .await?;
    get(pool, id).await?.ok_or(crate::DbError::NotFound)
}

pub async fn add_comment(pool: &PgPool, issue_id: Uuid, author: Uuid, body: &str) -> DbResult<()> {
    sqlx::query(
        "INSERT INTO issue_comments (id, issue_id, author_id, body) VALUES ($1, $2, $3, $4)",
    )
    .bind(Uuid::new_v4())
    .bind(issue_id)
    .bind(author)
    .bind(body)
    .execute(pool)
    .await?;
    sqlx::query("UPDATE issues SET updated_at = now() WHERE id = $1")
        .bind(issue_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn comments(pool: &PgPool, issue_id: Uuid) -> DbResult<Vec<Comment>> {
    Ok(sqlx::query_as::<_, Comment>(
        "SELECT ic.id, ic.author_id, u.display_name AS author_name, ic.body, ic.created_at
         FROM issue_comments ic JOIN users u ON u.id = ic.author_id WHERE ic.issue_id = $1 ORDER BY ic.created_at",
    )
    .bind(issue_id)
    .fetch_all(pool)
    .await?)
}
