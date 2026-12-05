use cde_domain::{role_allows, Action, Role};
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

/// Kiểm tra quyền trong dự án. Vai trò được tra mỗi yêu cầu, nên người vừa bị gỡ
/// khỏi dự án bị từ chối ngay cả khi token còn hạn.
pub async fn require(
    state: &AppState,
    user: &CurrentUser,
    project_id: Uuid,
    action: Action,
) -> ApiResult<Role> {
    let role = cde_db::projects::member_role(&state.db, project_id, user.id)
        .await?
        .ok_or_else(ApiError::forbidden)?;
    if role_allows(role, action) {
        Ok(role)
    } else {
        Err(ApiError::forbidden())
    }
}

pub async fn require_system_admin(state: &AppState, user: &CurrentUser) -> ApiResult<()> {
    match cde_db::users::get(&state.db, user.id).await? {
        Some(u) if u.is_admin => Ok(()),
        _ => Err(ApiError::forbidden()),
    }
}
