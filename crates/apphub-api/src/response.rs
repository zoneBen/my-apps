//! Unified API response envelope (see docs/03-api-design.md).

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Serialize)]
pub struct ApiResponse<T: Serialize> {
    pub success: bool,
    pub data: T,
    pub error: Option<ApiErrorBody>,
    pub meta: Meta,
}

#[derive(Debug, Serialize)]
pub struct ApiErrorBody {
    pub code: String,
    pub message: String,
    pub details: Option<Value>,
}

#[derive(Debug, Serialize, Clone, Default)]
pub struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pagination: Option<PaginationMeta>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PaginationMeta {
    pub page: u32,
    pub page_size: u32,
    pub total: u64,
    pub total_pages: u32,
}

impl<T: Serialize> ApiResponse<T> {
    pub fn ok(data: T, request_id: Option<String>) -> Self {
        Self {
            success: true,
            data,
            error: None,
            meta: Meta {
                request_id,
                pagination: None,
            },
        }
    }
}

/// Build a successful JSON response with the standard envelope.
pub fn ok<T: Serialize>(data: T, request_id: Option<String>) -> Json<ApiResponse<T>> {
    Json(ApiResponse::ok(data, request_id))
}

/// Build a successful paginated response.
pub fn ok_paginated<T: Serialize>(
    data: T,
    request_id: Option<String>,
    pagination: PaginationMeta,
) -> Json<ApiResponse<T>> {
    Json(ApiResponse {
        success: true,
        data,
        error: None,
        meta: Meta {
            request_id,
            pagination: Some(pagination),
        },
    })
}

/// Build an error response with the standard envelope.
pub fn api_error(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    request_id: Option<String>,
) -> Response {
    api_error_details(status, code, message, None, request_id)
}

/// Build an error response with optional structured details.
pub fn api_error_details(
    status: StatusCode,
    code: &str,
    message: impl Into<String>,
    details: Option<Value>,
    request_id: Option<String>,
) -> Response {
    let body = ApiResponse::<Value> {
        success: false,
        data: Value::Null,
        error: Some(ApiErrorBody {
            code: code.to_owned(),
            message: message.into(),
            details,
        }),
        meta: Meta {
            request_id,
            pagination: None,
        },
    };
    (status, Json(body)).into_response()
}
