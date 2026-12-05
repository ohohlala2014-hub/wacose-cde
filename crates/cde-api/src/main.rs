use std::sync::Arc;

use cde_api::{config::Config, router, AppState};
use cde_storage::S3Store;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cfg = Config::from_env()?;
    let db = sqlx::postgres::PgPoolOptions::new()
        .max_connections(20)
        .connect(&cfg.database_url)
        .await?;
    cde_db::MIGRATOR.run(&db).await?;
    let store = S3Store::new(&cfg.s3);
    store.ensure_bucket().await?;
    let state = AppState {
        db,
        store: Arc::new(store),
        jwt_secret: cfg.jwt_secret.into_bytes().into(),
        secure_cookies: cfg.secure_cookies,
    };
    let listener = tokio::net::TcpListener::bind(&cfg.bind).await?;
    tracing::info!("Wacose CDE API lắng nghe tại {}", cfg.bind);
    axum::serve(listener, router(state)).await?;
    Ok(())
}
