use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use url::Url;

use crate::{content_disposition, ObjectMeta, ObjectStore, StorageError};

/// Kho trong bộ nhớ, dùng cho kiểm thử.
#[derive(Default)]
pub struct MemoryStore {
    objects: Mutex<HashMap<String, Vec<u8>>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
    /// Giả lập trình duyệt PUT lên đường dẫn có chữ ký.
    pub fn put(&self, key: &str, data: Vec<u8>) {
        self.objects.lock().unwrap().insert(key.to_string(), data);
    }
}

fn url(key: &str, extra: &[(&str, String)]) -> Url {
    let mut u = Url::parse("memory://store/").unwrap().join(key).unwrap();
    for (k, v) in extra {
        u.query_pairs_mut().append_pair(k, v);
    }
    u
}

#[async_trait]
impl ObjectStore for MemoryStore {
    async fn presign_put(&self, key: &str, _ttl: Duration, size: u64) -> Result<Url, StorageError> {
        Ok(url(key, &[("content-length", size.to_string())]))
    }
    async fn presign_get(
        &self,
        key: &str,
        filename: &str,
        _ttl: Duration,
    ) -> Result<Url, StorageError> {
        Ok(url(
            key,
            &[(
                "response-content-disposition",
                content_disposition(filename),
            )],
        ))
    }
    async fn presign_view(
        &self,
        key: &str,
        content_type: &str,
        _ttl: Duration,
    ) -> Result<Url, StorageError> {
        Ok(url(
            key,
            &[
                ("response-content-disposition", "inline".to_string()),
                ("response-content-type", content_type.to_string()),
            ],
        ))
    }
    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>, StorageError> {
        Ok(self.objects.lock().unwrap().get(key).map(|d| ObjectMeta {
            size: d.len() as u64,
        }))
    }
    async fn copy(&self, from: &str, to: &str) -> Result<(), StorageError> {
        let mut objects = self.objects.lock().unwrap();
        let data = objects
            .get(from)
            .cloned()
            .ok_or_else(|| StorageError::Backend(format!("không có {from}")))?;
        objects.insert(to.to_string(), data);
        Ok(())
    }
    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.objects.lock().unwrap().remove(key);
        Ok(())
    }
    async fn sha256(&self, key: &str) -> Result<String, StorageError> {
        let objects = self.objects.lock().unwrap();
        let data = objects
            .get(key)
            .ok_or_else(|| StorageError::Backend(format!("không có {key}")))?;
        Ok(hex::encode(Sha256::digest(data)))
    }
}
