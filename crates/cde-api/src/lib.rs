//! Máy chủ API của Wacose CDE.
pub mod app;
pub mod auth;
pub mod authz;
pub mod config;
pub mod error;
pub mod routes;

pub use app::{router, AppState};
