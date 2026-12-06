use std::sync::Arc;

use axum::routing::{get, post, put};
use axum::Router;
use cde_storage::ObjectStore;
use sqlx::PgPool;
use tower_http::trace::TraceLayer;

use crate::routes;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub store: Arc<dyn ObjectStore>,
    pub jwt_secret: Arc<[u8]>,
    pub secure_cookies: bool,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/auth/register", post(routes::auth::register))
        .route("/api/auth/login", post(routes::auth::login))
        .route("/api/auth/logout", post(routes::auth::logout))
        .route("/api/me", get(routes::auth::me))
        .route("/api/users", get(routes::auth::list_users))
        .route(
            "/api/projects",
            get(routes::projects::list).post(routes::projects::create),
        )
        .route("/api/projects/{id}", get(routes::projects::get))
        .route("/api/projects/{id}/members", get(routes::projects::members))
        .route(
            "/api/projects/{id}/members/{user_id}",
            put(routes::projects::set_member),
        )
        .route(
            "/api/projects/{id}/folders",
            get(routes::folders::list).post(routes::folders::create),
        )
        .route(
            "/api/projects/{id}/uploads",
            post(routes::versions::begin_upload),
        )
        .route("/api/projects/{id}/audit", get(routes::audit::list))
        .route(
            "/api/folders/{id}/containers",
            get(routes::folders::containers),
        )
        .route("/api/containers/{id}/versions", get(routes::versions::list))
        .route(
            "/api/versions/{id}/complete",
            post(routes::versions::complete),
        )
        .route(
            "/api/versions/{id}/download",
            get(routes::versions::download),
        )
        .route(
            "/api/versions/{id}/transition",
            post(routes::versions::transition),
        )
        .route("/api/versions/{id}/view", get(routes::versions::view))
        .route(
            "/api/versions/{id}/reviews",
            post(routes::collab::request_review),
        )
        .route(
            "/api/projects/{id}/reviews",
            get(routes::collab::list_reviews),
        )
        .route(
            "/api/reviews/{id}/decide",
            post(routes::collab::decide_review),
        )
        .route(
            "/api/projects/{id}/transmittals",
            get(routes::collab::list_transmittals).post(routes::collab::create_transmittal),
        )
        .route(
            "/api/transmittals/{id}",
            get(routes::collab::get_transmittal),
        )
        .route(
            "/api/transmittals/{id}/acknowledge",
            post(routes::collab::acknowledge_transmittal),
        )
        .route(
            "/api/projects/{id}/issues",
            get(routes::collab::list_issues).post(routes::collab::create_issue),
        )
        .route(
            "/api/issues/{id}",
            get(routes::collab::get_issue).patch(routes::collab::update_issue),
        )
        .route(
            "/api/issues/{id}/comments",
            post(routes::collab::comment_issue),
        )
        .route(
            "/api/notifications",
            get(routes::collab::list_notifications),
        )
        .route(
            "/api/notifications/read-all",
            post(routes::collab::read_all_notifications),
        )
        .route(
            "/api/notifications/{id}/read",
            post(routes::collab::read_notification),
        )
        .route("/api/projects/{id}/search", get(routes::collab::search))
        .route(
            "/api/projects/{id}/dashboard",
            get(routes::collab::dashboard),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}
