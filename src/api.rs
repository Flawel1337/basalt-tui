//! Basalt HTTP client: read-only GETs + light action POSTs (rustls, Bearer).

use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::Value;

/// Failure classification so the UI can show the right state dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// Server answered 401/403 — wrong or missing key.
    Unauthorized(String),
    /// Transport-level failure (refused, timeout, DNS, 5xx).
    Network(String),
    /// Server answered but the body was not valid JSON.
    Json(String),
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ApiError::Unauthorized(m) => write!(f, "unauthorized: {m}"),
            ApiError::Network(m) => write!(f, "network: {m}"),
            ApiError::Json(m) => write!(f, "bad json: {m}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// Small async client for one Basalt instance.
pub struct BasaltClient {
    http: reqwest::Client,
    base: String,
    auth: Option<String>,
}

impl BasaltClient {
    pub fn new(base: &str, auth: Option<String>) -> Result<Self> {
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(3))
            .timeout(Duration::from_secs(8))
            .build()
            .context("building http client")?;
        Ok(Self {
            http,
            base: base.trim_end_matches('/').to_string(),
            auth,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    fn send(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.auth {
            Some(k) => req.bearer_auth(k),
            None => req,
        }
    }

    async fn get_json(&self, path: &str) -> std::result::Result<Value, ApiError> {
        let resp = self
            .send(self.http.get(self.url(path)))
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(ApiError::Unauthorized(format!("HTTP {status}")));
        }
        if !status.is_success() {
            return Err(ApiError::Network(format!("HTTP {status}")));
        }
        resp.json()
            .await
            .map_err(|e| ApiError::Json(e.to_string()))
    }

    async fn post_action(&self, path: &str) -> std::result::Result<Value, ApiError> {
        let resp = self
            .send(self.http.post(self.url(path)))
            .send()
            .await
            .map_err(|e| ApiError::Network(e.to_string()))?;
        let status = resp.status();
        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            return Err(ApiError::Unauthorized(format!("HTTP {status}")));
        }
        if !status.is_success() {
            return Err(ApiError::Network(format!("HTTP {status}")));
        }
        // Actions may answer with an empty body; tolerate that.
        Ok(resp.json().await.unwrap_or(Value::Null))
    }

    // ---- read-only GETs ----

    pub async fn metrics(&self) -> std::result::Result<Value, ApiError> {
        self.get_json("/metrics").await
    }

    pub async fn health(&self) -> std::result::Result<Value, ApiError> {
        self.get_json("/health").await
    }

    pub async fn slots(&self) -> std::result::Result<Value, ApiError> {
        self.get_json("/slots").await
    }

    pub async fn logs(&self, limit: u32) -> std::result::Result<Value, ApiError> {
        self.get_json(&format!("/api/logs?limit={limit}")).await
    }

    // ---- light action POSTs ----

    pub async fn unload(&self) -> std::result::Result<Value, ApiError> {
        self.post_action("/unload").await
    }

    pub async fn load(&self) -> std::result::Result<Value, ApiError> {
        self.post_action("/load").await
    }

    pub async fn sleep(&self) -> std::result::Result<Value, ApiError> {
        self.post_action("/sleep").await
    }

    pub async fn wake(&self) -> std::result::Result<Value, ApiError> {
        self.post_action("/wake").await
    }

    pub async fn clear_monitor(&self) -> std::result::Result<Value, ApiError> {
        self.post_action("/api/monitor/clear").await
    }
}
