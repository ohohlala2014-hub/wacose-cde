#![allow(dead_code)]
use std::sync::Arc;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use cde_api::{router, AppState};
use cde_storage::MemoryStore;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

pub struct T {
    pub app: Router,
    pub store: Arc<MemoryStore>,
    pub db: PgPool,
}

pub struct Resp {
    pub status: StatusCode,
    pub body: Value,
    pub headers: axum::http::HeaderMap,
}

impl T {
    pub fn new(db: PgPool) -> Self {
        let store = Arc::new(MemoryStore::new());
        let state = AppState {
            db: db.clone(),
            store: store.clone(),
            jwt_secret: Arc::from(&b"test-secret"[..]),
            secure_cookies: false,
        };
        T {
            app: router(state),
            store,
            db,
        }
    }

    pub async fn call(
        &self,
        method: Method,
        path: &str,
        body: Option<Value>,
        cookie: Option<&str>,
    ) -> Resp {
        let mut req = Request::builder().method(method).uri(path);
        if let Some(c) = cookie {
            req = req.header(header::COOKIE, c);
        }
        let req = match body {
            Some(b) => req
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(b.to_string()))
                .unwrap(),
            None => req.body(Body::empty()).unwrap(),
        };
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes();
        let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        Resp {
            status,
            body,
            headers,
        }
    }

    pub async fn get(&self, path: &str, cookie: &str) -> Resp {
        self.call(Method::GET, path, None, Some(cookie)).await
    }
    pub async fn post(&self, path: &str, body: Value, cookie: &str) -> Resp {
        self.call(Method::POST, path, Some(body), Some(cookie))
            .await
    }
    pub async fn patch(&self, path: &str, body: Value, cookie: &str) -> Resp {
        self.call(Method::PATCH, path, Some(body), Some(cookie))
            .await
    }
    pub async fn put(&self, path: &str, body: Value, cookie: &str) -> Resp {
        self.call(Method::PUT, path, Some(body), Some(cookie)).await
    }

    /// Đăng ký (người đầu tiên tự đăng ký, sau đó do `admin_cookie` tạo) rồi đăng nhập; trả cookie và id.
    pub async fn user(
        &self,
        email: &str,
        name: &str,
        admin_cookie: Option<&str>,
    ) -> (String, String) {
        let r = self
            .call(
                Method::POST,
                "/api/auth/register",
                Some(json!({"email": email, "display_name": name, "password": "matkhau123"})),
                admin_cookie,
            )
            .await;
        assert_eq!(r.status, StatusCode::CREATED, "{:?}", r.body);
        let id = r.body["id"].as_str().unwrap().to_string();
        (self.login(email, "matkhau123").await, id)
    }

    pub async fn login(&self, email: &str, pw: &str) -> String {
        let r = self
            .call(
                Method::POST,
                "/api/auth/login",
                Some(json!({"email": email, "password": pw})),
                None,
            )
            .await;
        assert_eq!(r.status, StatusCode::OK, "{:?}", r.body);
        let set = r.headers.get(header::SET_COOKIE).unwrap().to_str().unwrap();
        set.split(';').next().unwrap().to_string()
    }

    /// Tạo dự án WCS01 và thư mục "Kết cấu"; trả (project_id, folder_id).
    pub async fn project(&self, cookie: &str) -> (String, String) {
        let p = self
            .post(
                "/api/projects",
                json!({"code": "WCS01", "name": "Tòa nhà văn phòng"}),
                cookie,
            )
            .await;
        assert_eq!(p.status, StatusCode::CREATED, "{:?}", p.body);
        let pid = p.body["id"].as_str().unwrap().to_string();
        let f = self
            .post(
                &format!("/api/projects/{pid}/folders"),
                json!({"name": "Kết cấu"}),
                cookie,
            )
            .await;
        assert_eq!(f.status, StatusCode::CREATED, "{:?}", f.body);
        (pid, f.body["id"].as_str().unwrap().to_string())
    }

    /// Tải lên trọn vẹn một phiên bản; trả body của phiên bản.
    pub async fn upload(
        &self,
        cookie: &str,
        pid: &str,
        fid: &str,
        name: &str,
        filename: &str,
        data: &[u8],
    ) -> Value {
        let b = self
            .post(
                &format!("/api/projects/{pid}/uploads"),
                json!({"folder_id": fid, "document_name": name, "original_filename": filename, "size_bytes": data.len()}),
                cookie,
            )
            .await;
        assert_eq!(b.status, StatusCode::CREATED, "{:?}", b.body);
        let vid = b.body["version_id"].as_str().unwrap();
        let url = b.body["upload_url"].as_str().unwrap();
        let key = url.strip_prefix("memory://store/").unwrap();
        self.store
            .put(key.split('?').next().unwrap(), data.to_vec());
        let c = self
            .post(&format!("/api/versions/{vid}/complete"), json!({}), cookie)
            .await;
        assert_eq!(c.status, StatusCode::OK, "{:?}", c.body);
        c.body
    }
}
