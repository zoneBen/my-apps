use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/open/openapi.json", get(openapi_handler))
}

async fn openapi_handler(State(_state): State<AppState>) -> Json<Value> {
    document()
}

fn ok_response(description: &str, schema: &str) -> Value {
    json!({
        "description": description,
        "content": { "application/json": { "schema": { "$ref": format!("#/components/schemas/{schema}") } } }
    })
}

fn error_response(description: &str) -> Value {
    json!({
        "description": description,
        "content": { "application/json": { "schema": { "$ref": "#/components/schemas/ErrorResponse" } } }
    })
}

fn json_body(schema: &str) -> Value {
    json!({
        "required": true,
        "content": { "application/json": { "schema": { "$ref": format!("#/components/schemas/{schema}") } } }
    })
}

fn path_id(name: &str) -> Value {
    json!({ "name": name, "in": "path", "required": true, "schema": { "type": "string" } })
}

fn envelope_schema(data_schema: Value) -> Value {
    json!({
        "type": "object",
        "required": ["success", "data", "error", "meta"],
        "properties": {
            "success": { "type": "boolean", "const": true },
            "data": data_schema,
            "error": { "type": "null" },
            "meta": { "$ref": "#/components/schemas/Meta" }
        }
    })
}

/// Public read-only OpenAPI 3.1 description of the `/api/v1/open/*` surface.
pub fn document() -> Json<Value> {
    let product_ref = json!({ "$ref": "#/components/schemas/Product" });
    let release_ref = json!({ "$ref": "#/components/schemas/Release" });
    let artifact_ref = json!({ "$ref": "#/components/schemas/Artifact" });
    let product_list_schema = envelope_schema(json!({
        "type": "object",
        "required": ["items"],
        "properties": { "items": { "type": "array", "items": product_ref } }
    }));
    let release_list_schema = envelope_schema(json!({
        "type": "object",
        "required": ["items"],
        "properties": { "items": { "type": "array", "items": release_ref } }
    }));
    let channel_list_schema = envelope_schema(json!({
        "type": "object",
        "required": ["items"],
        "properties": { "items": { "type": "array", "items": { "$ref": "#/components/schemas/Channel" } } }
    }));
    let metrics_schema = envelope_schema(json!({
        "type": "object",
        "required": ["items"],
        "properties": { "items": { "type": "array", "items": { "$ref": "#/components/schemas/MetricsProduct" } } }
    }));

    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AppHub Open API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Scoped Open API for AI assistants and CI: query/create/update product drafts, upload artifacts (one-shot multipart or chunked), create release drafts, publish/yank releases with releases:publish, and publish products with products:publish. Authenticate with `Authorization: Bearer ahk_...`. Unsafe requests may include `Idempotency-Key` (8-128 chars) to safely retry. Successful responses use the envelope { success: true, data, error: null, meta }; errors use { success: false, data: null, error: { code, message, details }, meta }."
        },
        "servers": [{ "url": "/" }],
        "security": [{ "bearerAuth": [] }],
        "components": {
            "securitySchemes": {
                "bearerAuth": { "type": "http", "scheme": "bearer", "bearerFormat": "ahk_*" }
            },
            "parameters": {
                "IdempotencyKey": {
                    "name": "Idempotency-Key",
                    "in": "header",
                    "required": false,
                    "schema": { "type": "string", "minLength": 8, "maxLength": 128 },
                    "description": "Replay the first successful response for 24h when the same key + method + path + body is retried. Different body -> 409 IDEMPOTENCY_CONFLICT."
                }
            },
            "schemas": {
                "Meta": {
                    "type": "object",
                    "properties": {
                        "request_id": { "type": "string" },
                        "pagination": {
                            "type": "object",
                            "properties": {
                                "page": { "type": "integer" },
                                "page_size": { "type": "integer" },
                                "total": { "type": "integer" },
                                "total_pages": { "type": "integer" }
                            }
                        }
                    }
                },
                "Error": {
                    "type": "object",
                    "required": ["code", "message"],
                    "properties": {
                        "code": { "type": "string", "examples": ["VALIDATION_ERROR", "FORBIDDEN", "CONFLICT", "CHECKSUM_MISMATCH", "IDEMPOTENCY_CONFLICT", "RATE_LIMITED"] },
                        "message": { "type": "string" },
                        "details": {}
                    }
                },
                "ErrorResponse": {
                    "type": "object",
                    "required": ["success", "data", "error", "meta"],
                    "properties": {
                        "success": { "type": "boolean", "const": false },
                        "data": { "type": "null" },
                        "error": { "$ref": "#/components/schemas/Error" },
                        "meta": { "$ref": "#/components/schemas/Meta" }
                    }
                },
                "Me": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" },
                        "name": { "type": "string" },
                        "key_prefix": { "type": "string" },
                        "scopes": { "type": "array", "items": { "type": "string" } },
                        "expires_at": { "type": ["integer", "null"] },
                        "last_used_at": { "type": ["integer", "null"] }
                    }
                },
                "MeResponse": envelope_schema(json!({ "$ref": "#/components/schemas/Me" })),
                "ProductCreate": {
                    "type": "object",
                    "required": ["slug", "name", "type"],
                    "properties": {
                        "slug": { "type": "string", "pattern": "^[a-z0-9][a-z0-9-]{1,62}$", "description": "2-63 lowercase letters, digits or hyphens; unique" },
                        "name": { "type": "string", "maxLength": 120 },
                        "type": { "enum": ["firmware", "image", "app", "pc", "cli"] },
                        "summary": { "type": "string", "maxLength": 300 },
                        "description_md": { "type": "string" },
                        "category_id": { "type": ["string", "null"] },
                        "tags": { "type": "array", "items": { "type": "string", "maxLength": 32 }, "maxItems": 20 },
                        "cover_file_id": { "type": ["string", "null"] },
                        "video_file_id": { "type": ["string", "null"] },
                        "video_poster_file_id": { "type": ["string", "null"] },
                        "media": { "type": "array", "items": { "$ref": "#/components/schemas/MediaInput" } }
                    }
                },
                "ProductUpdate": {
                    "type": "object",
                    "description": "All fields optional; omitted fields are kept. Empty string clears nullable file/category fields.",
                    "properties": {
                        "name": { "type": "string", "maxLength": 120 },
                        "type": { "enum": ["firmware", "image", "app", "pc", "cli"] },
                        "summary": { "type": "string", "maxLength": 300 },
                        "description_md": { "type": "string" },
                        "category_id": { "type": ["string", "null"] },
                        "tags": { "type": "array", "items": { "type": "string" } },
                        "cover_file_id": { "type": ["string", "null"] },
                        "video_file_id": { "type": ["string", "null"] },
                        "video_poster_file_id": { "type": ["string", "null"] },
                        "media": { "type": "array", "items": { "$ref": "#/components/schemas/MediaInput" } }
                    }
                },
                "MediaInput": {
                    "type": "object",
                    "required": ["kind", "file_id"],
                    "properties": {
                        "kind": { "enum": ["image", "video"] },
                        "file_id": { "type": "string" },
                        "poster_file_id": { "type": ["string", "null"] },
                        "alt_text": { "type": "string", "maxLength": 200 },
                        "sort_order": { "type": "integer" }
                    }
                },
                "CategoryRef": {
                    "type": "object",
                    "properties": { "id": { "type": "string" }, "slug": { "type": "string" }, "name": { "type": "string" } }
                },
                "Media": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "kind": { "type": "string" }, "file_id": { "type": "string" },
                        "poster_file_id": { "type": ["string", "null"] }, "alt_text": { "type": "string" },
                        "sort_order": { "type": "integer" }, "url": { "type": "string" }, "poster_url": { "type": ["string", "null"] }
                    }
                },
                "RelatedProduct": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "slug": { "type": "string" }, "name": { "type": "string" },
                        "type": { "type": "string" }, "status": { "type": "string" }
                    }
                },
                "Product": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "slug": { "type": "string" }, "name": { "type": "string" },
                        "summary": { "type": "string" }, "description_md": { "type": "string" },
                        "type": { "enum": ["firmware", "image", "app", "pc", "cli"] },
                        "status": { "enum": ["draft", "published", "archived"] },
                        "category_id": { "type": ["string", "null"] }, "category": { "oneOf": [{ "$ref": "#/components/schemas/CategoryRef" }, { "type": "null" }] },
                        "cover_file_id": { "type": ["string", "null"] }, "cover_url": { "type": ["string", "null"] },
                        "video_file_id": { "type": ["string", "null"] }, "video_url": { "type": ["string", "null"] },
                        "video_poster_file_id": { "type": ["string", "null"] }, "video_poster_url": { "type": ["string", "null"] },
                        "featured": { "type": "boolean" }, "featured_rank": { "type": "integer" }, "hidden": { "type": "boolean" },
                        "app_key": { "type": "string", "description": "Client AppKey (ak_*); app_secret is never returned" },
                        "require_client_signature": { "type": "boolean" }, "signing_public_key": { "type": ["string", "null"] },
                        "like_count": { "type": "integer" }, "view_count": { "type": "integer" },
                        "download_count": { "type": "integer" }, "hot_score": { "type": "number" },
                        "published_at": { "type": ["integer", "null"] }, "created_at": { "type": "integer" }, "updated_at": { "type": "integer" },
                        "tags": { "type": "array", "items": { "type": "string" } },
                        "media": { "type": "array", "items": { "$ref": "#/components/schemas/Media" } },
                        "related_products": { "type": "array", "items": { "$ref": "#/components/schemas/RelatedProduct" } }
                    }
                },
                "ProductResponse": envelope_schema(product_ref.clone()),
                "ProductListResponse": product_list_schema,
                "Channel": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "product_id": { "type": "string" }, "slug": { "type": "string" },
                        "name": { "type": "string" }, "description": { "type": "string" }, "is_default": { "type": "boolean" },
                        "sort_order": { "type": "integer" }, "created_at": { "type": "integer" }, "updated_at": { "type": "integer" }
                    }
                },
                "ChannelCreate": {
                    "type": "object",
                    "required": ["slug", "name"],
                    "properties": {
                        "slug": { "type": "string" }, "name": { "type": "string" },
                        "description": { "type": "string" }, "is_default": { "type": "boolean" }, "sort_order": { "type": "integer" }
                    }
                },
                "ChannelResponse": envelope_schema(json!({ "$ref": "#/components/schemas/Channel" })),
                "ChannelListResponse": channel_list_schema,
                "ArtifactInput": {
                    "type": "object",
                    "required": ["name", "kind"],
                    "description": "Provide exactly one of file_id (uploaded file) or url (external http/https link).",
                    "properties": {
                        "file_id": { "type": "string", "description": "Uploaded file id from /open/uploads" },
                        "url": { "type": "string", "format": "uri", "description": "External http/https artifact link; mutually exclusive with file_id" },
                        "name": { "type": "string", "maxLength": 255 },
                        "kind": { "enum": ["installer", "firmware", "image", "archive", "checksum", "signature", "other"] },
                        "signature": { "type": "string", "maxLength": 4096 },
                        "sha256": { "type": "string", "pattern": "^[0-9a-fA-F]{64}$", "description": "Optional checksum for external links; ignored for uploaded files" },
                        "size_bytes": { "type": "integer", "minimum": 0, "description": "Optional size for external links; ignored for uploaded files" },
                        "sort_order": { "type": "integer" }
                    }
                },
                "Artifact": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "file_id": { "type": ["string", "null"] }, "external_url": { "type": ["string", "null"] },
                        "is_external": { "type": "boolean" }, "name": { "type": "string" }, "kind": { "type": "string" },
                        "size_bytes": { "type": "integer" }, "sha256": { "type": "string" }, "signature": { "type": ["string", "null"] },
                        "sort_order": { "type": "integer" }, "download_count": { "type": "integer" }, "file_url": { "type": "string" },
                        "created_at": { "type": "integer" }, "updated_at": { "type": "integer" }
                    }
                },
                "ArtifactResponse": envelope_schema(artifact_ref.clone()),
                "Release": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "product_id": { "type": "string" }, "channel_id": { "type": "string" },
                        "version": { "type": "string" }, "platform": { "type": "string" }, "arch": { "type": "string" },
                        "title": { "type": "string" }, "notes_md": { "type": "string" },
                        "status": { "enum": ["draft", "published", "yanked"] }, "mandatory": { "type": "boolean" },
                        "min_supported_version": { "type": ["string", "null"] }, "rollout_percent": { "type": "integer", "minimum": 0, "maximum": 100 },
                        "published_at": { "type": ["integer", "null"] }, "created_at": { "type": "integer" }, "updated_at": { "type": "integer" },
                        "artifacts": { "type": "array", "items": artifact_ref.clone() }
                    }
                },
                "ReleaseCreate": {
                    "type": "object",
                    "required": ["version", "platform", "arch"],
                    "properties": {
                        "channel": { "type": "string", "description": "Channel slug; defaults to product default channel" },
                        "channel_id": { "type": "string" },
                        "version": { "type": "string", "pattern": "^[0-9]+\\.[0-9]+\\.[0-9]+(-[0-9A-Za-z.-]+)?$", "description": "SemVer without v prefix" },
                        "platform": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,31}[a-z0-9]$|^[a-z0-9]$", "description": "Lowercase platform identifier, e.g. firmware, android, windows" },
                        "arch": { "type": "string", "pattern": "^[a-z0-9][a-z0-9._-]{0,31}[a-z0-9]$|^[a-z0-9]$", "description": "Lowercase architecture identifier, e.g. arm64, x86_64" },
                        "title": { "type": "string", "maxLength": 200 },
                        "notes_md": { "type": "string" },
                        "mandatory": { "type": "boolean", "default": false },
                        "min_supported_version": { "type": "string" },
                        "rollout_percent": { "type": "integer", "minimum": 0, "maximum": 100, "default": 100 },
                        "artifacts": { "type": "array", "items": { "$ref": "#/components/schemas/ArtifactInput" } },
                        "publish": { "type": "boolean", "default": false, "description": "Publish atomically; requires releases:publish and at least one artifact" }
                    }
                },
                "ReleaseUpdate": {
                    "type": "object",
                    "properties": {
                        "title": { "type": "string", "maxLength": 200 },
                        "notes_md": { "type": "string" },
                        "mandatory": { "type": "boolean" },
                        "min_supported_version": { "type": "string" },
                        "rollout_percent": { "type": "integer", "minimum": 0, "maximum": 100 }
                    }
                },
                "ReleaseResponse": envelope_schema(release_ref.clone()),
                "ReleaseListResponse": release_list_schema,
                "UploadInitRequest": {
                    "type": "object",
                    "required": ["filename", "content_type", "size_bytes", "sha256"],
                    "properties": {
                        "filename": { "type": "string", "maxLength": 255 },
                        "content_type": { "type": "string" },
                        "size_bytes": { "type": "integer", "minimum": 1 },
                        "sha256": { "type": "string", "pattern": "^[0-9a-fA-F]{64}$" },
                        "chunk_size": { "type": "integer", "minimum": 1, "maximum": 67108864, "default": 8388608 },
                        "purpose": { "enum": ["image", "video", "artifact", "ad", "other"], "default": "artifact" }
                    }
                },
                "UploadInit": {
                    "type": "object",
                    "properties": {
                        "upload_id": { "type": "string" }, "chunk_size": { "type": "integer" },
                        "total_chunks": { "type": "integer" }, "uploaded_chunks": { "type": "array", "items": { "type": "integer" } },
                        "expires_at": { "type": "integer" }
                    }
                },
                "UploadInitResponse": envelope_schema(json!({ "$ref": "#/components/schemas/UploadInit" })),
                "UploadStatus": {
                    "type": "object",
                    "properties": {
                        "upload_id": { "type": "string" }, "status": { "type": "string" },
                        "chunk_size": { "type": "integer" }, "total_chunks": { "type": "integer" },
                        "uploaded_chunks": { "type": "array", "items": { "type": "integer" } },
                        "expires_at": { "type": "integer" }, "file_id": { "type": ["string", "null"] }
                    }
                },
                "UploadStatusResponse": envelope_schema(json!({ "$ref": "#/components/schemas/UploadStatus" })),
                "FileInfo": {
                    "type": "object",
                    "properties": {
                        "id": { "type": "string" }, "original_name": { "type": "string" }, "content_type": { "type": "string" },
                        "size_bytes": { "type": "integer" }, "sha256": { "type": "string" }, "visibility": { "type": "string" }
                    }
                },
                "UploadResult": {
                    "type": "object",
                    "properties": { "file_id": { "type": "string" }, "file": { "$ref": "#/components/schemas/FileInfo" } }
                },
                "UploadResultResponse": envelope_schema(json!({ "$ref": "#/components/schemas/UploadResult" })),
                "MetricsProduct": {
                    "type": "object",
                    "properties": {
                        "product_id": { "type": "string" }, "name": { "type": "string" },
                        "online": { "type": "integer" }, "installed": { "type": "integer" },
                        "total_installs": { "type": "integer" }, "today_downloads": { "type": "integer" },
                        "today_views": { "type": "integer" }, "today_likes": { "type": "integer" }
                    }
                },
                "MetricsOverviewResponse": metrics_schema
            }
        },
        "paths": {
            "/api/v1/open/me": {
                "get": {
                    "summary": "Show the current API key name, scopes and expiry",
                    "tags": ["key"],
                    "responses": {
                        "200": ok_response("Current key", "MeResponse"),
                        "401": error_response("Missing, invalid, expired or revoked API key"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/products": {
                "get": {
                    "summary": "List products (including drafts)",
                    "tags": ["products"],
                    "parameters": [
                        { "name": "q", "in": "query", "schema": { "type": "string" } },
                        { "name": "slug", "in": "query", "schema": { "type": "string" } },
                        { "name": "type", "in": "query", "schema": { "enum": ["firmware", "image", "app", "pc", "cli"] } },
                        { "name": "status", "in": "query", "schema": { "enum": ["draft", "published", "archived"] } },
                        { "name": "page", "in": "query", "schema": { "type": "integer", "minimum": 1, "default": 1 } },
                        { "name": "page_size", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 } }
                    ],
                    "responses": {
                        "200": ok_response("Product list with pagination meta", "ProductListResponse"),
                        "403": error_response("Missing products:read scope"),
                        "default": error_response("Error")
                    }
                },
                "post": {
                    "summary": "Create a product draft (requires products:write)",
                    "description": "Creates a draft with a default stable channel. Duplicate slug -> 409 CONFLICT with details.existing_product_id.",
                    "tags": ["products"],
                    "parameters": [{ "$ref": "#/components/parameters/IdempotencyKey" }],
                    "requestBody": json_body("ProductCreate"),
                    "responses": {
                        "200": ok_response("Created draft product", "ProductResponse"),
                        "403": error_response("Missing products:write scope"),
                        "409": error_response("Slug already exists"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/products/{id}": {
                "get": {
                    "summary": "Get product detail (requires products:read)",
                    "tags": ["products"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Product", "ProductResponse"),
                        "404": error_response("Product not found"),
                        "default": error_response("Error")
                    }
                },
                "put": {
                    "summary": "Update product fields/media (requires products:write)",
                    "description": "Omitted fields are kept; empty string clears nullable file/category fields. Slug and status cannot be changed here; use the publish endpoint to shelf a product.",
                    "tags": ["products"],
                    "parameters": [path_id("id")],
                    "requestBody": json_body("ProductUpdate"),
                    "responses": {
                        "200": ok_response("Updated product", "ProductResponse"),
                        "403": error_response("Missing products:write scope"),
                        "404": error_response("Product not found"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/products/{id}/publish": {
                "post": {
                    "summary": "Shelf a product (draft or archived)",
                    "description": "Requires products:publish scope and either a cover image or at least one published release. Publishing an already published product is idempotent.",
                    "tags": ["products"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Published product", "ProductResponse"),
                        "403": error_response("Missing products:publish scope"),
                        "404": error_response("Product not found"),
                        "422": error_response("Product lacks cover/release"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/products/{id}/channels": {
                "get": {
                    "summary": "List channels (requires products:read or releases:read)",
                    "tags": ["products"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Channels", "ChannelListResponse"),
                        "404": error_response("Product not found"),
                        "default": error_response("Error")
                    }
                },
                "post": {
                    "summary": "Create a channel (requires channels:write)",
                    "tags": ["products"],
                    "parameters": [path_id("id")],
                    "requestBody": json_body("ChannelCreate"),
                    "responses": {
                        "200": ok_response("Created channel", "ChannelResponse"),
                        "403": error_response("Missing channels:write scope"),
                        "404": error_response("Product not found"),
                        "409": error_response("Channel slug already exists"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/products/{id}/releases": {
                "get": {
                    "summary": "List releases including drafts (requires releases:read)",
                    "tags": ["releases"],
                    "parameters": [
                        path_id("id"),
                        { "name": "channel", "in": "query", "schema": { "type": "string" } },
                        { "name": "channel_id", "in": "query", "schema": { "type": "string" } },
                        { "name": "platform", "in": "query", "schema": { "type": "string" } },
                        { "name": "arch", "in": "query", "schema": { "type": "string" } },
                        { "name": "status", "in": "query", "schema": { "enum": ["draft", "published", "yanked"] } },
                        { "name": "page", "in": "query", "schema": { "type": "integer", "minimum": 1, "default": 1 } },
                        { "name": "page_size", "in": "query", "schema": { "type": "integer", "minimum": 1, "maximum": 100, "default": 20 } }
                    ],
                    "responses": {
                        "200": ok_response("Releases with pagination meta", "ReleaseListResponse"),
                        "default": error_response("Error")
                    }
                },
                "post": {
                    "summary": "Create a release draft (requires releases:write; publish=true also requires releases:publish)",
                    "description": "When publish=true at least one artifact is required and the release is published atomically. Duplicate channel+version+platform+arch -> 409 CONFLICT.",
                    "tags": ["releases"],
                    "parameters": [path_id("id"), { "$ref": "#/components/parameters/IdempotencyKey" }],
                    "requestBody": json_body("ReleaseCreate"),
                    "responses": {
                        "200": ok_response("Created release (draft or published)", "ReleaseResponse"),
                        "403": error_response("Missing releases:write or releases:publish scope"),
                        "404": error_response("Product/channel not found"),
                        "409": error_response("Release already exists"),
                        "422": error_response("Validation error or RELEASE_INCOMPLETE"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/releases/{id}": {
                "get": {
                    "summary": "Get release with artifacts (requires releases:read)",
                    "tags": ["releases"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Release", "ReleaseResponse"),
                        "404": error_response("Release not found"),
                        "default": error_response("Error")
                    }
                },
                "put": {
                    "summary": "Update draft release fields (requires releases:write)",
                    "description": "Only draft releases can be updated; non-draft -> 409 CONFLICT.",
                    "tags": ["releases"],
                    "parameters": [path_id("id")],
                    "requestBody": json_body("ReleaseUpdate"),
                    "responses": {
                        "200": ok_response("Updated release", "ReleaseResponse"),
                        "403": error_response("Missing releases:write scope"),
                        "409": error_response("Non-draft release"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/releases/{id}/artifacts": {
                "post": {
                    "summary": "Attach an artifact to a draft release (requires releases:write)",
                    "description": "Provide either an uploaded file_id or an external http/https url; name and kind are required.",
                    "tags": ["releases"],
                    "parameters": [path_id("id")],
                    "requestBody": json_body("ArtifactInput"),
                    "responses": {
                        "200": ok_response("Created artifact", "ArtifactResponse"),
                        "403": error_response("Missing releases:write scope"),
                        "409": error_response("Release is not a draft"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/releases/{id}/artifacts/{artifact_id}": {
                "delete": {
                    "summary": "Remove an artifact from a draft release (requires releases:write)",
                    "tags": ["releases"],
                    "parameters": [path_id("id"), path_id("artifact_id")],
                    "responses": {
                        "204": { "description": "Artifact removed" },
                        "403": error_response("Missing releases:write scope"),
                        "409": error_response("Release is not a draft"),
                        "404": error_response("Artifact not found"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/releases/{id}/publish": {
                "post": {
                    "summary": "Publish a draft release (requires releases:publish)",
                    "description": "Requires at least one artifact; artifact files become public and client update checks can see the release.",
                    "tags": ["releases"],
                    "parameters": [path_id("id"), { "$ref": "#/components/parameters/IdempotencyKey" }],
                    "responses": {
                        "200": ok_response("Published release", "ReleaseResponse"),
                        "403": error_response("Missing releases:publish scope"),
                        "422": error_response("RELEASE_INCOMPLETE"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/releases/{id}/yank": {
                "post": {
                    "summary": "Yank a published release (requires releases:publish)",
                    "tags": ["releases"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Yanked release", "ReleaseResponse"),
                        "403": error_response("Missing releases:publish scope"),
                        "409": error_response("Only published releases can be yanked"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/uploads": {
                "post": {
                    "summary": "One-shot multipart upload (requires uploads:write)",
                    "description": "Fields: file, purpose=artifact|image|video|ad|other. Default max 256 MiB.",
                    "tags": ["uploads"],
                    "requestBody": {
                        "required": true,
                        "content": { "multipart/form-data": { "schema": {
                            "type": "object", "required": ["file"],
                            "properties": { "file": { "type": "string", "format": "binary" }, "purpose": { "enum": ["artifact", "image", "video", "ad", "other"], "default": "artifact" } }
                        } } }
                    },
                    "responses": {
                        "200": ok_response("file_id and file metadata (SHA-256)", "UploadResultResponse"),
                        "413": error_response("File exceeds one-shot upload limit"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/uploads/init": {
                "post": {
                    "summary": "Initialize chunked upload (requires uploads:write)",
                    "tags": ["uploads"],
                    "requestBody": json_body("UploadInitRequest"),
                    "responses": {
                        "200": ok_response("upload_id, chunk_size, total_chunks, expires_at", "UploadInitResponse"),
                        "422": error_response("Validation error"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/uploads/{id}/chunks/{index}": {
                "put": {
                    "summary": "Upload one chunk as raw bytes (requires uploads:write)",
                    "description": "Content-Type: application/octet-stream; retries overwrite idempotently.",
                    "tags": ["uploads"],
                    "parameters": [path_id("id"), { "name": "index", "in": "path", "required": true, "schema": { "type": "integer", "minimum": 0 } }],
                    "requestBody": { "required": true, "content": { "application/octet-stream": { "schema": { "type": "string", "format": "binary" } } } },
                    "responses": {
                        "204": { "description": "Chunk stored" },
                        "404": error_response("Upload session not found"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/uploads/{id}": {
                "get": {
                    "summary": "Get upload progress (requires uploads:write)",
                    "tags": ["uploads"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "200": ok_response("Upload status", "UploadStatusResponse"),
                        "404": error_response("Upload session not found"),
                        "default": error_response("Error")
                    }
                },
                "delete": {
                    "summary": "Cancel upload and remove temporary chunks (requires uploads:write)",
                    "tags": ["uploads"],
                    "parameters": [path_id("id")],
                    "responses": {
                        "204": { "description": "Cancelled" },
                        "404": error_response("Upload session not found"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/uploads/{id}/complete": {
                "post": {
                    "summary": "Assemble and verify size + SHA-256 (requires uploads:write)",
                    "tags": ["uploads"],
                    "parameters": [path_id("id"), { "$ref": "#/components/parameters/IdempotencyKey" }],
                    "responses": {
                        "200": ok_response("file_id and file metadata", "UploadResultResponse"),
                        "422": error_response("CHECKSUM_MISMATCH or incomplete chunks"),
                        "default": error_response("Error")
                    }
                }
            },
            "/api/v1/open/metrics/overview": {
                "get": {
                    "summary": "Product overview metrics (requires metrics:read)",
                    "tags": ["metrics"],
                    "parameters": [{ "name": "product_id", "in": "query", "schema": { "type": "string" } }],
                    "responses": {
                        "200": ok_response("Metrics overview", "MetricsOverviewResponse"),
                        "403": error_response("Missing metrics:read scope"),
                        "default": error_response("Error")
                    }
                }
            }
        }
    }))
}
