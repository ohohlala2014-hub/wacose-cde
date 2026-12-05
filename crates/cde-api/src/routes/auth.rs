use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::extract::CookieJar;
use cde_db::users::{self, User};
use serde::Deserialize;

use crate::auth::{
    dummy_verify, hash_password, issue_token, verify_password, CurrentUser, COOKIE, SESSION_HOURS,
};
use crate::authz::require_system_admin;
use crate::error::{ApiError, ApiResult};
use crate::AppState;

#[derive(Deserialize)]
pub struct RegisterReq {
    pub email: String,
    pub display_name: String,
    pub password: String,
}

/// Tài khoản đầu tiên tự đăng ký và là quản trị hệ thống; sau đó chỉ quản trị hệ thống tạo tài khoản.
pub async fn register(
    State(st): State<AppState>,
    user: Option<CurrentUser>,
    Json(req): Json<RegisterReq>,
) -> ApiResult<(StatusCode, Json<User>)> {
    let first = users::count(&st.db).await? == 0;
    if !first {
        let user = user.ok_or_else(ApiError::unauthorized)?;
        require_system_admin(&st, &user).await?;
    }
    if !req.email.contains('@') {
        return Err(ApiError::invalid("invalid_email", "Email không hợp lệ"));
    }
    if req.password.chars().count() < 8 {
        return Err(ApiError::invalid(
            "weak_password",
            "Mật khẩu cần ít nhất 8 ký tự",
        ));
    }
    if req.display_name.trim().is_empty() {
        return Err(ApiError::invalid("invalid_name", "Vui lòng nhập họ tên"));
    }
    let u = users::create(
        &st.db,
        &req.email,
        &req.display_name,
        &hash_password(&req.password),
        first,
    )
    .await?;
    Ok((StatusCode::CREATED, Json(u)))
}

#[derive(Deserialize)]
pub struct LoginReq {
    pub email: String,
    pub password: String,
}

pub async fn login(
    State(st): State<AppState>,
    jar: CookieJar,
    Json(req): Json<LoginReq>,
) -> ApiResult<(CookieJar, Json<User>)> {
    let u = users::find_by_email(&st.db, &req.email).await?;
    if u.is_none() {
        dummy_verify(&req.password);
    }
    let u = match u {
        Some(u) if verify_password(&req.password, &u.password_hash) => u,
        _ => {
            return Err(ApiError::new(
                StatusCode::UNAUTHORIZED,
                "bad_credentials",
                "Email hoặc mật khẩu không đúng",
            ))
        }
    };
    let cookie = Cookie::build((COOKIE, issue_token(&st.jwt_secret, u.id)))
        .http_only(true)
        .secure(st.secure_cookies)
        .same_site(SameSite::Lax)
        .path("/")
        .max_age(time_hours(SESSION_HOURS))
        .build();
    Ok((jar.add(cookie), Json(u)))
}

fn time_hours(h: i64) -> time::Duration {
    time::Duration::hours(h)
}

pub async fn logout(jar: CookieJar) -> (CookieJar, StatusCode) {
    (
        jar.remove(Cookie::build(COOKIE).path("/")),
        StatusCode::NO_CONTENT,
    )
}

pub async fn me(State(st): State<AppState>, user: CurrentUser) -> ApiResult<Json<User>> {
    Ok(Json(
        users::get(&st.db, user.id)
            .await?
            .ok_or_else(ApiError::unauthorized)?,
    ))
}

/// Danh sách người dùng để thêm vào dự án.
pub async fn list_users(
    State(st): State<AppState>,
    user: CurrentUser,
) -> ApiResult<Json<Vec<User>>> {
    // Chỉ quản trị hệ thống hoặc quản trị một dự án được xem danh bạ người dùng.
    let me = users::get(&st.db, user.id)
        .await?
        .ok_or_else(ApiError::unauthorized)?;
    if !me.is_admin && !cde_db::projects::is_admin_anywhere(&st.db, user.id).await? {
        return Err(ApiError::forbidden());
    }
    Ok(Json(users::list(&st.db).await?))
}
