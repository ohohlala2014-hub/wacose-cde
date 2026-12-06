use cde_domain::{check_transition, next_revision, DomainError, Revision, RevisionHistory, State};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use uuid::Uuid;

use crate::{DbError, DbResult};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Version {
    pub id: Uuid,
    pub container_id: Uuid,
    pub seq: Option<i32>,
    pub revision: Option<String>,
    pub state: String,
    pub suitability: String,
    pub status: String,
    #[serde(skip)]
    pub object_key: String,
    pub original_filename: String,
    pub sha256: Option<String>,
    pub size_bytes: Option<i64>,
    pub created_by: Uuid,
    pub created_at: DateTime<Utc>,
    pub ready_at: Option<DateTime<Utc>>,
    #[serde(skip)]
    pub title: String,
}

impl Version {
    pub fn state(&self) -> State {
        self.state.parse().expect("state checked by database")
    }
}

pub struct NewUpload<'a> {
    pub id: Uuid,
    pub container_id: Uuid,
    pub object_key: &'a str,
    pub original_filename: &'a str,
    pub created_by: Uuid,
    /// Tiêu đề đề xuất; áp vào hồ sơ khi tải lên hoàn tất.
    pub title: &'a str,
}

/// Bắt đầu tải lên: tạo phiên bản WIP ở trạng thái `pending`, chưa có mã phiên bản.
pub async fn begin(pool: &PgPool, up: NewUpload<'_>) -> DbResult<Version> {
    Ok(sqlx::query_as::<_, Version>(
        "INSERT INTO versions (id, container_id, state, suitability, status, object_key, original_filename, created_by, title)
         VALUES ($1, $2, 'wip', 'S0', 'pending', $3, $4, $5, $6) RETURNING *",
    )
    .bind(up.id)
    .bind(up.container_id)
    .bind(up.object_key)
    .bind(up.original_filename)
    .bind(up.created_by)
    .bind(up.title)
    .fetch_one(pool)
    .await?)
}

pub async fn get(pool: &PgPool, id: Uuid) -> DbResult<Option<Version>> {
    Ok(
        sqlx::query_as::<_, Version>("SELECT * FROM versions WHERE id = $1")
            .bind(id)
            .fetch_optional(pool)
            .await?,
    )
}

async fn lock_container(conn: &mut PgConnection, container_id: Uuid) -> DbResult<()> {
    sqlx::query("SELECT id FROM containers WHERE id = $1 FOR UPDATE")
        .bind(container_id)
        .fetch_optional(&mut *conn)
        .await?
        .ok_or(DbError::NotFound)?;
    Ok(())
}

async fn latest_ready_conn(
    conn: &mut PgConnection,
    container_id: Uuid,
) -> DbResult<Option<Version>> {
    Ok(sqlx::query_as::<_, Version>(
        "SELECT * FROM versions WHERE container_id = $1 AND status = 'ready' ORDER BY seq DESC LIMIT 1",
    )
    .bind(container_id)
    .fetch_optional(&mut *conn)
    .await?)
}

struct History {
    revs: RevisionHistory,
    max_seq: i32,
    /// Phiên bản sơ bộ có mã lớn nhất, ví dụ P02.03.
    max_preliminary: Option<Revision>,
}

async fn history(conn: &mut PgConnection, container_id: Uuid) -> DbResult<History> {
    let rows: Vec<(Option<String>, Option<i32>)> = sqlx::query_as(
        "SELECT revision, seq FROM versions WHERE container_id = $1 AND status = 'ready'",
    )
    .bind(container_id)
    .fetch_all(&mut *conn)
    .await?;
    let mut revs = Vec::with_capacity(rows.len());
    let mut max_seq = 0;
    let mut max_preliminary: Option<(u16, u16)> = None;
    for (r, seq) in rows {
        if let Some(r) = r {
            let r: Revision = r.parse()?;
            if let Revision::Preliminary { major, minor } = r {
                max_preliminary = max_preliminary.max(Some((major, minor)));
            }
            revs.push(r);
        }
        max_seq = max_seq.max(seq.unwrap_or(0));
    }
    Ok(History {
        revs: RevisionHistory::from_revisions(&revs),
        max_seq,
        max_preliminary: max_preliminary
            .map(|(major, minor)| Revision::Preliminary { major, minor }),
    })
}

fn parse_rev(v: &Version) -> DbResult<Revision> {
    Ok(v.revision.as_deref().unwrap_or_default().parse()?)
}

/// Hoàn tất tải lên. Mã phiên bản được cấp tại đây, dưới khóa của hồ sơ,
/// nên hai người tải lên cùng lúc nhận hai mã nối tiếp nhau.
pub async fn mark_ready(
    pool: &PgPool,
    version_id: Uuid,
    sha256: &str,
    size_bytes: i64,
) -> DbResult<Version> {
    let mut tx = pool.begin().await?;
    let pending = sqlx::query_as::<_, Version>("SELECT * FROM versions WHERE id = $1")
        .bind(version_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(DbError::NotFound)?;
    lock_container(&mut tx, pending.container_id).await?;
    let pending = sqlx::query_as::<_, Version>("SELECT * FROM versions WHERE id = $1 FOR UPDATE")
        .bind(version_id)
        .fetch_one(&mut *tx)
        .await?;
    if pending.status == "ready" {
        tx.commit().await?;
        return Ok(pending);
    }
    let latest = latest_ready_conn(&mut tx, pending.container_id).await?;
    let h = history(&mut tx, pending.container_id).await?;
    // Sau khi phát hành (mã C) thì mở số chính mới; nếu không, tăng số phụ của mã sơ bộ lớn nhất.
    let prev = match &latest {
        Some(l) => match parse_rev(l)? {
            c @ Revision::Contractual { .. } => Some(c),
            p => h.max_preliminary.clone().or(Some(p)),
        },
        None => None,
    };
    let rev = next_revision(prev.as_ref(), State::Wip, h.revs);
    let seq = h.max_seq + 1;
    let v = sqlx::query_as::<_, Version>(
        "UPDATE versions SET status = 'ready', seq = $2, revision = $3, sha256 = $4, size_bytes = $5, ready_at = now()
         WHERE id = $1 RETURNING *",
    )
    .bind(version_id)
    .bind(seq)
    .bind(rev.to_string())
    .bind(sha256)
    .bind(size_bytes)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(v)
}

/// Chuyển trạng thái: tạo phiên bản mới dùng lại file của phiên bản `from_id`.
/// Phiên bản cũ giữ nguyên.
/// - Từ WIP, hoặc trả về WIP: phải là phiên bản mới nhất của hồ sơ.
/// - Từ Chia sẻ/Phát hành sang Phát hành/Lưu trữ: phải là phiên bản mới nhất ngoài khu vực WIP,
///   để một bản WIP mới đang làm không chặn việc phát hành bản đã chia sẻ.
pub async fn transition(
    pool: &PgPool,
    from_id: Uuid,
    to: State,
    suitability: &str,
    actor: Uuid,
) -> DbResult<Version> {
    let mut tx = pool.begin().await?;
    let v = transition_in(&mut tx, from_id, to, suitability, actor).await?;
    tx.commit().await?;
    Ok(v)
}

/// Như `transition` nhưng chạy trong giao dịch của người gọi (để ghi cùng kết quả duyệt).
/// Các yêu cầu duyệt còn chờ của hồ sơ bị đóng ("superseded") vì phiên bản đã đổi.
pub async fn transition_in(
    tx: &mut PgConnection,
    from_id: Uuid,
    to: State,
    suitability: &str,
    actor: Uuid,
) -> DbResult<Version> {
    let from =
        sqlx::query_as::<_, Version>("SELECT * FROM versions WHERE id = $1 AND status = 'ready'")
            .bind(from_id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(DbError::NotFound)?;
    lock_container(tx, from.container_id).await?;
    let latest = if from.state() == State::Wip || to == State::Wip {
        latest_ready_conn(tx, from.container_id).await?
    } else {
        sqlx::query_as::<_, Version>(
            "SELECT * FROM versions WHERE container_id = $1 AND status = 'ready' AND state <> 'wip'
             ORDER BY seq DESC LIMIT 1",
        )
        .bind(from.container_id)
        .fetch_optional(&mut *tx)
        .await?
    }
    .ok_or(DbError::NotFound)?;
    if latest.id != from.id {
        return Err(DomainError::NotLatestVersion.into());
    }
    // Khi lưu trữ, mã mục đích giữ nguyên.
    let suitability = if to == State::Archived {
        from.suitability.as_str()
    } else {
        suitability
    };
    check_transition(from.state(), to, suitability)?;
    let h = history(tx, from.container_id).await?;
    let rev = next_revision(Some(&parse_rev(&from)?), to, h.revs);
    let v = sqlx::query_as::<_, Version>(
        "INSERT INTO versions (id, container_id, seq, revision, state, suitability, status, object_key,
                               original_filename, sha256, size_bytes, created_by, ready_at)
         VALUES ($1, $2, $3, $4, $5, $6, 'ready', $7, $8, $9, $10, $11, now()) RETURNING *",
    )
    .bind(Uuid::new_v4())
    .bind(from.container_id)
    .bind(h.max_seq + 1)
    .bind(rev.to_string())
    .bind(to.as_str())
    .bind(suitability)
    .bind(&from.object_key)
    .bind(&from.original_filename)
    .bind(&from.sha256)
    .bind(from.size_bytes)
    .bind(actor)
    .fetch_one(&mut *tx)
    .await?;
    crate::reviews::supersede_for_container(&mut *tx, from.container_id).await?;
    Ok(v)
}

/// Phiên bản đã hoàn tất, mới nhất trước. `include_wip = false` ẩn phiên bản WIP.
pub async fn list_ready(
    pool: &PgPool,
    container_id: Uuid,
    include_wip: bool,
) -> DbResult<Vec<Version>> {
    Ok(sqlx::query_as::<_, Version>(
        "SELECT * FROM versions WHERE container_id = $1 AND status = 'ready' AND ($2 OR state <> 'wip')
         ORDER BY seq DESC",
    )
    .bind(container_id)
    .bind(include_wip)
    .fetch_all(pool)
    .await?)
}

pub async fn latest_ready(pool: &PgPool, container_id: Uuid) -> DbResult<Option<Version>> {
    let mut conn = pool.acquire().await?;
    latest_ready_conn(&mut conn, container_id).await
}
