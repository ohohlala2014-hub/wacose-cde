use std::time::Duration;

use async_trait::async_trait;
use aws_sdk_s3::config::{Credentials, Region};
use aws_sdk_s3::presigning::PresigningConfig;
use aws_sdk_s3::Client;
use sha2::{Digest, Sha256};
use url::Url;

use crate::{content_disposition, ObjectMeta, ObjectStore, StorageError};

#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    /// Địa chỉ kho mà trình duyệt nhìn thấy, nếu khác `endpoint` (ví dụ MinIO sau proxy).
    pub public_endpoint: Option<String>,
}

pub struct S3Store {
    client: Client,
    presign_client: Client,
    bucket: String,
}

fn err(e: impl std::fmt::Display) -> StorageError {
    StorageError::Backend(e.to_string())
}

impl S3Store {
    pub fn new(cfg: &S3Config) -> Self {
        let client = Self::client(cfg, &cfg.endpoint);
        let presign_client = match &cfg.public_endpoint {
            Some(p) => Self::client(cfg, p),
            None => client.clone(),
        };
        Self {
            client,
            presign_client,
            bucket: cfg.bucket.clone(),
        }
    }

    fn client(cfg: &S3Config, endpoint: &str) -> Client {
        let conf = aws_sdk_s3::Config::builder()
            .behavior_version_latest()
            .endpoint_url(endpoint)
            .region(Region::new(cfg.region.clone()))
            .credentials_provider(Credentials::new(
                &cfg.access_key,
                &cfg.secret_key,
                None,
                None,
                "cde",
            ))
            .force_path_style(true)
            .build();
        Client::from_conf(conf)
    }

    /// Tạo bucket nếu chưa có (dùng khi khởi động với MinIO).
    pub async fn ensure_bucket(&self) -> Result<(), StorageError> {
        if self
            .client
            .head_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .is_ok()
        {
            return Ok(());
        }
        self.client
            .create_bucket()
            .bucket(&self.bucket)
            .send()
            .await
            .map_err(err)?;
        Ok(())
    }
}

fn presign_cfg(ttl: Duration) -> Result<PresigningConfig, StorageError> {
    PresigningConfig::expires_in(ttl).map_err(err)
}

#[async_trait]
impl ObjectStore for S3Store {
    async fn presign_put(&self, key: &str, ttl: Duration, size: u64) -> Result<Url, StorageError> {
        let req = self
            .presign_client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .content_length(size as i64)
            .presigned(presign_cfg(ttl)?)
            .await
            .map_err(err)?;
        Url::parse(req.uri()).map_err(err)
    }

    async fn presign_get(
        &self,
        key: &str,
        filename: &str,
        ttl: Duration,
    ) -> Result<Url, StorageError> {
        let req = self
            .presign_client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .response_content_disposition(content_disposition(filename))
            .presigned(presign_cfg(ttl)?)
            .await
            .map_err(err)?;
        Url::parse(req.uri()).map_err(err)
    }

    async fn presign_view(
        &self,
        key: &str,
        content_type: &str,
        ttl: Duration,
    ) -> Result<Url, StorageError> {
        let req = self
            .presign_client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .response_content_disposition("inline")
            .response_content_type(content_type)
            .presigned(presign_cfg(ttl)?)
            .await
            .map_err(err)?;
        Url::parse(req.uri()).map_err(err)
    }

    async fn head(&self, key: &str) -> Result<Option<ObjectMeta>, StorageError> {
        match self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
        {
            Ok(o) => Ok(Some(ObjectMeta {
                size: o.content_length().unwrap_or(0).max(0) as u64,
            })),
            Err(e) => {
                if e.as_service_error()
                    .map(|s| s.is_not_found())
                    .unwrap_or(false)
                {
                    Ok(None)
                } else {
                    Err(err(aws_sdk_s3::error::DisplayErrorContext(e)))
                }
            }
        }
    }

    async fn copy(&self, from: &str, to: &str) -> Result<(), StorageError> {
        self.client
            .copy_object()
            .bucket(&self.bucket)
            .copy_source(format!("{}/{}", self.bucket, from))
            .key(to)
            .send()
            .await
            .map_err(|e| err(aws_sdk_s3::error::DisplayErrorContext(e)))?;
        Ok(())
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(|e| err(aws_sdk_s3::error::DisplayErrorContext(e)))?;
        Ok(())
    }

    async fn sha256(&self, key: &str) -> Result<String, StorageError> {
        let mut obj = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(err)?;
        let mut h = Sha256::new();
        while let Some(chunk) = obj.body.try_next().await.map_err(err)? {
            h.update(&chunk);
        }
        Ok(hex::encode(h.finalize()))
    }
}
