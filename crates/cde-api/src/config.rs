use cde_storage::S3Config;

pub struct Config {
    pub bind: String,
    pub database_url: String,
    pub jwt_secret: String,
    pub secure_cookies: bool,
    pub s3: S3Config,
}

#[derive(Debug, thiserror::Error)]
#[error("thiếu biến môi trường {0}")]
pub struct MissingEnv(&'static str);

fn req(k: &'static str) -> Result<String, MissingEnv> {
    std::env::var(k).map_err(|_| MissingEnv(k))
}
fn opt(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

impl Config {
    pub fn from_env() -> Result<Self, MissingEnv> {
        Ok(Self {
            bind: opt("BIND", "0.0.0.0:8080"),
            database_url: req("DATABASE_URL")?,
            jwt_secret: req("JWT_SECRET")?,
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
