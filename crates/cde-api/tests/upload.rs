mod common;
use axum::http::{header, StatusCode};
use common::T;
use serde_json::json;
use sqlx::PgPool;

const NAME: &str = "WCS01-WAC-ZZ-02-DR-S-0101";

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn rejects_bad_document_name_with_field(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let r = t
        .post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": "WCS01-WAC-ZZ-02-DR-S-12", "original_filename": "a.pdf", "size_bytes": 3}), &admin)
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(r.body["field"], "number");
    let r = t
        .post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": "Bản vẽ tầng 2", "original_filename": "a.pdf", "size_bytes": 3}), &admin)
        .await;
    assert_eq!(r.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(r.body["message"].as_str().unwrap().contains("không dấu"));
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn interrupted_upload_leaves_no_version(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let b = t
        .post(
            &format!("/api/projects/{pid}/uploads"),
            json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.pdf", "size_bytes": 3}),
            &admin,
        )
        .await;
    let cid = b.body["container_id"].as_str().unwrap();
    let vid = b.body["version_id"].as_str().unwrap();
    assert_eq!(
        t.get(&format!("/api/containers/{cid}/versions"), &admin)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );
    // complete khi file chưa lên kho
    let c = t
        .post(&format!("/api/versions/{vid}/complete"), json!({}), &admin)
        .await;
    assert_eq!(
        (c.status, c.body["code"].as_str()),
        (StatusCode::CONFLICT, Some("upload_missing"))
    );
    assert_eq!(
        t.get(&format!("/api/folders/{fid}/containers"), &admin)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn sequential_uploads_and_vietnamese_download(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let v1 = t
        .upload(
            &admin,
            &pid,
            &fid,
            NAME,
            "Bản vẽ kết cấu tầng 2.pdf",
            b"abc",
        )
        .await;
    assert_eq!(v1["revision"], "P01.01");
    assert_eq!(
        v1["sha256"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let v2 = t
        .upload(
            &admin,
            &pid,
            &fid,
            NAME,
            "Bản vẽ kết cấu tầng 2.pdf",
            b"abcd",
        )
        .await;
    assert_eq!(v2["revision"], "P01.02");
    let d = t
        .get(
            &format!("/api/versions/{}/download", v1["id"].as_str().unwrap()),
            &admin,
        )
        .await;
    assert_eq!(d.status, StatusCode::FOUND);
    let loc = d.headers.get(header::LOCATION).unwrap().to_str().unwrap();
    assert!(loc.contains("B%25E1%25BA%25A3n"), "{loc}"); // tên có dấu được mã hóa trong Content-Disposition
    let list = t
        .get(&format!("/api/folders/{fid}/containers"), &admin)
        .await;
    assert_eq!(list.body[0]["revision"], "P01.02");
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn viewer_cannot_see_wip(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (vcookie, vid) = t.user("v@x.vn", "Khách", Some(&admin)).await;
    let (pid, fid) = t.project(&admin).await;
    t.put(
        &format!("/api/projects/{pid}/members/{vid}"),
        json!({"role": "viewer"}),
        &admin,
    )
    .await;
    let v = t.upload(&admin, &pid, &fid, NAME, "a.pdf", b"abc").await;
    let id = v["id"].as_str().unwrap();
    assert_eq!(
        t.get(&format!("/api/versions/{id}/download"), &vcookie)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.get(&format!("/api/folders/{fid}/containers"), &vcookie)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );
    let r = t
        .post(
            &format!("/api/projects/{pid}/uploads"),
            json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.pdf", "size_bytes": 3}),
            &vcookie,
        )
        .await;
    assert_eq!(r.status, StatusCode::FORBIDDEN);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn name_must_use_this_projects_code(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let r = t
        .post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": "ABC01-WAC-ZZ-02-DR-S-0101", "original_filename": "a.pdf", "size_bytes": 3}), &admin)
        .await;
    assert_eq!(
        (r.status, r.body["field"].as_str()),
        (StatusCode::UNPROCESSABLE_ENTITY, Some("project"))
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn too_large_is_rejected_before_upload(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let r = t
        .post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.ifc", "size_bytes": 3_000_000_000u64}), &admin)
        .await;
    assert_eq!(r.status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn upload_link_cannot_overwrite_a_saved_version(db: PgPool) {
    let t = T::new(db.clone());
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let b = t.post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.pdf", "size_bytes": 3}), &admin).await;
    let vid = b.body["version_id"].as_str().unwrap();
    let staging = b.body["upload_url"]
        .as_str()
        .unwrap()
        .strip_prefix("memory://store/")
        .unwrap()
        .split('?')
        .next()
        .unwrap()
        .to_string();
    t.store.put(&staging, b"abc".to_vec());
    assert_eq!(
        t.post(&format!("/api/versions/{vid}/complete"), json!({}), &admin)
            .await
            .status,
        StatusCode::OK
    );
    // dùng lại đường dẫn tải lên sau khi đã lưu
    t.store.put(&staging, b"evil".to_vec());
    let key: String = sqlx::query_scalar("SELECT object_key FROM versions WHERE id = $1::uuid")
        .bind(vid)
        .fetch_one(&db)
        .await
        .unwrap();
    assert_ne!(key, staging);
    use cde_storage::ObjectStore;
    assert_eq!(
        t.store.sha256(&key).await.unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn abandoned_upload_does_not_lock_name_to_folder(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let other = t
        .post(
            &format!("/api/projects/{pid}/folders"),
            json!({"name": "Kiến trúc"}),
            &admin,
        )
        .await;
    let other = other.body["id"].as_str().unwrap().to_string();
    // bỏ dở ở thư mục đầu
    t.post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.pdf", "size_bytes": 3}), &admin).await;
    let v = t.upload(&admin, &pid, &other, NAME, "a.pdf", b"abc").await;
    assert_eq!(v["revision"], "P01.01");
    // sau khi đã có phiên bản thì tên gắn với thư mục đó
    let r = t.post(&format!("/api/projects/{pid}/uploads"), json!({"folder_id": fid, "document_name": NAME, "original_filename": "a.pdf", "size_bytes": 3}), &admin).await;
    assert_eq!(r.status, StatusCode::CONFLICT);
}
