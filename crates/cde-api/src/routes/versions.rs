use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use cde_db::versions::{self, NewUpload, Version};
use cde_db::{containers, folders, projects};
use cde_domain::{role_allows, Action, Role, State as DocState};
use cde_storage::{staging_key, version_key, DEFAULT_TTL};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::authz::require;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// Giới hạn kích thước file cho giai đoạn 1 (giả định 2 GB).
pub const MAX_UPLOAD_BYTES: u64 = 2 * 1024 * 1024 * 1024;

#[derive(Deserialize)]
pub struct BeginReq {
    pub folder_id: Uuid,
    pub document_name: String,
    pub original_filename: String,
    /// Tiêu đề dễ đọc của hồ sơ (không bắt buộc).
    #[serde(default)]
    pub document_title: String,
    /// Kích thước file (byte); được ký vào đường dẫn tải lên.
    pub size_bytes: u64,
}

#[derive(Serialize)]
pub struct BeginResp {
    pub version_id: Uuid,
    pub container_id: Uuid,
    pub upload_url: String,
}

pub async fn begin_upload(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(project_id): Path<Uuid>,
    Json(req): Json<BeginReq>,
) -> ApiResult<(StatusCode, Json<BeginResp>)> {
    require(&st, &user, project_id, Action::Upload).await?;
    let project = projects::get(&st.db, project_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let folder = folders::get(&st.db, req.folder_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if folder.project_id != project_id {
        return Err(ApiError::not_found());
    }
    let filename = req.original_filename.trim();
    if filename.is_empty() || filename.len() > 255 {
        return Err(ApiError::invalid(
            "invalid_filename",
            "Tên file gốc không hợp lệ",
        ));
    }
    if req.size_bytes == 0 {
        return Err(ApiError::invalid("empty_file", "File rỗng"));
    }
    if req.size_bytes > MAX_UPLOAD_BYTES {
        return Err(too_large());
    }
    let name = project.naming.0.parse(&req.document_name)?;
    let container = containers::get_or_create(&st.db, project_id, folder.id, &name).await?;
    // Hồ sơ chưa có phiên bản nào hoàn tất (lần tải trước bị bỏ dở) thì chuyển sang thư mục mới.
    let container = if container.folder_id != folder.id {
        containers::move_if_empty(&st.db, container.id, folder.id).await?
    } else {
        container
    };
    if container.folder_id != folder.id {
        return Err(ApiError::conflict(
            "name_in_other_folder",
            "Hồ sơ cùng tên đã có ở thư mục khác trong dự án",
        ));
    }
    if req.document_title.chars().count() > 300 {
        return Err(ApiError::invalid(
            "invalid_title",
            "Tiêu đề quá dài (tối đa 300 ký tự)",
        ));
    }
    let id = Uuid::new_v4();
    let key = version_key(project_id, container.id, id);
    versions::begin(
        &st.db,
        NewUpload {
            id,
            container_id: container.id,
            object_key: &key,
            original_filename: filename,
            created_by: user.id,
            title: req.document_title.trim(),
        },
    )
    .await?;
    let url = st
        .store
        .presign_put(&staging_key(id), DEFAULT_TTL, req.size_bytes)
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(BeginResp {
            version_id: id,
            container_id: container.id,
            upload_url: url.to_string(),
        }),
    ))
}

fn too_large() -> ApiError {
    ApiError::new(
        StatusCode::PAYLOAD_TOO_LARGE,
        "too_large",
        "File vượt quá 2 GB",
    )
}

/// Phiên bản kèm dự án của nó, sau khi kiểm tra quyền xem.
pub(crate) async fn load_visible(
    st: &AppState,
    user: &CurrentUser,
    id: Uuid,
) -> ApiResult<(Version, Uuid, Role)> {
    let v = versions::get(&st.db, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let c = containers::get(&st.db, v.container_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(st, user, c.project_id, Action::ViewShared).await?;
    if v.state() == DocState::Wip && !role_allows(role, Action::ViewWip) {
        return Err(ApiError::not_found());
    }
    Ok((v, c.project_id, role))
}

pub async fn complete(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<Version>> {
    let (v, project_id, _) = load_visible(&st, &user, id).await?;
    require(&st, &user, project_id, Action::Upload).await?;
    if v.created_by != user.id {
        return Err(ApiError::forbidden());
    }
    if v.status == "ready" {
        return Ok(Json(v));
    }
    // File nằm ở khu tạm; chép sang khóa của phiên bản (khóa này không bao giờ có đường dẫn ghi)
    // rồi xóa bản tạm. Nếu lần gọi trước đã chép xong thì dùng luôn bản đã chép.
    let staging = staging_key(v.id);
    let meta = match st.store.head(&v.object_key).await? {
        Some(m) => m,
        None => {
            let m = st.store.head(&staging).await?.ok_or_else(|| {
                ApiError::conflict(
                    "upload_missing",
                    "File chưa được tải lên kho, vui lòng tải lại",
                )
            })?;
            if m.size > MAX_UPLOAD_BYTES {
                st.store.delete(&staging).await?;
                return Err(too_large());
            }
            st.store.copy(&staging, &v.object_key).await?;
            m
        }
    };
    st.store.delete(&staging).await?;
    let sha = st.store.sha256(&v.object_key).await?;
    let v = versions::mark_ready(&st.db, id, &sha, meta.size as i64).await?;
    containers::set_title(&st.db, v.container_id, &v.title).await?;
    // Có phiên bản mới: yêu cầu duyệt cho phiên bản cũ không còn ý nghĩa.
    cde_db::reviews::supersede_for_container(&st.db, v.container_id).await?;
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "version.upload",
        json!({"version_id": v.id, "container_id": v.container_id, "revision": v.revision, "filename": v.original_filename}),
    )
    .await?;
    Ok(Json(v))
}

pub async fn list(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(container_id): Path<Uuid>,
) -> ApiResult<Json<Vec<Version>>> {
    let c = containers::get(&st.db, container_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let role = require(&st, &user, c.project_id, Action::ViewShared).await?;
    Ok(Json(
        versions::list_ready(&st.db, container_id, role_allows(role, Action::ViewWip)).await?,
    ))
}

pub async fn download(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Response> {
    let (v, project_id, _) = load_visible(&st, &user, id).await?;
    if v.status != "ready" {
        return Err(ApiError::not_found());
    }
    let url = st
        .store
        .presign_get(&v.object_key, &v.original_filename, DEFAULT_TTL)
        .await?;
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "version.download",
        json!({"version_id": v.id}),
    )
    .await?;
    Ok((StatusCode::FOUND, [(header::LOCATION, url.to_string())]).into_response())
}

#[derive(Deserialize)]
pub struct TransitionReq {
    pub to: DocState,
    #[serde(default)]
    pub suitability: String,
}

pub async fn transition(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Json(req): Json<TransitionReq>,
) -> ApiResult<(StatusCode, Json<Version>)> {
    let (from, project_id, _) = load_visible(&st, &user, id).await?;
    let action = match req.to {
        DocState::Wip | DocState::Shared => Action::Share,
        DocState::Published => Action::Publish,
        DocState::Archived => Action::Archive,
    };
    require(&st, &user, project_id, action).await?;
    let v = versions::transition(&st.db, id, req.to, req.suitability.trim(), user.id).await?;
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "version.transition",
        json!({"from_version": from.id, "version_id": v.id, "from": from.state, "to": v.state,
               "revision": v.revision, "suitability": v.suitability}),
    )
    .await?;
    Ok((StatusCode::CREATED, Json(v)))
}

#[derive(Serialize)]
pub struct ViewResp {
    pub url: String,
    /// pdf | ifc | image | text | other
    pub kind: &'static str,
    pub filename: String,
}

/// Loại hiển thị và kiểu nội dung theo đuôi file.
pub fn view_kind(filename: &str) -> (&'static str, &'static str) {
    let ext = filename
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "pdf" => ("pdf", "application/pdf"),
        "ifc" => ("ifc", "application/octet-stream"),
        "png" => ("image", "image/png"),
        "jpg" | "jpeg" => ("image", "image/jpeg"),
        "gif" => ("image", "image/gif"),
        "webp" => ("image", "image/webp"),
        "txt" | "csv" => ("text", "text/plain; charset=utf-8"),
        _ => ("other", "application/octet-stream"),
    }
}

/// Đường dẫn xem trực tuyến (PDF, ảnh, IFC) — mở ngay trên trình duyệt thay vì tải về.
pub async fn view(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ViewResp>> {
    let (v, project_id, _) = load_visible(&st, &user, id).await?;
    if v.status != "ready" {
        return Err(ApiError::not_found());
    }
    let (kind, ct) = view_kind(&v.original_filename);
    let url = st
        .store
        .presign_view(&v.object_key, ct, DEFAULT_TTL)
        .await?;
    cde_db::audit::append(
        &st.db,
        Some(project_id),
        user.id,
        "version.view",
        json!({"version_id": v.id}),
    )
    .await?;
    Ok(Json(ViewResp {
        url: url.to_string(),
        kind,
        filename: v.original_filename,
    }))
}
