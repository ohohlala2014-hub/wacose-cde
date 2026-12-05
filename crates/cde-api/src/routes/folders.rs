use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use cde_db::containers::{self, ContainerSummary};
use cde_db::folders::{self, Folder};
use cde_domain::{role_allows, Action};
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::authz::require;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

pub async fn list(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Vec<Folder>>> {
    require(&st, &user, id, Action::ViewShared).await?;
    Ok(Json(folders::tree(&st.db, id).await?))
}

#[derive(Deserialize)]
pub struct CreateReq {
    pub parent_id: Option<Uuid>,
    pub name: String,
}

pub async fn create(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateReq>,
) -> ApiResult<(StatusCode, Json<Folder>)> {
    require(&st, &user, id, Action::Share).await?;
    let name = req.name.trim();
    if name.is_empty() || name.contains('/') {
        return Err(ApiError::invalid(
            "invalid_folder_name",
            "Tên thư mục không hợp lệ",
        ));
    }
    if let Some(parent) = req.parent_id {
        let p = folders::get(&st.db, parent)
            .await?
            .ok_or_else(ApiError::not_found)?;
        if p.project_id != id {
            return Err(ApiError::not_found());
        }
    }
    let f = folders::create(&st.db, id, req.parent_id, name).await?;
    cde_db::audit::append(
        &st.db,
        Some(id),
        user.id,
        "folder.create",
        json!({"folder_id": f.id, "name": f.name}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(f)))
}

pub async fn containers(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(folder_id): Path<Uuid>,
) -> ApiResult<Json<Vec<ContainerSummary>>> {
    let f = folders::get(&st.db, folder_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(&st, &user, f.project_id, Action::ViewShared).await?;
    Ok(Json(
        containers::list_in_folder(&st.db, folder_id, role_allows(role, Action::ViewWip)).await?,
    ))
}
