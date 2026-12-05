mod common;
use axum::http::{header, Method, StatusCode};
use common::T;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn login_flow(db: PgPool) {
    let t = T::new(db);
    let (cookie, _) = t.user("an@wacose.vn", "Nguyễn Văn An", None).await;
    let bad = t
        .call(
            Method::POST,
            "/api/auth/login",
            Some(json!({"email": "an@wacose.vn", "password": "sai"})),
            None,
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNAUTHORIZED);
    assert_eq!(bad.body["code"], "bad_credentials");
    let r = t
        .call(
            Method::POST,
            "/api/auth/login",
            Some(json!({"email": "AN@wacose.vn", "password": "matkhau123"})),
            None,
        )
        .await;
    let set = r.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
    assert!(set.contains("HttpOnly"));
    let me = t.get("/api/me", &cookie).await;
    assert_eq!(me.body["display_name"], "Nguyễn Văn An");
    assert!(me.body.get("password_hash").is_none());
    assert_eq!(
        t.call(Method::GET, "/api/me", None, None).await.status,
        StatusCode::UNAUTHORIZED
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn only_admin_creates_accounts_after_first(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let anon = t
        .call(
            Method::POST,
            "/api/auth/register",
            Some(json!({"email": "b@x.vn", "display_name": "B", "password": "matkhau123"})),
            None,
        )
        .await;
    assert_eq!(anon.status, StatusCode::UNAUTHORIZED);
    let (bcookie, _) = t.user("b@x.vn", "Bình", Some(&admin)).await;
    let byb = t
        .call(
            Method::POST,
            "/api/auth/register",
            Some(json!({"email": "c@x.vn", "display_name": "C", "password": "matkhau123"})),
            Some(&bcookie),
        )
        .await;
    assert_eq!(byb.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn removed_member_is_rejected_immediately(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (bcookie, bid) = t.user("b@x.vn", "Bình", Some(&admin)).await;
    let (pid, _) = t.project(&admin).await;
    assert_eq!(
        t.put(
            &format!("/api/projects/{pid}/members/{bid}"),
            json!({"role": "member"}),
            &admin
        )
        .await
        .status,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        t.get(&format!("/api/projects/{pid}/folders"), &bcookie)
            .await
            .status,
        StatusCode::OK
    );
    t.put(
        &format!("/api/projects/{pid}/members/{bid}"),
        json!({"role": null}),
        &admin,
    )
    .await;
    assert_eq!(
        t.get(&format!("/api/projects/{pid}/folders"), &bcookie)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn user_directory_is_for_admins(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (bcookie, _) = t.user("b@x.vn", "Bình", Some(&admin)).await;
    assert_eq!(t.get("/api/users", &admin).await.status, StatusCode::OK);
    assert_eq!(
        t.get("/api/users", &bcookie).await.status,
        StatusCode::FORBIDDEN
    );
}
