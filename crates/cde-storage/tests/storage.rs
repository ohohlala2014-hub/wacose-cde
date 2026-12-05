use cde_storage::{content_disposition, version_key, MemoryStore, ObjectStore, DEFAULT_TTL};
use uuid::Uuid;

#[test]
fn version_key_layout() {
    let (p, c, v) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
    assert_eq!(
        version_key(p, c, v),
        format!("projects/{p}/containers/{c}/versions/{v}")
    );
}

#[test]
fn disposition_keeps_vietnamese_name() {
    let d = content_disposition("Bản vẽ tầng 2.pdf");
    assert!(
        d.contains("filename*=UTF-8''B%E1%BA%A3n%20v%E1%BA%BD%20t%E1%BA%A7ng%202.pdf"),
        "{d}"
    );
    assert!(d.is_ascii());
}

#[tokio::test]
async fn memory_store_roundtrip() {
    let s = MemoryStore::new();
    assert_eq!(s.head("k").await.unwrap(), None);
    s.put("k", b"abc".to_vec());
    assert_eq!(s.head("k").await.unwrap().unwrap().size, 3);
    assert_eq!(
        s.sha256("k").await.unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let u = s.presign_get("k", "Bản vẽ.pdf", DEFAULT_TTL).await.unwrap();
    assert!(u.as_str().contains("response-content-disposition"));
}

/// Chạy với MinIO: `CDE_TEST_S3=1 S3_ENDPOINT=http://localhost:9000 ...`
#[tokio::test]
async fn s3_store_against_minio() {
    if std::env::var("CDE_TEST_S3").as_deref() != Ok("1") {
        return;
    }
    let env = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
    let s = cde_storage::S3Store::new(&cde_storage::S3Config {
        endpoint: env("S3_ENDPOINT", "http://localhost:9000"),
        region: "us-east-1".into(),
        bucket: env("S3_BUCKET", "cde-test"),
        access_key: env("S3_ACCESS_KEY", "cde"),
        secret_key: env("S3_SECRET_KEY", "cde-secret-change-me"),
        public_endpoint: None,
    });
    s.ensure_bucket().await.unwrap();
    let key = format!("test/{}", Uuid::new_v4());
    assert_eq!(s.head(&key).await.unwrap(), None);
    let put = s.presign_put(&key, DEFAULT_TTL, 3).await.unwrap();
    let status = std::process::Command::new("curl")
        .args(["-sf", "-X", "PUT", "--data-binary", "abc", put.as_str()])
        .status()
        .unwrap();
    assert!(status.success());
    assert_eq!(s.head(&key).await.unwrap().unwrap().size, 3);
    assert_eq!(
        s.sha256(&key).await.unwrap(),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
