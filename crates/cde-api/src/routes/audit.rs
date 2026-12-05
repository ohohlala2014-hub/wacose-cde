use axum::extract::{Path, Query, State};
use axum::Json;
use cde_db::audit::{self, AuditEntry};
use cde_domain::Action;
use serde::Deserialize;
use uuid::Uuid;

use crate::auth::CurrentUser;
use crate::authz::require;
use crate::error::ApiResult;
use crate::AppState;

#[derive(Deserialize)]
pub struct Q {
    pub limit: Option<i64>,
}

/// Nhật ký thao tác của dự án; dành cho Admin và Lead.
pub async fn list(
    State(st): State<AppState>,
    user: CurrentUser,
    Path(id): Path<Uuid>,
    Query(q): Query<Q>,
) -> ApiResult<Json<Vec<AuditEntry>>> {
    require(&st, &user, id, Action::Share).await?;
    Ok(Json(audit::list(&st.db, id, q.limit.unwrap_or(100)).await?))
}
