//! Luồng duyệt, phiếu chuyển giao, vấn đề/RFI, thông báo, tìm kiếm và tổng quan dự án.
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use cde_db::{
    containers, insights, issues, notifications, projects, reviews, transmittals, versions,
};
use cde_domain::{check_transition, role_allows, Action, Role, State as DocState};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::authz::require;
use crate::error::{ApiError, ApiResult};
use crate::routes::versions::load_visible;
use crate::AppState;

fn action_for(to: DocState) -> Action {
    match to {
        DocState::Wip | DocState::Shared => Action::Share,
        DocState::Published => Action::Publish,
        DocState::Archived => Action::Archive,
    }
}

fn text(s: &str, max: usize, code: &'static str, what: &str) -> ApiResult<String> {
    let t = s.trim();
    if t.chars().count() > max {
        return Err(ApiError::invalid(
            code,
            format!("{what} quá dài (tối đa {max} ký tự)"),
        ));
    }
    Ok(t.to_string())
}

fn required(s: &str, max: usize, code: &'static str, what: &str) -> ApiResult<String> {
    let t = text(s, max, code, what)?;
    if t.is_empty() {
        return Err(ApiError::invalid(code, format!("Vui lòng nhập {what}")));
    }
    Ok(t)
}

async fn member_or_invalid(st: &AppState, project_id: Uuid, user_id: Uuid) -> ApiResult<Role> {
    projects::member_role(&st.db, project_id, user_id)
        .await?
        .ok_or_else(|| {
            ApiError::invalid("not_member", "Người được chọn không phải thành viên dự án")
        })
}

// ---------- Luồng duyệt ----------

#[derive(Deserialize)]
pub struct ReviewReq {
    pub to: DocState,
    #[serde(default)]
    pub suitability: String,
    pub reviewer_id: Uuid,
    #[serde(default)]
    pub message: String,
}

pub async fn request_review(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(version_id): Path<Uuid>,
    Json(req): Json<ReviewReq>,
) -> ApiResult<(StatusCode, Json<reviews::Review>)> {
    let (v, project_id, _) = load_visible(&st, &user, version_id).await?;
    require(&st, &user, project_id, Action::Upload).await?;
    if v.status != "ready" {
        return Err(ApiError::not_found());
    }
    let latest = versions::latest_ready(&st.db, v.container_id).await?;
    if latest.map(|l| l.id) != Some(v.id) {
        return Err(cde_domain::DomainError::NotLatestVersion.into());
    }
    let suitability = req.suitability.trim().to_string();
    check_transition(v.state(), req.to, &suitability)?;
    if req.to == DocState::Wip {
        return Err(ApiError::invalid(
            "invalid_transition",
            "Không cần duyệt để trả về Đang làm",
        ));
    }
    let reviewer_role = member_or_invalid(&st, project_id, req.reviewer_id).await?;
    if !role_allows(reviewer_role, action_for(req.to)) {
        return Err(ApiError::invalid(
            "reviewer_cannot_approve",
            "Người duyệt được chọn không có quyền chuyển hồ sơ sang trạng thái này",
        ));
    }
    let message = text(&req.message, 2000, "invalid_message", "Lời nhắn")?;
    let r = reviews::create(
        &st.db,
        reviews::NewReview {
            project_id,
            version_id,
            target_state: req.to.as_str(),
            target_suitability: &suitability,
            message: &message,
            requested_by: user.id,
            reviewer_id: req.reviewer_id,
        },
    )
    .await
    .map_err(|e| {
        if cde_db::is_unique_violation(&e) {
            ApiError::conflict("review_pending", "Phiên bản này đang chờ duyệt")
        } else {
            e.into()
        }
    })?;
    let doc = containers::get(&st.db, v.container_id)
        .await?
        .map(|c| c.name)
        .unwrap_or_default();
    notifications::push(
        &st.db,
        req.reviewer_id,
        Some(project_id),
        "review.requested",
        &format!(
            "Yêu cầu duyệt {doc} ({})",
            v.revision.as_deref().unwrap_or("")
        ),
        &format!("/projects/{project_id}?tab=reviews"),
    )
    .await?;
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "review.request",
        json!({"review_id": r.id, "version_id": v.id, "to": r.target_state, "reviewer": r.reviewer_id}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(r)))
}

#[derive(Deserialize)]
pub struct ReviewListQ {
    pub status: Option<String>,
}

pub async fn list_reviews(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Query(q): Query<ReviewListQ>,
) -> ApiResult<Json<Vec<reviews::ReviewRow>>> {
    let role = require(&st, &user, project_id, Action::ViewShared).await?;
    // Trưởng nhóm/Quản trị thấy tất cả; người khác chỉ thấy yêu cầu của mình.
    let only = if role_allows(role, Action::Share) {
        None
    } else {
        Some(user.id)
    };
    Ok(Json(
        reviews::list(&st.db, project_id, only, q.status.as_deref()).await?,
    ))
}

#[derive(Deserialize)]
pub struct DecideReq {
    pub approve: bool,
    #[serde(default)]
    pub comment: String,
}

pub async fn decide_review(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<DecideReq>,
) -> ApiResult<Json<reviews::Review>> {
    let r = reviews::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(&st, &user, r.project_id, Action::ViewShared).await?;
    if r.reviewer_id != user.id && role != Role::Admin {
        return Err(ApiError::forbidden());
    }
    if r.status != "pending" {
        return Err(ApiError::conflict(
            "review_decided",
            "Yêu cầu này đã được xử lý",
        ));
    }
    let comment = text(&req.comment, 2000, "invalid_comment", "Nhận xét")?;
    if !req.approve && comment.is_empty() {
        return Err(ApiError::invalid(
            "comment_required",
            "Vui lòng ghi lý do từ chối",
        ));
    }
    let to: DocState = r.target_state.parse()?;
    if req.approve {
        require(&st, &user, r.project_id, action_for(to)).await?;
    }
    // Khóa yêu cầu, chuyển trạng thái, ghi kết quả và nhật ký trong cùng một giao dịch:
    // hai người xử lý cùng lúc thì chỉ một người thành công, và không có cảnh "từ chối mà vẫn chia sẻ".
    let mut tx = st.db.begin().await.map_err(cde_db::DbError::from)?;
    reviews::lock_pending(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::conflict("review_decided", "Yêu cầu này đã được xử lý"))?;
    let mut result = None;
    if req.approve {
        let v = versions::transition_in(&mut tx, r.version_id, to, &r.target_suitability, user.id)
            .await?;
        cde_db::audit::append(
            &mut *tx,
            Some(r.project_id),
            user.id,
            "version.transition",
            json!({"from_version": r.version_id, "version_id": v.id, "to": v.state,
                   "revision": v.revision, "suitability": v.suitability, "review_id": r.id}),
        )
        .await?;
        result = Some(v.id);
    }
    let decided = reviews::decide(&mut tx, id, req.approve, &comment, result).await?;
    cde_db::audit::append(
        &mut *tx,
        Some(r.project_id),
        user.id,
        if req.approve {
            "review.approve"
        } else {
            "review.reject"
        },
        json!({"review_id": r.id, "version_id": r.version_id, "comment": comment}),
    )
    .await?;
    tx.commit().await.map_err(cde_db::DbError::from)?;
    let doc = match versions::get(&st.db, r.version_id).await? {
        Some(v) => containers::get(&st.db, v.container_id)
            .await?
            .map(|c| c.name)
            .unwrap_or_default(),
        None => String::new(),
    };
    notifications::push(
        &st.db,
        r.requested_by,
        Some(r.project_id),
        if req.approve {
            "review.approved"
        } else {
            "review.rejected"
        },
        &format!(
            "{doc}: {}",
            if req.approve {
                "đã được duyệt"
            } else {
                "bị từ chối"
            }
        ),
        &format!("/projects/{}?tab=reviews", r.project_id),
    )
    .await?;
    Ok(Json(decided))
}

// ---------- Phiếu chuyển giao ----------

#[derive(Deserialize)]
pub struct TransmittalReq {
    pub subject: String,
    #[serde(default)]
    pub message: String,
    pub version_ids: Vec<Uuid>,
    pub recipient_ids: Vec<Uuid>,
}

#[derive(Serialize)]
pub struct TransmittalDetail {
    #[serde(flatten)]
    pub transmittal: transmittals::Transmittal,
    pub items: Vec<transmittals::Item>,
    pub recipients: Vec<transmittals::Recipient>,
}

pub async fn create_transmittal(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Json(req): Json<TransmittalReq>,
) -> ApiResult<(StatusCode, Json<TransmittalDetail>)> {
    require(&st, &user, project_id, Action::Share).await?;
    let subject = required(&req.subject, 300, "invalid_subject", "tiêu đề")?;
    let message = text(&req.message, 5000, "invalid_message", "Lời nhắn")?;
    if req.version_ids.is_empty() || req.version_ids.len() > 500 {
        return Err(ApiError::invalid(
            "no_documents",
            "Vui lòng chọn hồ sơ cần chuyển giao",
        ));
    }
    if req.recipient_ids.is_empty() || req.recipient_ids.len() > 200 {
        return Err(ApiError::invalid(
            "no_recipients",
            "Vui lòng chọn người nhận",
        ));
    }
    for vid in &req.version_ids {
        let v = versions::get(&st.db, *vid)
            .await?
            .ok_or_else(ApiError::not_found)?;
        let c = containers::get(&st.db, v.container_id)
            .await?
            .ok_or_else(ApiError::not_found)?;
        if c.project_id != project_id || v.status != "ready" {
            return Err(ApiError::not_found());
        }
        if v.state() == DocState::Wip {
            return Err(ApiError::invalid(
                "wip_not_transmittable",
                format!(
                    "{} đang ở trạng thái Đang làm, chưa thể chuyển giao",
                    c.name
                ),
            ));
        }
    }
    for uid in &req.recipient_ids {
        member_or_invalid(&st, project_id, *uid).await?;
    }
    let id = transmittals::create(
        &st.db,
        project_id,
        &subject,
        &message,
        user.id,
        &req.version_ids,
        &req.recipient_ids,
    )
    .await?;
    let t = transmittals::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    for uid in &req.recipient_ids {
        if *uid != user.id {
            notifications::push(
                &st.db,
                *uid,
                Some(project_id),
                "transmittal.received",
                &format!("Phiếu chuyển giao TR-{:04}: {subject}", t.number),
                &format!("/projects/{project_id}?tab=transmittals&id={id}"),
            )
            .await?;
        }
    }
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "transmittal.create",
        json!({"transmittal_id": id, "number": t.number, "subject": subject, "items": req.version_ids.len()}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(detail(&st, t).await?)))
}

async fn detail(st: &AppState, t: transmittals::Transmittal) -> ApiResult<TransmittalDetail> {
    let items = transmittals::items(&st.db, t.id).await?;
    let recipients = transmittals::recipients(&st.db, t.id).await?;
    Ok(TransmittalDetail {
        transmittal: t,
        items,
        recipients,
    })
}

pub async fn list_transmittals(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
) -> ApiResult<Json<Vec<transmittals::Transmittal>>> {
    let role = require(&st, &user, project_id, Action::ViewShared).await?;
    let only = if role_allows(role, Action::Share) {
        None
    } else {
        Some(user.id)
    };
    Ok(Json(transmittals::list(&st.db, project_id, only).await?))
}

async fn load_transmittal(
    st: &AppState,
    user: &CurrentUser,
    id: Uuid,
) -> ApiResult<transmittals::Transmittal> {
    let t = transmittals::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(st, user, t.project_id, Action::ViewShared).await?;
    if !role_allows(role, Action::Share) && t.sender_id != user.id {
        let rs = transmittals::recipients(&st.db, id).await?;
        if !rs.iter().any(|r| r.user_id == user.id) {
            return Err(ApiError::not_found());
        }
    }
    Ok(t)
}

pub async fn get_transmittal(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TransmittalDetail>> {
    let t = load_transmittal(&st, &user, id).await?;
    Ok(Json(detail(&st, t).await?))
}

pub async fn acknowledge_transmittal(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<TransmittalDetail>> {
    let t = load_transmittal(&st, &user, id).await?;
    if !transmittals::acknowledge(&st.db, id, user.id).await? {
        return Err(ApiError::forbidden());
    }
    cde_db::audit::append(
        &st.db,
        Some(t.project_id),
        user.id,
        "transmittal.acknowledge",
        json!({"transmittal_id": id, "number": t.number}),
    )
    .await?;
    notifications::push(
        &st.db,
        t.sender_id,
        Some(t.project_id),
        "transmittal.acknowledged",
        &format!("TR-{:04} đã được xác nhận nhận", t.number),
        &format!("/projects/{}?tab=transmittals&id={id}", t.project_id),
    )
    .await?;
    let t = transmittals::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(detail(&st, t).await?))
}

// ---------- Vấn đề / RFI ----------

const KINDS: &[&str] = &["issue", "rfi"];
const STATUSES: &[&str] = &["open", "in_progress", "resolved", "closed"];
const PRIORITIES: &[&str] = &["low", "normal", "high", "critical"];

fn one_of(v: &str, allowed: &[&str], code: &'static str) -> ApiResult<()> {
    if allowed.contains(&v) {
        Ok(())
    } else {
        Err(ApiError::invalid(
            code,
            format!("Giá trị không hợp lệ: {v}"),
        ))
    }
}

#[derive(Deserialize)]
pub struct IssueReq {
    #[serde(default = "default_kind")]
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_priority")]
    pub priority: String,
    pub assignee_id: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    pub container_id: Option<Uuid>,
    pub version_id: Option<Uuid>,
    pub ifc_guid: Option<String>,
}
fn default_kind() -> String {
    "issue".into()
}
fn default_priority() -> String {
    "normal".into()
}

pub async fn create_issue(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Json(req): Json<IssueReq>,
) -> ApiResult<(StatusCode, Json<issues::Issue>)> {
    require(&st, &user, project_id, Action::Upload).await?;
    one_of(&req.kind, KINDS, "invalid_kind")?;
    one_of(&req.priority, PRIORITIES, "invalid_priority")?;
    let title = required(&req.title, 300, "invalid_title", "tiêu đề")?;
    let description = text(&req.description, 10000, "invalid_description", "Mô tả")?;
    if let Some(a) = req.assignee_id {
        member_or_invalid(&st, project_id, a).await?;
    }
    let mut container_id = req.container_id;
    if let Some(vid) = req.version_id {
        let (v, p, _) = load_visible(&st, &user, vid).await?;
        if p != project_id {
            return Err(ApiError::not_found());
        }
        container_id = Some(v.container_id);
    }
    if let Some(cid) = container_id {
        let c = containers::get(&st.db, cid)
            .await?
            .ok_or_else(ApiError::not_found)?;
        if c.project_id != project_id {
            return Err(ApiError::not_found());
        }
    }
    let guid = match req.ifc_guid.as_deref().map(str::trim) {
        Some(g) if !g.is_empty() => Some(text(g, 64, "invalid_guid", "Mã IFC")?),
        _ => None,
    };
    let i = issues::create(
        &st.db,
        issues::NewIssue {
            project_id,
            kind: &req.kind,
            title: &title,
            description: &description,
            priority: &req.priority,
            assignee_id: req.assignee_id,
            due_date: req.due_date,
            container_id,
            version_id: req.version_id,
            ifc_guid: guid.as_deref(),
            created_by: user.id,
        },
    )
    .await?;
    if let Some(a) = i.assignee_id.filter(|a| *a != user.id) {
        notify_issue(&st, a, &i, "issue.assigned", "Bạn được giao").await?;
    }
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "issue.create",
        json!({"issue_id": i.id, "number": i.number, "title": i.title}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(i)))
}

fn issue_code(i: &issues::Issue) -> String {
    format!(
        "{}-{:04}",
        if i.kind == "rfi" { "RFI" } else { "VĐ" },
        i.number
    )
}

async fn notify_issue(
    st: &AppState,
    to: Uuid,
    i: &issues::Issue,
    kind: &str,
    prefix: &str,
) -> ApiResult<()> {
    notifications::push(
        &st.db,
        to,
        Some(i.project_id),
        kind,
        &format!("{prefix} {}: {}", issue_code(i), i.title),
        &format!("/projects/{}?tab=issues&id={}", i.project_id, i.id),
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
pub struct IssueListQ {
    pub status: Option<String>,
    pub container_id: Option<Uuid>,
}

pub async fn list_issues(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Query(q): Query<IssueListQ>,
) -> ApiResult<Json<Vec<issues::Issue>>> {
    let role = require(&st, &user, project_id, Action::ViewShared).await?;
    let mut list = issues::list(&st.db, project_id, q.status.as_deref(), q.container_id).await?;
    for i in &mut list {
        hide_wip_link(&st, role, i).await?;
    }
    Ok(Json(list))
}

#[derive(Serialize)]
pub struct IssueDetail {
    #[serde(flatten)]
    pub issue: issues::Issue,
    pub comments: Vec<issues::Comment>,
}

async fn load_issue(
    st: &AppState,
    user: &CurrentUser,
    id: Uuid,
) -> ApiResult<(issues::Issue, Role)> {
    let mut i = issues::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(st, user, i.project_id, Action::ViewShared).await?;
    hide_wip_link(st, role, &mut i).await?;
    Ok((i, role))
}

/// Người không được xem bản Đang làm thì không thấy liên kết tới hồ sơ/phiên bản Đang làm.
async fn hide_wip_link(st: &AppState, role: Role, i: &mut issues::Issue) -> ApiResult<()> {
    let Some(cid) = i.container_id else {
        return Ok(());
    };
    if role_allows(role, Action::ViewWip) {
        return Ok(());
    }
    let visible = match i.version_id {
        Some(vid) => versions::get(&st.db, vid)
            .await?
            .is_some_and(|v| v.state() != DocState::Wip),
        None => !versions::list_ready(&st.db, cid, false).await?.is_empty(),
    };
    if !visible {
        i.container_id = None;
        i.document_name = None;
        i.version_id = None;
        i.ifc_guid = None;
    }
    Ok(())
}

pub async fn get_issue(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<IssueDetail>> {
    let (issue, _) = load_issue(&st, &user, id).await?;
    let comments = issues::comments(&st.db, id).await?;
    Ok(Json(IssueDetail { issue, comments }))
}

/// Trường vắng mặt = giữ nguyên; `null` với người phụ trách/hạn = bỏ.
#[derive(Deserialize)]
pub struct IssuePatchReq {
    pub title: Option<String>,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    #[serde(default, with = "double_option")]
    pub assignee_id: Option<Option<Uuid>>,
    #[serde(default, with = "double_option")]
    pub due_date: Option<Option<NaiveDate>>,
}

mod double_option {
    use serde::{Deserialize, Deserializer};
    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
        d: D,
    ) -> Result<Option<Option<T>>, D::Error> {
        Option::<T>::deserialize(d).map(Some)
    }
}

pub async fn update_issue(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<IssuePatchReq>,
) -> ApiResult<Json<issues::Issue>> {
    let (before, role) = load_issue(&st, &user, id).await?;
    let can_edit = role_allows(role, Action::Share)
        || before.created_by == user.id
        || before.assignee_id == Some(user.id);
    if !can_edit {
        return Err(ApiError::forbidden());
    }
    let mut p = issues::IssuePatch::default();
    if let Some(t) = &req.title {
        p.title = Some(required(t, 300, "invalid_title", "tiêu đề")?);
    }
    if let Some(d) = &req.description {
        p.description = Some(text(d, 10000, "invalid_description", "Mô tả")?);
    }
    if let Some(s) = &req.status {
        one_of(s, STATUSES, "invalid_status")?;
        p.status = Some(s.clone());
    }
    if let Some(pr) = &req.priority {
        one_of(pr, PRIORITIES, "invalid_priority")?;
        p.priority = Some(pr.clone());
    }
    if let Some(a) = req.assignee_id {
        if let Some(a) = a {
            member_or_invalid(&st, before.project_id, a).await?;
        }
        p.assignee_id = Some(a);
    }
    p.due_date = req.due_date;
    let i = issues::update(&st.db, id, &p).await?;
    cde_db::audit::append(
        &st.db,
        Some(i.project_id),
        user.id,
        "issue.update",
        json!({"issue_id": i.id, "number": i.number, "status": i.status, "from_status": before.status}),
    )
    .await?;
    if let Some(a) = i
        .assignee_id
        .filter(|a| Some(*a) != before.assignee_id && *a != user.id)
    {
        notify_issue(&st, a, &i, "issue.assigned", "Bạn được giao").await?;
    }
    if i.status != before.status && i.created_by != user.id {
        notify_issue(&st, i.created_by, &i, "issue.status", "Cập nhật trạng thái").await?;
    }
    Ok(Json(i))
}

#[derive(Deserialize)]
pub struct CommentReq {
    pub body: String,
}

pub async fn comment_issue(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CommentReq>,
) -> ApiResult<(StatusCode, Json<IssueDetail>)> {
    let (issue, _) = load_issue(&st, &user, id).await?;
    let body = required(&req.body, 10000, "invalid_comment", "nội dung")?;
    issues::add_comment(&st.db, id, user.id, &body).await?;
    let mut notify: Vec<Uuid> = vec![issue.created_by];
    notify.extend(issue.assignee_id);
    notify.sort();
    notify.dedup();
    for u in notify.into_iter().filter(|u| *u != user.id) {
        notify_issue(&st, u, &issue, "issue.comment", "Bình luận mới ở").await?;
    }
    let (issue, _) = load_issue(&st, &user, id).await?;
    let comments = issues::comments(&st.db, id).await?;
    Ok((StatusCode::CREATED, Json(IssueDetail { issue, comments })))
}

// ---------- Thông báo ----------

#[derive(Serialize)]
pub struct NotificationList {
    pub unread: i64,
    pub items: Vec<notifications::Notification>,
}

pub async fn list_notifications(
    State(st): State<AppState>,
    user: CurrentUser,
) -> ApiResult<Json<NotificationList>> {
    Ok(Json(NotificationList {
        unread: notifications::unread_count(&st.db, user.id).await?,
        items: notifications::list(&st.db, user.id, 50).await?,
    }))
}

pub async fn read_notification(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    notifications::mark_read(&st.db, user.id, Some(id)).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn read_all_notifications(
    State(st): State<AppState>,
    user: CurrentUser,
) -> ApiResult<StatusCode> {
    notifications::mark_read(&st.db, user.id, None).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------- Tìm kiếm và tổng quan ----------

#[derive(Deserialize)]
pub struct SearchQ {
    #[serde(default)]
    pub q: String,
}

pub async fn search(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Query(q): Query<SearchQ>,
) -> ApiResult<Json<Vec<insights::SearchHit>>> {
    let role = require(&st, &user, project_id, Action::ViewShared).await?;
    let term = q.q.trim();
    if term.is_empty() {
        return Ok(Json(vec![]));
    }
    let term: String = term.chars().take(100).collect();
    Ok(Json(
        insights::search(
            &st.db,
            project_id,
            &term,
            role_allows(role, Action::ViewWip),
        )
        .await?,
    ))
}

pub async fn dashboard(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    let role = require(&st, &user, project_id, Action::ViewShared).await?;
    let d = insights::dashboard(
        &st.db,
        project_id,
        user.id,
        role_allows(role, Action::ViewWip),
    )
    .await?;
    let recent = if role_allows(role, Action::Share) {
        cde_db::audit::list(&st.db, project_id, 10).await?
    } else {
        vec![]
    };
    let mut v = serde_json::to_value(d)
        .map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Lỗi máy chủ"))?;
    v["documents_by_state"] = json!(v["documents_by_state"]
        .as_array()
        .map(|a| a
            .iter()
            .map(|p| (p[0].as_str().unwrap_or("").to_string(), p[1].clone()))
            .collect::<serde_json::Map<_, _>>())
        .unwrap_or_default());
    v["recent_activity"] = json!(recent);
    Ok(Json(v))
}
