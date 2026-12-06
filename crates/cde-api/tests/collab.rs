mod common;
use axum::http::StatusCode;
use common::T;
use serde_json::{json, Value};
use sqlx::PgPool;

const NAME: &str = "WCS01-WAC-ZZ-02-DR-S-0101";

struct Team {
    t: T,
    admin: String,
    lead: String,
    lid: String,
    member: String,
    mid: String,
    viewer: String,
    vid: String,
    pid: String,
    fid: String,
}

async fn team(db: PgPool) -> Team {
    let t = T::new(db);
    let (admin, _) = t.user("an@wacose.vn", "An", None).await;
    let (lead, lid) = t.user("l@x.vn", "Chủ trì", Some(&admin)).await;
    let (member, mid) = t.user("m@x.vn", "Kỹ sư", Some(&admin)).await;
    let (viewer, vid) = t.user("v@x.vn", "Khách", Some(&admin)).await;
    let (pid, fid) = t.project(&admin).await;
    for (u, r) in [(&lid, "lead"), (&mid, "member"), (&vid, "viewer")] {
        let res = t
            .put(
                &format!("/api/projects/{pid}/members/{u}"),
                json!({ "role": r }),
                &admin,
            )
            .await;
        assert!(res.status.is_success(), "{:?}", res.body);
    }
    Team {
        t,
        admin,
        lead,
        lid,
        member,
        mid,
        viewer,
        vid,
        pid,
        fid,
    }
}

fn id(v: &Value) -> String {
    v["id"].as_str().unwrap().to_string()
}

async fn unread(t: &T, cookie: &str) -> i64 {
    t.get("/api/notifications", cookie).await.body["unread"]
        .as_i64()
        .unwrap()
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn review_approve_shares_document(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let v = t
        .upload(&x.member, &x.pid, &x.fid, NAME, "a.pdf", b"abc")
        .await;
    let v1 = id(&v);

    // Người duyệt phải có quyền chia sẻ: chọn Kỹ sư là sai
    let bad = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S2", "reviewer_id": x.mid}),
            &x.member,
        )
        .await;
    assert_eq!(
        bad.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        bad.body
    );
    // Mã phù hợp sai với trạng thái đích
    let bad = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "A1", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    assert_eq!(bad.status, StatusCode::UNPROCESSABLE_ENTITY);

    let r = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S2", "reviewer_id": x.lid, "message": "Nhờ anh xem"}),
            &x.member,
        )
        .await;
    assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
    let rid = id(&r.body);
    // Chỉ một yêu cầu chờ duyệt mỗi phiên bản
    let dup = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S2", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    assert_eq!(dup.status, StatusCode::CONFLICT);
    assert_eq!(unread(t, &x.lead).await, 1);

    // Người gửi không tự duyệt được
    let self_ok = t
        .post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": true}),
            &x.member,
        )
        .await;
    assert_eq!(self_ok.status, StatusCode::FORBIDDEN);

    let list = t
        .get(
            &format!("/api/projects/{}/reviews?status=pending", x.pid),
            &x.lead,
        )
        .await;
    assert_eq!(list.body.as_array().unwrap().len(), 1);
    assert_eq!(list.body[0]["document_name"], NAME);

    let ok = t
        .post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": true, "comment": "Đạt"}),
            &x.lead,
        )
        .await;
    assert_eq!(ok.status, StatusCode::OK, "{:?}", ok.body);
    assert_eq!(ok.body["status"], "approved");
    let versions = t
        .get(
            &format!(
                "/api/containers/{}/versions",
                v["container_id"].as_str().unwrap()
            ),
            &x.viewer,
        )
        .await;
    assert_eq!(
        versions.body.as_array().unwrap().len(),
        1,
        "Khách xem thấy bản đã chia sẻ"
    );
    assert_eq!(versions.body[0]["state"], "shared");
    assert_eq!(versions.body[0]["suitability"], "S2");
    assert_eq!(unread(t, &x.member).await, 1);

    // Đã xử lý thì không xử lý lại
    let again = t
        .post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": false, "comment": "x"}),
            &x.lead,
        )
        .await;
    assert_eq!(again.status, StatusCode::CONFLICT);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn review_reject_needs_reason_and_keeps_state(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let v = t
        .upload(&x.member, &x.pid, &x.fid, NAME, "a.pdf", b"abc")
        .await;
    let v1 = id(&v);
    let r = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S1", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    let rid = id(&r.body);
    let no_reason = t
        .post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": false}),
            &x.lead,
        )
        .await;
    assert_eq!(no_reason.status, StatusCode::UNPROCESSABLE_ENTITY);
    let rej = t
        .post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": false, "comment": "Thiếu mặt cắt"}),
            &x.lead,
        )
        .await;
    assert_eq!(rej.status, StatusCode::OK);
    assert_eq!(rej.body["status"], "rejected");
    let versions = t
        .get(
            &format!(
                "/api/containers/{}/versions",
                v["container_id"].as_str().unwrap()
            ),
            &x.member,
        )
        .await;
    assert_eq!(versions.body.as_array().unwrap().len(), 1);
    assert_eq!(versions.body[0]["state"], "wip");
    // Bị từ chối thì gửi duyệt lại được
    let again = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S1", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    assert_eq!(again.status, StatusCode::CREATED);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn transmittal_numbering_and_acknowledgement(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let v = t
        .upload(&x.member, &x.pid, &x.fid, NAME, "a.pdf", b"abc")
        .await;
    let v1 = id(&v);
    let body =
        json!({"subject": "Hồ sơ kết cấu đợt 1", "version_ids": [v1], "recipient_ids": [x.vid]});
    // Bản đang làm không được chuyển giao
    let wip = t
        .post(
            &format!("/api/projects/{}/transmittals", x.pid),
            body.clone(),
            &x.lead,
        )
        .await;
    assert_eq!(
        wip.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        wip.body
    );
    let s = t
        .post(
            &format!("/api/versions/{v1}/transition"),
            json!({"to": "shared", "suitability": "S2"}),
            &x.lead,
        )
        .await;
    let shared = id(&s.body);
    let body = json!({"subject": "Hồ sơ kết cấu đợt 1", "version_ids": [shared], "recipient_ids": [x.vid]});
    // Kỹ sư không được phát hành phiếu
    assert_eq!(
        t.post(
            &format!("/api/projects/{}/transmittals", x.pid),
            body.clone(),
            &x.member
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    let tr = t
        .post(
            &format!("/api/projects/{}/transmittals", x.pid),
            body.clone(),
            &x.lead,
        )
        .await;
    assert_eq!(tr.status, StatusCode::CREATED, "{:?}", tr.body);
    assert_eq!(tr.body["number"], 1);
    assert_eq!(tr.body["items"][0]["document_name"], NAME);
    let tr2 = t
        .post(
            &format!("/api/projects/{}/transmittals", x.pid),
            body,
            &x.lead,
        )
        .await;
    assert_eq!(tr2.body["number"], 2);

    let tid = id(&tr.body);
    // Kỹ sư không phải người nhận: không thấy phiếu
    assert_eq!(
        t.get(&format!("/api/transmittals/{tid}"), &x.member)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        t.get(&format!("/api/projects/{}/transmittals", x.pid), &x.member)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(
        t.get(&format!("/api/projects/{}/transmittals", x.pid), &x.viewer)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(unread(t, &x.viewer).await, 2);

    let ack = t
        .post(
            &format!("/api/transmittals/{tid}/acknowledge"),
            json!({}),
            &x.viewer,
        )
        .await;
    assert_eq!(ack.status, StatusCode::OK, "{:?}", ack.body);
    assert_eq!(ack.body["acknowledged_count"], 1);
    assert!(ack.body["recipients"][0]["acknowledged_at"].is_string());
    // Người gửi không phải người nhận nên không xác nhận được
    assert_eq!(
        t.post(
            &format!("/api/transmittals/{tid}/acknowledge"),
            json!({}),
            &x.lead
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(unread(t, &x.lead).await, 1);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn issues_assign_comment_and_permissions(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let v = t
        .upload(
            &x.member,
            &x.pid,
            &x.fid,
            NAME,
            "model.ifc",
            b"ISO-10303-21;",
        )
        .await;
    let url = format!("/api/projects/{}/issues", x.pid);
    // Khách xem không tạo được vấn đề
    assert_eq!(
        t.post(&url, json!({"title": "x"}), &x.viewer).await.status,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        t.post(&url, json!({"title": "  "}), &x.member).await.status,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        t.post(&url, json!({"title": "x", "priority": "urgent"}), &x.member)
            .await
            .status,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let i = t
        .post(
            &url,
            json!({"kind": "rfi", "title": "Cao độ đáy dầm D1?", "priority": "high", "assignee_id": x.lid,
                   "due_date": "2020-01-01", "version_id": v["id"], "ifc_guid": "2O2Fr$t4X7Zf8NOew3FLOH"}),
            &x.member,
        )
        .await;
    assert_eq!(i.status, StatusCode::CREATED, "{:?}", i.body);
    assert_eq!(i.body["number"], 1);
    assert_eq!(i.body["document_name"], NAME);
    assert_eq!(i.body["assignee_name"], "Chủ trì");
    let iid = id(&i.body);
    assert_eq!(unread(t, &x.lead).await, 1);

    // Khách xem bình luận được nhưng không sửa được
    let c = t
        .post(
            &format!("/api/issues/{iid}/comments"),
            json!({"body": "Đề nghị làm rõ"}),
            &x.viewer,
        )
        .await;
    assert_eq!(c.status, StatusCode::CREATED);
    assert_eq!(c.body["comments"].as_array().unwrap().len(), 1);
    assert_eq!(
        t.patch(
            &format!("/api/issues/{iid}"),
            json!({"status": "closed"}),
            &x.viewer
        )
        .await
        .status,
        StatusCode::FORBIDDEN
    );

    // Người được giao cập nhật trạng thái; bỏ hạn bằng null
    let u = t
        .patch(
            &format!("/api/issues/{iid}"),
            json!({"status": "resolved", "due_date": null}),
            &x.lead,
        )
        .await;
    assert_eq!(u.status, StatusCode::OK, "{:?}", u.body);
    assert_eq!(u.body["status"], "resolved");
    assert!(u.body["due_date"].is_null());
    assert_eq!(
        u.body["assignee_name"], "Chủ trì",
        "trường không gửi thì giữ nguyên"
    );

    let open = t.get(&format!("{url}?status=open"), &x.viewer).await;
    assert_eq!(open.body.as_array().unwrap().len(), 0);
    let all = t.get(&url, &x.viewer).await;
    assert_eq!(all.body[0]["comment_count"], 1);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn notifications_read(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let url = format!("/api/projects/{}/issues", x.pid);
    for n in 0..2 {
        t.post(
            &url,
            json!({"title": format!("VĐ {n}"), "assignee_id": x.mid}),
            &x.lead,
        )
        .await;
    }
    let n = t.get("/api/notifications", &x.member).await;
    assert_eq!(n.body["unread"], 2);
    let first = n.body["items"][0]["id"].as_str().unwrap();
    // Người khác không đánh dấu hộ được
    t.post(
        &format!("/api/notifications/{first}/read"),
        json!({}),
        &x.admin,
    )
    .await;
    assert_eq!(unread(t, &x.member).await, 2);
    t.post(
        &format!("/api/notifications/{first}/read"),
        json!({}),
        &x.member,
    )
    .await;
    assert_eq!(unread(t, &x.member).await, 1);
    t.post("/api/notifications/read-all", json!({}), &x.member)
        .await;
    assert_eq!(unread(t, &x.member).await, 0);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn search_dashboard_and_view(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let b = t
        .post(
            &format!("/api/projects/{}/uploads", x.pid),
            json!({"folder_id": x.fid, "document_name": NAME, "original_filename": "Mặt bằng dầm.pdf", "size_bytes": 3, "document_title": "Mặt bằng kết cấu tầng 2"}),
            &x.member,
        )
        .await;
    let vid = b.body["version_id"].as_str().unwrap().to_string();
    let key = b.body["upload_url"]
        .as_str()
        .unwrap()
        .strip_prefix("memory://store/")
        .unwrap();
    t.store.put(key.split('?').next().unwrap(), b"abc".to_vec());
    assert_eq!(
        t.post(
            &format!("/api/versions/{vid}/complete"),
            json!({}),
            &x.member
        )
        .await
        .status,
        StatusCode::OK
    );

    let s = |q: &str| format!("/api/projects/{}/search?q={q}", x.pid);
    let hit = t.get(&s("k%E1%BA%BFt%20c%E1%BA%A5u"), &x.member).await; // "kết cấu" trong tiêu đề
    assert_eq!(hit.body.as_array().unwrap().len(), 1, "{:?}", hit.body);
    assert_eq!(hit.body[0]["title"], "Mặt bằng kết cấu tầng 2");
    assert_eq!(
        t.get(&s("dr-s-0101"), &x.member)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        t.get(&s("%25"), &x.member)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0,
        "ký tự % được hiểu theo nghĩa đen"
    );
    // Khách xem không thấy bản Đang làm
    assert_eq!(
        t.get(&s("0101"), &x.viewer)
            .await
            .body
            .as_array()
            .unwrap()
            .len(),
        0
    );

    let d = t
        .get(&format!("/api/projects/{}/dashboard", x.pid), &x.lead)
        .await;
    assert_eq!(d.status, StatusCode::OK, "{:?}", d.body);
    assert_eq!(d.body["documents_by_state"]["wip"], 1);
    assert!(!d.body["recent_activity"].as_array().unwrap().is_empty());
    let dv = t
        .get(&format!("/api/projects/{}/dashboard", x.pid), &x.viewer)
        .await;
    assert!(dv.body["documents_by_state"].get("wip").is_none());
    assert!(dv.body["recent_activity"].as_array().unwrap().is_empty());

    let view = t.get(&format!("/api/versions/{vid}/view"), &x.member).await;
    assert_eq!(view.status, StatusCode::OK);
    assert_eq!(view.body["kind"], "pdf");
    let u = view.body["url"].as_str().unwrap();
    assert!(
        u.contains("inline") && u.contains("application%2Fpdf"),
        "{u}"
    );
    assert_eq!(
        t.get(&format!("/api/versions/{vid}/view"), &x.viewer)
            .await
            .status,
        StatusCode::NOT_FOUND
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn stale_reviews_are_superseded_and_wip_links_hidden(db: PgPool) {
    let x = team(db).await;
    let t = &x.t;
    let v = t
        .upload(&x.member, &x.pid, &x.fid, NAME, "a.ifc", b"abc")
        .await;
    let v1 = id(&v);
    let r = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S2", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    let rid = id(&r.body);
    // Có bản mới: yêu cầu cũ tự đóng, không còn treo ở danh sách chờ
    let v2 = t
        .upload(&x.member, &x.pid, &x.fid, NAME, "b.ifc", b"abcd")
        .await;
    let pending = t
        .get(
            &format!("/api/projects/{}/reviews?status=pending", x.pid),
            &x.lead,
        )
        .await;
    assert_eq!(pending.body.as_array().unwrap().len(), 0);
    assert_eq!(
        t.post(
            &format!("/api/reviews/{rid}/decide"),
            json!({"approve": true}),
            &x.lead
        )
        .await
        .status,
        StatusCode::CONFLICT
    );
    // Không gửi duyệt được bản không còn mới nhất
    let old = t
        .post(
            &format!("/api/versions/{v1}/reviews"),
            json!({"to": "shared", "suitability": "S2", "reviewer_id": x.lid}),
            &x.member,
        )
        .await;
    assert_eq!(old.status, StatusCode::CONFLICT);

    // Vấn đề gắn với bản Đang làm: Khách xem không thấy liên kết hồ sơ
    let i = t
        .post(
            &format!("/api/projects/{}/issues", x.pid),
            json!({"title": "Cột C3", "version_id": v2["id"], "ifc_guid": "abc"}),
            &x.member,
        )
        .await;
    let iid = id(&i.body);
    let seen = t.get(&format!("/api/issues/{iid}"), &x.viewer).await;
    assert!(
        seen.body["document_name"].is_null() && seen.body["ifc_guid"].is_null(),
        "{:?}",
        seen.body
    );
    assert_eq!(
        t.get(&format!("/api/issues/{iid}"), &x.member).await.body["document_name"],
        NAME
    );
    let list = t
        .get(&format!("/api/projects/{}/issues", x.pid), &x.viewer)
        .await;
    assert!(list.body[0]["version_id"].is_null());
}
