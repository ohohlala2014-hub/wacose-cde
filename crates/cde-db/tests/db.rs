use cde_db::{audit, containers, folders, projects, users, versions, DbError};
use cde_domain::{DomainError, NamingScheme, State};
use sqlx::PgPool;
use uuid::Uuid;

struct Fx {
    user: Uuid,
    project: Uuid,
    container: Uuid,
}

async fn fixture(pool: &PgPool) -> Fx {
    let u = users::create(pool, "an@wacose.vn", "Nguyễn Văn An", "x", true)
        .await
        .unwrap();
    let scheme = NamingScheme::iso19650_default();
    let p = projects::create(pool, "WCS01", "Tòa nhà văn phòng", &scheme, u.id)
        .await
        .unwrap();
    let f = folders::create(pool, p.id, None, "Kết cấu").await.unwrap();
    let name = scheme.parse("WCS01-WAC-ZZ-02-DR-S-0101").unwrap();
    let c = containers::get_or_create(pool, p.id, f.id, &name)
        .await
        .unwrap();
    Fx {
        user: u.id,
        project: p.id,
        container: c.id,
    }
}

async fn upload(pool: &PgPool, fx: &Fx, filename: &str) -> versions::Version {
    let id = Uuid::new_v4();
    versions::begin(
        pool,
        versions::NewUpload {
            title: "",
            id,
            container_id: fx.container,
            object_key: &id.to_string(),
            original_filename: filename,
            created_by: fx.user,
        },
    )
    .await
    .unwrap()
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn creator_is_admin(pool: PgPool) {
    let fx = fixture(&pool).await;
    assert_eq!(
        projects::member_role(&pool, fx.project, fx.user)
            .await
            .unwrap(),
        Some(cde_domain::Role::Admin)
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn concurrent_uploads_get_sequential_revisions(pool: PgPool) {
    let fx = fixture(&pool).await;
    let a = upload(&pool, &fx, "a.pdf").await;
    let b = upload(&pool, &fx, "b.pdf").await;
    let (ra, rb) = tokio::join!(
        versions::mark_ready(&pool, a.id, "aa", 1),
        versions::mark_ready(&pool, b.id, "bb", 2)
    );
    let mut revs = vec![ra.unwrap().revision.unwrap(), rb.unwrap().revision.unwrap()];
    revs.sort();
    assert_eq!(revs, vec!["P01.01", "P01.02"]);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn pending_versions_are_hidden(pool: PgPool) {
    let fx = fixture(&pool).await;
    upload(&pool, &fx, "a.pdf").await;
    assert!(versions::list_ready(&pool, fx.container, true)
        .await
        .unwrap()
        .is_empty());
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn audit_log_rejects_update_and_delete(pool: PgPool) {
    let fx = fixture(&pool).await;
    audit::append(
        &pool,
        Some(fx.project),
        fx.user,
        "test",
        serde_json::json!({}),
    )
    .await
    .unwrap();
    assert!(sqlx::query("UPDATE audit_log SET action = 'x'")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("DELETE FROM audit_log")
        .execute(&pool)
        .await
        .is_err());
    assert_eq!(audit::list(&pool, fx.project, 10).await.unwrap().len(), 1);
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn ready_versions_are_immutable(pool: PgPool) {
    let fx = fixture(&pool).await;
    let v = upload(&pool, &fx, "a.pdf").await;
    versions::mark_ready(&pool, v.id, "aa", 1).await.unwrap();
    assert!(sqlx::query("UPDATE versions SET sha256 = 'zz'")
        .execute(&pool)
        .await
        .is_err());
    assert!(sqlx::query("DELETE FROM versions")
        .execute(&pool)
        .await
        .is_err());
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn vietnamese_original_filename_roundtrips(pool: PgPool) {
    let fx = fixture(&pool).await;
    let v = upload(&pool, &fx, "Bản vẽ kết cấu tầng 2.pdf").await;
    let v = versions::mark_ready(&pool, v.id, "aa", 1).await.unwrap();
    assert_eq!(
        versions::get(&pool, v.id)
            .await
            .unwrap()
            .unwrap()
            .original_filename,
        "Bản vẽ kết cấu tầng 2.pdf"
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn lifecycle_through_publish_and_archive(pool: PgPool) {
    let fx = fixture(&pool).await;
    let v = upload(&pool, &fx, "a.pdf").await;
    let v = versions::mark_ready(&pool, v.id, "aa", 1).await.unwrap();
    let s = versions::transition(&pool, v.id, State::Shared, "S2", fx.user)
        .await
        .unwrap();
    assert_eq!(s.revision.as_deref(), Some("P02.01"));
    let p = versions::transition(&pool, s.id, State::Published, "A1", fx.user)
        .await
        .unwrap();
    assert_eq!(p.revision.as_deref(), Some("C01"));
    assert_eq!(p.object_key, v.object_key);
    let a = versions::transition(&pool, p.id, State::Archived, "", fx.user)
        .await
        .unwrap();
    assert_eq!(
        (a.revision.as_deref(), a.suitability.as_str()),
        (Some("C01"), "A1")
    );
    // phiên bản cũ không đổi
    let old = versions::get(&pool, v.id).await.unwrap().unwrap();
    assert_eq!(
        (old.state.as_str(), old.revision.as_deref()),
        ("wip", Some("P01.01"))
    );
    // khách xem không thấy WIP
    assert_eq!(
        versions::list_ready(&pool, fx.container, false)
            .await
            .unwrap()
            .len(),
        3
    );
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn transition_on_old_version_is_rejected(pool: PgPool) {
    let fx = fixture(&pool).await;
    let v1 = upload(&pool, &fx, "a.pdf").await;
    let v1 = versions::mark_ready(&pool, v1.id, "aa", 1).await.unwrap();
    let v2 = upload(&pool, &fx, "a.pdf").await;
    versions::mark_ready(&pool, v2.id, "bb", 1).await.unwrap();
    let err = versions::transition(&pool, v1.id, State::Shared, "S2", fx.user)
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        DbError::Domain(DomainError::NotLatestVersion)
    ));
}

#[sqlx::test(migrator = "cde_db::MIGRATOR")]
async fn removed_member_has_no_role(pool: PgPool) {
    let fx = fixture(&pool).await;
    projects::set_member(&pool, fx.project, fx.user, None)
        .await
        .unwrap();
    assert_eq!(
        projects::member_role(&pool, fx.project, fx.user)
            .await
            .unwrap(),
        None
    );
}
