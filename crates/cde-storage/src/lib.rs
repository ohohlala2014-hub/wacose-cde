//! Kho file theo chuẩn S3. Trình duyệt tải lên và tải xuống trực tiếp qua đường dẫn có chữ ký.
mod memory;
mod s3;

use std::time::Duration;

use async_trait::async_trait;
use url::Url;
use uuid::Uuid;

pub use memory::MemoryStore;
pub use s3::{S3Config, S3Store};

pub const DEFAULT_TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("lỗi kho file: {0}")]
    Backend(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMeta {
    pub size: u64,
}

#[async_trait]
pub trait ObjectStore: Send + Sync {
    /// Đường dẫn PUT có chữ ký; `size` được ký vào yêu cầu nên kho từ chối file khác kích thước.
    async fn presign_put(&self, key: &str, ttl: Duration, size: u64) -> Result<Url, StorageError>;
    async fn presign_get(
        &self,
        key: &str,
        filename: &str,
        ttl: Duration,
    ) -> Result<Url, StorageError>;
    /// Đường dẫn đọc để xem trực tiếp trên trình duyệt (`inline`, kèm kiểu nội dung).
    async fn presign_view(
        &self,
        key: &str,
        content_type: &str,
        ttl: Duration,
    ) -> Result<Url, StorageError>;
    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>, StorageError>;
    /// Mã băm SHA-256 (hex) của nội dung đối tượng.
    async fn sha256(&self, key: &str) -> Result<String, StorageError>;
    /// Sao chép phía máy chủ kho.
    async fn copy(&self, from: &str, to: &str) -> Result<(), StorageError>;
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
}

/// Nơi trình duyệt tải file lên. File chỉ được chép sang khóa của phiên bản khi hoàn tất,
/// nên đường dẫn tải lên không bao giờ ghi được vào file của một phiên bản đã lưu.
pub fn staging_key(version: Uuid) -> String {
    format!("staging/{version}")
}

pub fn version_key(project: Uuid, container: Uuid, version: Uuid) -> String {
    format!("projects/{project}/containers/{container}/versions/{version}")
}

/// `Content-Disposition` giữ đúng tên file có dấu (RFC 6266 / RFC 5987).
pub fn content_disposition(filename: &str) -> String {
    let ascii: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii() && c != '"' && c != '\\' && !c.is_ascii_control() {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for b in filename.as_bytes() {
        let c = *b as char;
        if c.is_ascii_alphanumeric() || "!#$&+-.^_`|~".contains(c) {
            encoded.push(c);
        } else {
            encoded.push_str(&format!("%{b:02X}"));
        }
    }
    format!("attachment; filename=\"{ascii}\"; filename*=UTF-8''{encoded}")
}
