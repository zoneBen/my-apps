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

/// Public read-only OpenAPI 3.1 description of the `/api/v1/open/*` surface.
pub fn document() -> Json<Value> {
    Json(json!({
        "openapi": "3.1.0",
        "info": {
            "title": "AppHub Open API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Scoped Open API for AI assistants and CI: query/create product drafts, upload artifacts (one-shot multipart or chunked), create release drafts, and publish when the key has the releases:publish scope. Authenticate with `Authorization: Bearer ahk_...`. Unsafe requests may include `Idempotency-Key` (8-128 chars) to safely retry."
        },
        "servers": [{ "url": "/" }],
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
            }
        },
        "security": [{ "bearerAuth": [] }],
        "paths": {
            "/api/v1/open/me": {
                "get": {
                    "summary": "Show the current API key name, scopes and expiry",
                    "tags": ["key"],
                    "responses": { "200": { "description": "Current key" } }
                }
            },
            "/api/v1/open/products": {
                "get": {
                    "summary": "List products (including drafts); filter by q, slug, type, status; page/page_size",
                    "tags": ["products"],
                    "responses": { "200": { "description": "Product list with pagination meta" } }
                },
                "post": {
                    "summary": "Create a product draft (requires products:write); creates default stable channel; duplicate slug -> 409 with details.existing_product_id",
                    "tags": ["products"],
                    "parameters": [{ "$ref": "#/components/parameters/IdempotencyKey" }],
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": {
                            "type": "object",
                            "required": ["slug", "name", "type"],
                            "properties": {
                                "slug": { "type": "string" },
                                "name": { "type": "string" },
                                "type": { "enum": ["firmware", "image", "app", "pc", "cli"] },
                                "summary": { "type": "string" },
                                "description_md": { "type": "string" },
                                "category_id": { "type": "string" },
                                "tags": { "type": "array", "items": { "type": "string" } }
                            }
                        } } }
                    },
                    "responses": { "200": { "description": "Created draft product" } }
                }
            },
            "/api/v1/open/products/{id}": {
                "get": { "summary": "Get product detail", "tags": ["products"], "responses": { "200": { "description": "Product" } } },
                "put": {
                    "summary": "Update product fields/media (requires products:write); omitted fields are kept, empty string clears nullable file/category fields",
                    "tags": ["products"],
                    "responses": { "200": { "description": "Updated product" } }
                }
            },
            "/api/v1/open/products/{id}/publish": {
                "post": {
                    "summary": "Publish (shelf) a product (draft or archived); requires releases:publish and either a cover image or at least one published release",
                    "tags": ["products"],
                    "responses": { "200": { "description": "Published product" }, "403": { "description": "Missing releases:publish scope" }, "422": { "description": "Product lacks cover/release" } }
                }
            },
            "/api/v1/open/products/{id}/channels": {
                "get": { "summary": "List channels (requires products:read or releases:read)", "tags": ["products"], "responses": { "200": { "description": "Channels" } } },
                "post": { "summary": "Create a channel (requires channels:write)", "tags": ["products"], "responses": { "200": { "description": "Created channel" } } }
            },
            "/api/v1/open/products/{id}/releases": {
                "get": { "summary": "List releases including drafts (requires releases:read)", "tags": ["releases"], "responses": { "200": { "description": "Releases" } } },
                "post": {
                    "summary": "Create a release draft with optional artifacts; publish=true additionally requires releases:publish and publishes atomically (artifacts required)",
                    "tags": ["releases"],
                    "parameters": [{ "$ref": "#/components/parameters/IdempotencyKey" }],
                    "requestBody": {
                        "required": true,
                        "content": { "application/json": { "schema": {
                            "type": "object",
                            "required": ["version", "platform", "arch"],
                            "properties": {
                                "channel": { "type": "string", "description": "Channel slug; defaults to product default channel" },
                                "channel_id": { "type": "string" },
                                "version": { "type": "string", "description": "SemVer without v prefix" },
                                "platform": { "type": "string" },
                                "arch": { "type": "string" },
                                "title": { "type": "string" },
                                "notes_md": { "type": "string" },
                                "mandatory": { "type": "boolean" },
                                "min_supported_version": { "type": "string" },
                                "rollout_percent": { "type": "integer", "minimum": 0, "maximum": 100 },
                                "artifacts": { "type": "array", "items": {
                                    "type": "object",
                                    "required": ["name", "kind"],
                                    "description": "Provide exactly one of file_id (uploaded file) or url (external http/https link)",
                                    "properties": {
                                        "file_id": { "type": "string", "description": "Uploaded file id from /open/uploads" },
                                        "url": { "type": "string", "description": "External http/https artifact link; mutually exclusive with file_id" },
                                        "name": { "type": "string" },
                                        "kind": { "enum": ["installer", "firmware", "image", "archive", "checksum", "signature", "other"] },
                                        "signature": { "type": "string" },
                                        "sha256": { "type": "string", "description": "Optional 64-char hex checksum for external links" },
                                        "size_bytes": { "type": "integer", "minimum": 0, "description": "Optional size for external links" }
                                    }
                                } },
                                "publish": { "type": "boolean", "default": false }
                            }
                        } } }
                    },
                    "responses": { "200": { "description": "Release (draft or published)" } }
                }
            },
            "/api/v1/open/releases/{id}": {
                "get": { "summary": "Get release with artifacts", "tags": ["releases"], "responses": { "200": { "description": "Release" } } },
                "put": { "summary": "Update draft release fields (requires releases:write); non-draft -> 409", "tags": ["releases"], "responses": { "200": { "description": "Updated release" } } }
            },
            "/api/v1/open/releases/{id}/artifacts": {
                "post": { "summary": "Attach an artifact to a draft release (requires releases:write): either uploaded file_id or external url", "tags": ["releases"], "responses": { "200": { "description": "Artifact" } } }
            },
            "/api/v1/open/releases/{id}/artifacts/{artifact_id}": {
                "delete": { "summary": "Remove an artifact from a draft release (requires releases:write)", "tags": ["releases"], "responses": { "204": { "description": "Removed" } } }
            },
            "/api/v1/open/releases/{id}/publish": {
                "post": {
                    "summary": "Publish a draft release (requires releases:publish); requires at least one artifact",
                    "tags": ["releases"],
                    "parameters": [{ "$ref": "#/components/parameters/IdempotencyKey" }],
                    "responses": { "200": { "description": "Published release" }, "403": { "description": "Missing releases:publish scope" } }
                }
            },
            "/api/v1/open/releases/{id}/yank": {
                "post": { "summary": "Yank a published release (requires releases:publish)", "tags": ["releases"], "responses": { "200": { "description": "Yanked release" } } }
            },
            "/api/v1/open/uploads": {
                "post": {
                    "summary": "One-shot multipart upload (requires uploads:write); fields: file, purpose=artifact|image|video|ad|other; max 256MiB by default",
                    "tags": ["uploads"],
                    "requestBody": { "required": true, "content": { "multipart/form-data": { "schema": {
                        "type": "object", "required": ["file"],
                        "properties": { "file": { "type": "string", "format": "binary" }, "purpose": { "type": "string" } }
                    } } } },
                    "responses": { "200": { "description": "file_id and file metadata (SHA-256)" } }
                }
            },
            "/api/v1/open/uploads/init": {
                "post": { "summary": "Init chunked upload {filename, content_type, size_bytes, sha256, chunk_size?, purpose} (requires uploads:write)", "tags": ["uploads"], "responses": { "200": { "description": "upload_id, chunk_size, total_chunks" } } }
            },
            "/api/v1/open/uploads/{id}/chunks/{index}": {
                "put": { "summary": "Upload one chunk as raw bytes (application/octet-stream); retries overwrite idempotently", "tags": ["uploads"], "responses": { "204": { "description": "Chunk stored" } } }
            },
            "/api/v1/open/uploads/{id}": {
                "get": { "summary": "Get upload progress (uploaded_chunks)", "tags": ["uploads"], "responses": { "200": { "description": "Upload status" } } },
                "delete": { "summary": "Cancel upload and remove temporary chunks", "tags": ["uploads"], "responses": { "204": { "description": "Cancelled" } } }
            },
            "/api/v1/open/uploads/{id}/complete": {
                "post": {
                    "summary": "Assemble and verify size + SHA-256; returns file_id (idempotent)",
                    "tags": ["uploads"],
                    "parameters": [{ "$ref": "#/components/parameters/IdempotencyKey" }],
                    "responses": { "200": { "description": "file_id and file metadata" } }
                }
            },
            "/api/v1/open/metrics/overview": {
                "get": { "summary": "Product overview metrics (online/installed/today totals); requires metrics:read", "tags": ["metrics"], "responses": { "200": { "description": "Metrics overview" } } }
            }
        }
    }))
}
