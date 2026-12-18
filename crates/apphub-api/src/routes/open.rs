//! Open API endpoints for AI assistants and CI (API Key authenticated).
//!
//! M0 skeleton: exposes the public OpenAPI document; product/upload/release
//! handlers are implemented in milestone M6.

use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/open/openapi.json", get(openapi_document))
}

async fn openapi_document() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AppHub Open API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Skeleton document. Full /api/v1/open/* endpoints are added in M6."
        },
        "servers": [{ "url": "/" }],
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer", "bearerFormat": "ahk_*" }
            }
        },
        "security": [{ "bearerAuth": [] }],
        "paths": {}
    }))
}
