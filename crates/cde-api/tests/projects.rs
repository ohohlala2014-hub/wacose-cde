mod common;
use axum::http::StatusCode;
use common::T;
use serde_json::json;
use sqlx::PgPool;

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn projects_members_folders(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (bcookie, bid) = t.user("b@x.vn", "Bình", Some(&admin)).await;
    let (pid, fid) = t.project(&admin).await;

    let p = t.get(&format!("/api/projects/{pid}"), &admin).await;
    assert_eq!(
        (p.body["name"].as_str(), p.body["my_role"].as_str()),
        (Some("Tòa nhà văn phòng"), Some("admin"))
    );

    // người ngoài dự án
    assert_eq!(
        t.get(&format!("/api/projects/{pid}/folders"), &bcookie)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        t.get("/api/projects", &bcookie)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );

    t.put(
        &format!("/api/projects/{pid}/members/{bid}"),
        json!({"role": "member"}),
        &admin,
    )
    .await;
    // Member không được đổi thành viên, không được tạo thư mục
    assert_eq!(
        t.put(
            &format!("/api/projects/{pid}/members/{bid}"),
            json!({"role": "admin"}),
            &bcookie
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        t.post(
            &format!("/api/projects/{pid}/folders"),
            json!({"name": "X"}),
            &bcookie
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    let sub = t
        .post(
            &format!("/api/projects/{pid}/folders"),
            json!({"name": "Móng", "parent_id": fid}),
            &admin,
        )
        .await;
    assert_eq!(sub.status, StatusCode::CREATED);
    assert_eq!(
        t.get(&format!("/api/projects/{pid}/folders"), &bcookie)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        2
    );
    // trùng tên
    assert_eq!(
        t.post(
            &format!("/api/projects/{pid}/folders"),
            json!({"name": "Kết cấu"}),
            &admin
        )
        .await
        .status,
        StatusCode::CONFLICT
    );

    let audit = t.get(&format!("/api/projects/{pid}/audit"), &admin).await;
    let actions: Vec<&str> = audit
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["action"].as_str().unwrap())
        .collect();
    assert_eq!(
        actions,
        vec![
            "folder.create",
            "member.set",
            "folder.create",
            "project.create"
        ]
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn invalid_project_code(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let r = t
        .post(
            "/api/projects",
            json!({"code": "Dự án", "name": "X"}),
            &admin,
        )
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn admin_cannot_remove_self(db: PgPool) {
    let t = T::new(db);
    let (admin, aid) = t.user("an@wacose.vn", "An", None).await;
    let (pid, _) = t.project(&admin).await;
    assert_eq!(
        t.put(
            &format!("/api/projects/{pid}/members/{aid}"),
            json!({"role": null}),
            &admin
        )
        .await
        .status,
        StatusCode::CONFLICT
    );
}
