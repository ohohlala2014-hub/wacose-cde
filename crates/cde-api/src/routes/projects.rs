use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use cde_db::projects::{self, Member, Project};
use cde_domain::{Action, NamingScheme, Role};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::authz::require;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct CreateReq {
    pub code: String,
    pub name: String,
}

pub async fn create(
    State(st): State<AppState>,
    user: CurrentUser,
    Json(req): Json<CreateReq>,
) -> ApiResult<(StatusCode, Json<Project>)> {
    let code = req.code.trim().to_uppercase();
    let mut scheme = NamingScheme::iso19650_default();
    if !regex_like_code(&code) {
        return Err(ApiError::invalid(
            "invalid_code",
            "Mã dự án gồm 3 đến 6 chữ in hoa không dấu hoặc số",
        ));
    }
    if req.name.trim().is_empty() {
        return Err(ApiError::invalid("invalid_name", "Vui lòng nhập tên dự án"));
    }
    // Trường "dự án" trong tên hồ sơ phải đúng mã của dự án này.
    scheme.fields[0].allowed = Some(vec![code.clone()]);
    let p = projects::create(&st.db, &code, &req.name, &scheme, user.id).await?;
    cde_db::audit::append(
        &st.db,
        Some(p.id),
        user.id,
        "project.create",
        json!({"code": p.code, "name": p.name}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(p)))
}

fn regex_like_code(c: &str) -> bool {
    (3..=6).contains(&c.len())
        && c.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

#[derive(Serialize)]
pub struct ProjectWithRole {
    #[serde(flatten)]
    pub project: Project,
    pub my_role: Role,
}

pub async fn list(State(st): State<AppState>, user: CurrentUser) -> ApiResult<Json<Vec<Project>>> {
    Ok(Json(projects::list_for_user(&st.db, user.id).await?))
}

pub async fn get(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ProjectWithRole>> {
    let role = require(&st, &user, id, Action::ViewShared).await?;
    let project = projects::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(Json(ProjectWithRole {
        project,
        my_role: role,
    }))
}

pub async fn members(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<Member>>> {
    require(&st, &user, id, Action::ViewShared).await?;
    Ok(Json(projects::members(&st.db, id).await?))
}

#[derive(Deserialize)]
pub struct SetMemberReq {
    /// `null` gỡ khỏi dự án.
    pub role: Option<Role>,
}

pub async fn set_member(
    State(st): State<AppState>,
    user: CurrentUser,
    Path((id, user_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<SetMemberReq>,
) -> ApiResult<StatusCode> {
    require(&st, &user, id, Action::ManageMembers).await?;
    cde_db::users::get(&st.db, user_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if user_id == user.id && req.role != Some(Role::Admin) {
        return Err(ApiError::conflict(
            "self_demote",
            "Không thể tự hạ quyền hoặc tự rời khỏi dự án",
        ));
    }
    projects::set_member(&st.db, id, user_id, req.role).await?;
    cde_db::audit::append(
        &st.db,
        Some(id),
        user.id,
        "member.set",
        json!({"user_id": user_id, "role": req.role}),
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
