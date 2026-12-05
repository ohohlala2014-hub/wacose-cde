mod common;
use axum::http::StatusCode;
use common::T;
use serde_json::json;
use sqlx::PgPool;

const NAME: &str = "WCS01-WAC-ZZ-02-DR-S-0101";

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn share_publish_archive(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (lead, lid) = t.user("l@x.vn", "Chủ trì", Some(&admin)).await;
    let (member, mid) = t.user("m@x.vn", "Kỹ sư", Some(&admin)).await;
    let (pid, fid) = t.project(&admin).await;
    t.put(
        &format!("/api/projects/{pid}/members/{lid}"),
        json!({"role": "lead"}),
        &admin,
    )
    .await;
    t.put(
        &format!("/api/projects/{pid}/members/{mid}"),
        json!({"role": "member"}),
        &admin,
    )
    .await;

    let v = t.upload(&member, &pid, &fid, NAME, "a.pdf", b"abc").await;
    let v1 = v["id"].as_str().unwrap();
    // Member không được chia sẻ
    assert_eq!(
        t.post(
            &format!("/api/versions/{v1}/transition"),
            json!({"to": "shared", "suitability": "S2"}),
            &member
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    // WIP thẳng lên Published bị chặn
    let bad = t
        .post(
            &format!("/api/versions/{v1}/transition"),
            json!({"to": "published", "suitability": "A1"}),
            &lead,
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    let s = t
        .post(
            &format!("/api/versions/{v1}/transition"),
            json!({"to": "shared", "suitability": "S2"}),
            &lead,
        )
        .await;
    assert_eq!(
        (s.status, s.body["revision"].as_str()),
        (StatusCode::CREATED, Some("P02.01"))
    );
    let sid = s.body["id"].as_str().unwrap();
    // mã mục đích sai
    let bad = t
        .post(
            &format!("/api/versions/{sid}/transition"),
            json!({"to": "published", "suitability": "S4"}),
            &lead,
        )
        .await;
    assert_eq!(bad.body["code"], "invalid_suitability");
    // chuyển trên phiên bản cũ
    let old = t
        .post(
            &format!("/api/versions/{v1}/transition"),
            json!({"to": "shared", "suitability": "S2"}),
            &lead,
        )
        .await;
    assert_eq!(old.status, StatusCode::CONFLICT);

    let p = t
        .post(
            &format!("/api/versions/{sid}/transition"),
            json!({"to": "published", "suitability": "A1"}),
            &lead,
        )
        .await;
    assert_eq!(p.body["revision"], "C01");
    let a = t
        .post(
            &format!(
                "/api/versions/{}/transition",
                p.body["id"].as_str().unwrap()
            ),
            json!({"to": "archived"}),
            &lead,
        )
        .await;
    assert_eq!(
        (a.body["state"].as_str(), a.body["suitability"].as_str()),
        (Some("archived"), Some("A1"))
    );

    // phiên bản cũ giữ nguyên
    let cid = v["container_id"].as_str().unwrap();
    let versions = t
        .get(&format!("/api/containers/{cid}/versions"), &admin)
        .await;
    let rows: Vec<(String, String)> = versions
        .body
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["revision"].as_str().unwrap().into(),
                v["state"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        vec![
            ("C01".into(), "archived".into()),
            ("C01".into(), "published".into()),
            ("P02.01".into(), "shared".into()),
            ("P01.01".into(), "wip".into()),
        ]
    );

    let audit = t.get(&format!("/api/projects/{pid}/audit"), &lead).await;
    let n = audit
        .body
        .as_array()
        .unwrap()
        .iter()
        .filter(|e| e["action"] == "version.transition")
        .count();
    assert_eq!(n, 3);
    assert_eq!(
        t.get(&format!("/api/projects/{pid}/audit"), &member)
            .await
            .status,
        StatusCode::FORBIDDEN
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn new_wip_does_not_block_publishing_and_c_codes_never_repeat(db: PgPool) {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (pid, fid) = t.project(&admin).await;
    let v = t.upload(&admin, &pid, &fid, NAME, "a.pdf", b"abc").await;
    let s = t
        .post(
            &format!("/api/versions/{}/transition", v["id"].as_str().unwrap()),
            json!({"to": "shared", "suitability": "S2"}),
            &admin,
        )
        .await;
    // một bản WIP mới đến trong lúc chờ phát hành
    let w = t.upload(&admin, &pid, &fid, NAME, "a.pdf", b"abcd").await;
    assert_eq!(w["revision"], "P02.02");
    let p1 = t
        .post(
            &format!(
                "/api/versions/{}/transition",
                s.body["id"].as_str().unwrap()
            ),
            json!({"to": "published", "suitability": "A1"}),
            &admin,
        )
        .await;
    assert_eq!(
        (p1.status, p1.body["revision"].as_str()),
        (StatusCode::CREATED, Some("C01"))
    );
    // vòng thứ hai
    let w2 = t.upload(&admin, &pid, &fid, NAME, "a.pdf", b"abcde").await;
    assert_eq!(w2["revision"], "P03.01");
    let s2 = t
        .post(
            &format!("/api/versions/{}/transition", w2["id"].as_str().unwrap()),
            json!({"to": "shared", "suitability": "S3"}),
            &admin,
        )
        .await;
    assert_eq!(s2.body["revision"], "P04.01");
    let p2 = t
        .post(
            &format!(
                "/api/versions/{}/transition",
                s2.body["id"].as_str().unwrap()
            ),
            json!({"to": "published", "suitability": "A2"}),
            &admin,
        )
        .await;
    assert_eq!(p2.body["revision"], "C02");
}
