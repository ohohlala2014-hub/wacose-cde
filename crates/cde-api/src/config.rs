use cde_storage::S3Config;

pub struct Config {
    pub bind: String,
    pub database_url: String,
    pub jwt_secret: String,
    pub secure_cookies: bool,
    pub s3: S3Config,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("thiếu biến môi trường {0}")]
    Missing(&'static str),
    #[error("JWT_SECRET phải dài ít nhất 32 ký tự và không được là giá trị mẫu")]
    WeakSecret,
}

/// Giá trị mẫu trong .env.example; máy chủ từ chối chạy với nó.
pub const EXAMPLE_SECRET: &str = "CHANGE-ME-generate-with-openssl-rand-hex-32";

fn req(k: &'static str) -> Result<String, ConfigError> {
    std::env::var(k).map_err(|_| ConfigError::Missing(k))
}

pub fn check_secret(s: &str) -> Result<(), ConfigError> {
    if s.len() < 32 || s == EXAMPLE_SECRET {
        return Err(ConfigError::WeakSecret);
    }
    Ok(())
}
fn opt(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let jwt_secret = req("JWT_SECRET")?;
        check_secret(&jwt_secret)?;
        Ok(Self {
            bind: opt("BIND", "0.0.0.0:8080"),
            database_url: req("DATABASE_URL")?,
            jwt_secret,
            secure_cookies: opt("SECURE_COOKIES", "true") == "true",
            s3: S3Config {
                endpoint: req("S3_ENDPOINT")?,
                region: opt("S3_REGION", "us-east-1"),
                bucket: opt("S3_BUCKET", "cde"),
                access_key: req("S3_ACCESS_KEY")?,
                secret_key: req("S3_SECRET_KEY")?,
                public_endpoint: std::env::var("S3_PUBLIC_ENDPOINT").ok(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_weak_or_example_secret() {
        assert!(check_secret("short").is_err());
        assert!(check_secret(EXAMPLE_SECRET).is_err());
        assert!(check_secret(&"a".repeat(32)).is_ok());
    }
}
