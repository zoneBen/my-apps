use apphub_api::{build_router, AppState};
use apphub_core::crypto::{hash_password, sha256_hex};
use apphub_db::models::NewAdmin;
use apphub_db::{now_ms, repo, ConnectOptions, Database, DbAccess, DbTarget, DbValue};
use apphub_storage::LocalStorage;
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;

const ADMIN_USER: &str = "admin";
const ADMIN_PASSWORD: &str = "Admin12345678";

struct TestApp {
    app: Router,
    state: AppState,
    _dir: TempDir,
}

struct Auth {
    cookie: String,
    csrf: String,
}

async fn test_app() -> TestApp {
    let dir = tempfile::tempdir().expect("tempdir");
    let db = Database::connect(
        &DbTarget::SqlitePath(dir.path().join("data").join("apphub.db")),
        ConnectOptions {
            max_connections: 4,
            auto_migrate: true,
        },
    )
    .await
    .expect("connect db");
    let storage = LocalStorage::new(dir.path().join("data"));
    storage.ensure_dirs().await.expect("storage dirs");

    let mut db_for_admin = db.clone();
    repo::auth::create_admin(
        &mut db_for_admin,
        &NewAdmin {
            id: "admin-1".to_owned(),
            username: ADMIN_USER.to_owned(),
            password_hash: hash_password(ADMIN_PASSWORD).expect("hash"),
            now: now_ms(),
        },
    )
    .await
    .expect("create admin");

    let mut state = AppState::with_defaults(db, storage, "test", 1024 * 1024);
    state.cookie_secure = false;
    TestApp {
        app: build_router(state.clone()),
        state,
        _dir: dir,
    }
}

async fn send_json(
    app: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(value) => {
            builder = builder.header("content-type", "application/json");
            Body::from(value.to_string())
        }
        None => Body::empty(),
    };
    app.clone()
        .oneshot(builder.body(body).expect("request"))
        .await
        .expect("response")
}

async fn send_raw(
    app: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    content_type: &str,
    body: Vec<u8>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost")
        .header("content-type", content_type);
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    app.clone()
        .oneshot(builder.body(Body::from(body)).expect("request"))
        .await
        .expect("response")
}

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

async fn body_bytes(response: axum::response::Response) -> Vec<u8> {
    response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes()
        .to_vec()
}

async fn admin_login(app: &Router) -> Auth {
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("cookie")
        .split(';')
        .next()
        .expect("pair")
        .to_owned();
    let json = body_json(response).await;
    Auth {
        cookie,
        csrf: json["data"]["csrf_token"]
            .as_str()
            .expect("csrf")
            .to_owned(),
    }
}

async fn admin_call(
    app: &Router,
    auth: &Auth,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> axum::response::Response {
    let headers = [
        ("cookie", auth.cookie.as_str()),
        ("x-csrf-token", auth.csrf.as_str()),
    ];
    send_json(app, method, uri, &headers, body).await
}

async fn create_key(
    app: &Router,
    auth: &Auth,
    name: &str,
    scopes: &[&str],
) -> (String, String, Value) {
    let response = admin_call(
        app,
        auth,
        Method::POST,
        "/api/v1/admin/api-keys",
        Some(json!({ "name": name, "scopes": scopes, "expires_at": now_ms() + 7 * 86_400_000 })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    let token = body["data"]["token"].as_str().expect("token").to_owned();
    let key_id = body["data"]["api_key"]["id"]
        .as_str()
        .expect("key id")
        .to_owned();
    (token, key_id, body["data"]["api_key"].clone())
}

async fn open_call(
    app: &Router,
    method: Method,
    uri: &str,
    token: &str,
    extra: &[(&str, &str)],
    body: Option<Value>,
) -> axum::response::Response {
    let auth_header = format!("Bearer {token}");
    let mut headers: Vec<(&str, &str)> = vec![("authorization", auth_header.as_str())];
    headers.extend_from_slice(extra);
    send_json(app, method, uri, &headers, body).await
}

fn multipart_body(
    boundary: &str,
    purpose: &str,
    filename: &str,
    content_type: &str,
    data: &[u8],
) -> Vec<u8> {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"purpose\"\r\n\r\n{purpose}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    body
}

async fn multipart_upload(
    app: &Router,
    token: &str,
    purpose: &str,
    filename: &str,
    content_type: &str,
    data: &[u8],
) -> axum::response::Response {
    let boundary = "----apphubtestboundary123";
    let body = multipart_body(boundary, purpose, filename, content_type, data);
    let auth_header = format!("Bearer {token}");
    send_raw(
        app,
        Method::POST,
        "/api/v1/open/uploads",
        &[("authorization", auth_header.as_str())],
        &format!("multipart/form-data; boundary={boundary}"),
        body,
    )
    .await
}

#[tokio::test]
async fn api_key_lifecycle_and_scope_enforcement() {
    let test = test_app().await;
    let app = &test.app;
    let auth = admin_login(app).await;

    // Initial list is empty; invalid scope rejected.
    let response = admin_call(app, &auth, Method::GET, "/api/v1/admin/api-keys", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["items"], json!([]));

    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/api-keys",
        Some(json!({ "name": "bad", "scopes": ["admin:all"] })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Create draft preset key.
    let (draft_token, draft_key_id, draft_key) = create_key(
        app,
        &auth,
        "AI 上传（仅草稿）",
        &[
            "products:read",
            "products:write",
            "channels:write",
            "uploads:write",
            "releases:read",
            "releases:write",
        ],
    )
    .await;
    assert!(draft_token.starts_with("ahk_"));
    assert_eq!(draft_token.len(), 47);
    assert_eq!(draft_key["key_prefix"], draft_token[..12]);
    assert_eq!(draft_key["scopes"].as_array().expect("scopes").len(), 6);
    assert!(draft_key.get("key_hash").is_none());
    assert!(draft_key.get("token").is_none());

    // List never exposes the token or hash.
    let response = admin_call(app, &auth, Method::GET, "/api/v1/admin/api-keys", None).await;
    let raw = String::from_utf8_lossy(&body_json_raw(response).await).to_string();
    assert!(!raw.contains(&draft_token));
    assert!(!raw.contains("key_hash"));

    // /open/me works with bearer token; missing or invalid token is rejected.
    let response = open_call(app, Method::GET, "/api/v1/open/me", &draft_token, &[], None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let me = body_json(response).await;
    assert_eq!(me["data"]["name"], "AI 上传（仅草稿）");
    assert_eq!(me["data"]["key_prefix"], draft_token[..12]);

    let response = send_json(app, Method::GET, "/api/v1/open/me", &[], None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/open/me",
        &[("authorization", "Bearer ahk_invalid-token-value")],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(response).await["error"]["code"], "UNAUTHORIZED");

    // Create product and a draft release with the draft-scope key.
    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/products",
        &draft_token,
        &[],
        Some(json!({ "slug": "scope-fw", "name": "作用域固件", "type": "firmware" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let product = body_json(response).await;
    let product_id = product["data"]["id"].as_str().expect("id").to_owned();
    assert_eq!(product["data"]["status"], "draft");

    let response = open_call(
        app,
        Method::GET,
        &format!("/api/v1/open/products/{product_id}/channels"),
        &draft_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let channel_slug = body_json(response).await["data"]["items"][0]["slug"]
        .as_str()
        .expect("channel")
        .to_owned();
    assert_eq!(channel_slug, "stable");

    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &draft_token,
        &[],
        Some(json!({
            "version": "1.0.0",
            "platform": "firmware",
            "arch": "arm64"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let release = body_json(response).await;
    let release_id = release["data"]["id"].as_str().expect("release").to_owned();
    assert_eq!(release["data"]["status"], "draft");

    // Draft-scope key cannot publish via endpoint -> 403 with required scope.
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/releases/{release_id}/publish"),
        &draft_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let body = body_json(response).await;
    assert_eq!(body["error"]["code"], "FORBIDDEN");
    assert_eq!(
        body["error"]["details"]["required_scope"],
        "releases:publish"
    );

    // Draft-scope key cannot publish inline (publish=true) and creates no release.
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &draft_token,
        &[],
        Some(json!({
            "channel": "stable",
            "version": "9.9.9",
            "platform": "firmware",
            "arch": "arm64",
            "publish": true,
            "artifacts": []
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        body_json(response).await["error"]["details"]["required_scope"],
        "releases:publish"
    );
    let response = open_call(
        app,
        Method::GET,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &draft_token,
        &[],
        None,
    )
    .await;
    let releases = body_json(response).await;
    assert_eq!(releases["meta"]["pagination"]["total"], 1);

    // Key with only products:read cannot create channels or uploads.
    let (readonly_token, readonly_key_id, _) =
        create_key(app, &auth, "只读", &["products:read"]).await;
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/channels"),
        &readonly_token,
        &[],
        Some(json!({ "slug": "beta", "name": "测试版" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        body_json(response).await["error"]["details"]["required_scope"],
        "channels:write"
    );
    let response = multipart_upload(
        app,
        &readonly_token,
        "artifact",
        "a.bin",
        "application/octet-stream",
        b"abc",
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);

    // Audit logs record API key actions.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        "/api/v1/admin/audit-logs?actor_type=api_key&page_size=100",
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let audits = body_json(response).await;
    let actions: Vec<&str> = audits["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["action"].as_str())
        .collect();
    assert!(actions.contains(&"product.create"));
    assert!(actions.contains(&"release.create"));

    // Revoking a key takes effect immediately and is idempotent.
    let response = admin_call(
        app,
        &auth,
        Method::DELETE,
        &format!("/api/v1/admin/api-keys/{draft_key_id}"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = open_call(app, Method::GET, "/api/v1/open/me", &draft_token, &[], None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = admin_call(
        app,
        &auth,
        Method::DELETE,
        &format!("/api/v1/admin/api-keys/{draft_key_id}"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = admin_call(
        app,
        &auth,
        Method::PUT,
        &format!("/api/v1/admin/api-keys/{draft_key_id}"),
        Some(json!({ "name": "revoked", "scopes": ["products:read"] })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let _ = readonly_key_id;

    // Expired keys are rejected.
    let mut db = test.state.db.clone();
    db.execute(
        "UPDATE api_keys SET expires_at = ? WHERE id = ?",
        &[
            DbValue::int(now_ms() - 1_000),
            DbValue::text(&readonly_key_id),
        ],
    )
    .await
    .expect("expire key");
    let response = open_call(
        app,
        Method::GET,
        "/api/v1/open/me",
        &readonly_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // Restore readonly key for a scope check on metrics endpoint.
    db.execute(
        "UPDATE api_keys SET expires_at = ? WHERE id = ?",
        &[
            DbValue::int(now_ms() + 86_400_000),
            DbValue::text(&readonly_key_id),
        ],
    )
    .await
    .expect("restore key");
    let response = open_call(
        app,
        Method::GET,
        "/api/v1/open/metrics/overview",
        &readonly_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        body_json(response).await["error"]["details"]["required_scope"],
        "metrics:read"
    );
}

async fn body_json_raw(response: axum::response::Response) -> Vec<u8> {
    response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes()
        .to_vec()
}

#[tokio::test]
async fn ai_upload_draft_human_publish_and_idempotency_flow() {
    let test = test_app().await;
    let app = &test.app;
    let admin = admin_login(app).await;
    let draft_scopes = [
        "products:read",
        "products:write",
        "channels:write",
        "uploads:write",
        "releases:read",
        "releases:write",
    ];
    let (draft_token, _draft_key_id, _) = create_key(app, &admin, "AI 上传", &draft_scopes).await;
    let publish_scopes = [
        "products:read",
        "products:write",
        "channels:write",
        "uploads:write",
        "releases:read",
        "releases:write",
        "releases:publish",
        "metrics:read",
    ];
    let (publish_token, _publish_key_id, _) =
        create_key(app, &admin, "AI 自动发布", &publish_scopes).await;

    // OpenAPI document is public and describes the open endpoints.
    let response = send_json(app, Method::GET, "/api/v1/open/openapi.json", &[], None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let doc = body_json(response).await;
    assert_eq!(doc["openapi"], "3.1.0");
    assert!(doc["paths"]["/api/v1/open/products"]["post"].is_object());
    assert!(doc["paths"]["/api/v1/open/uploads"]["post"].is_object());
    assert!(doc["paths"]["/api/v1/open/products/{id}/publish"]["post"].is_object());
    assert!(doc["components"]["schemas"]["ProductCreate"].is_object());
    assert!(doc["components"]["schemas"]["ReleaseCreate"].is_object());
    assert!(doc["components"]["schemas"]["ErrorResponse"].is_object());
    assert!(
        doc["paths"]["/api/v1/open/products"]["post"]["responses"]["200"]["content"].is_object()
    );
    assert!(
        doc["paths"]["/api/v1/open/products/{id}"]["put"]["requestBody"]["content"].is_object()
    );

    // Idempotent product creation.
    let create_body = json!({
        "slug": "ai-fw",
        "name": "AI 上传固件",
        "type": "firmware",
        "summary": "由 AI 助手创建",
        "tags": ["AI", "Firmware"]
    });
    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/products",
        &draft_token,
        &[("idempotency-key", "idem-product-001")],
        Some(create_body.clone()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let product = body_json(response).await;
    let product_id = product["data"]["id"].as_str().expect("id").to_owned();
    assert_eq!(product["data"]["status"], "draft");
    assert_eq!(product["data"]["tags"], json!(["ai", "firmware"]));

    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/products",
        &draft_token,
        &[("idempotency-key", "idem-product-001")],
        Some(create_body.clone()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["id"], product_id);

    // Same idempotency key with a different body -> 409 IDEMPOTENCY_CONFLICT.
    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/products",
        &draft_token,
        &[("idempotency-key", "idem-product-001")],
        Some(json!({ "slug": "ai-fw", "name": "changed", "type": "firmware" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "IDEMPOTENCY_CONFLICT"
    );

    // Without idempotency key the same slug conflicts with existing_product_id.
    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/products",
        &draft_token,
        &[],
        Some(create_body),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    let conflict = body_json(response).await;
    assert_eq!(
        conflict["error"]["details"]["existing_product_id"],
        product_id
    );

    // Update product and create a beta channel.
    let response = open_call(
        app,
        Method::PUT,
        &format!("/api/v1/open/products/{product_id}"),
        &draft_token,
        &[],
        Some(json!({ "summary": "更新后的简介", "tags": ["ai"] })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = body_json(response).await;
    assert_eq!(updated["data"]["summary"], "更新后的简介");
    assert_eq!(updated["data"]["tags"], json!(["ai"]));

    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/channels"),
        &draft_token,
        &[],
        Some(json!({ "slug": "beta", "name": "测试版", "is_default": false })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // One-shot multipart upload returns file_id + metadata.
    let artifact_data = b"ai-artifact-binary-1.0.0-payload".repeat(4);
    let artifact_sha = sha256_hex(&artifact_data);
    let response = multipart_upload(
        app,
        &draft_token,
        "artifact",
        "fw-1.0.0.bin",
        "application/octet-stream",
        &artifact_data,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let uploaded = body_json(response).await;
    let file_id = uploaded["data"]["file_id"]
        .as_str()
        .expect("file id")
        .to_owned();
    assert_eq!(uploaded["data"]["file"]["sha256"], artifact_sha);
    assert_eq!(uploaded["data"]["file"]["visibility"], "private");
    assert_eq!(uploaded["data"]["file"]["size_bytes"], artifact_data.len());

    // One-shot media magic validation: fake PNG rejected, real PNG accepted.
    let response = multipart_upload(
        app,
        &draft_token,
        "image",
        "evil.png",
        "image/png",
        b"<html><script>alert(1)</script></html>",
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    png.extend_from_slice(&[0u8; 32]);
    let response =
        multipart_upload(app, &draft_token, "image", "cover.png", "image/jpeg", &png).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["file"]["content_type"],
        "image/png"
    );

    // Chunked upload over the Open API.
    let chunk_data = b"chunked-artifact-payload-2.0.0".repeat(2);
    let chunk_sha = sha256_hex(&chunk_data);
    let response = open_call(
        app,
        Method::POST,
        "/api/v1/open/uploads/init",
        &draft_token,
        &[],
        Some(json!({
            "filename": "fw-2.0.0.bin",
            "content_type": "application/octet-stream",
            "size_bytes": chunk_data.len(),
            "sha256": chunk_sha,
            "chunk_size": 1024 * 1024,
            "purpose": "artifact"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let init = body_json(response).await;
    let upload_id = init["data"]["upload_id"]
        .as_str()
        .expect("upload id")
        .to_owned();
    assert_eq!(init["data"]["total_chunks"], 1);
    let auth_header = format!("Bearer {draft_token}");
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/open/uploads/{upload_id}/chunks/0"),
        &[("authorization", auth_header.as_str())],
        "application/octet-stream",
        chunk_data.clone(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = open_call(
        app,
        Method::GET,
        &format!("/api/v1/open/uploads/{upload_id}"),
        &draft_token,
        &[],
        None,
    )
    .await;
    let status = body_json(response).await;
    assert_eq!(status["data"]["uploaded_chunks"], json!([0]));
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/uploads/{upload_id}/complete"),
        &draft_token,
        &[("idempotency-key", "idem-complete-001")],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let completed = body_json(response).await;
    let file_id2 = completed["data"]["file_id"]
        .as_str()
        .expect("file id")
        .to_owned();
    assert_eq!(completed["data"]["file"]["sha256"], chunk_sha);

    // Create release draft with both artifacts; repeat with same idempotency key.
    let release_body = json!({
        "channel": "stable",
        "version": "1.0.0",
        "platform": "firmware",
        "arch": "arm64",
        "title": "1.0.0 正式版",
        "notes_md": "## 更新\n- AI 上传",
        "mandatory": false,
        "rollout_percent": 100,
        "artifacts": [
            { "file_id": file_id, "name": "fw-1.0.0.bin", "kind": "firmware" },
            { "file_id": file_id2, "name": "fw-2.0.0.bin", "kind": "archive" }
        ]
    });
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &draft_token,
        &[("idempotency-key", "idem-release-001")],
        Some(release_body.clone()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let release = body_json(response).await;
    let release_id = release["data"]["id"]
        .as_str()
        .expect("release id")
        .to_owned();
    assert_eq!(release["data"]["status"], "draft");
    assert_eq!(
        release["data"]["artifacts"]
            .as_array()
            .expect("artifacts")
            .len(),
        2
    );
    assert_eq!(release["data"]["artifacts"][0]["sha256"], artifact_sha);

    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &draft_token,
        &[("idempotency-key", "idem-release-001")],
        Some(release_body),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["id"], release_id);

    // Files remain private until published.
    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/public/files/{file_id}"),
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Human administrator publishes the release and then the product.
    let response = admin_call(
        app,
        &admin,
        Method::POST,
        &format!("/api/v1/admin/releases/{release_id}/publish"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "published");

    let response = admin_call(
        app,
        &admin,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/publish"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // Public site and download now expose the release.
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/public/products/ai-fw/releases",
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let releases = body_json(response).await;
    assert_eq!(releases["data"]["items"][0]["version"], "1.0.0");
    let download_url = releases["data"]["items"][0]["artifacts"][0]["download_url"]
        .as_str()
        .expect("download url")
        .to_owned();
    let response = send_json(app, Method::GET, &download_url, &[], None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_bytes(response).await, artifact_data);

    // Publishing-capable AI key publishes a new release atomically (publish=true).
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/releases"),
        &publish_token,
        &[("idempotency-key", "idem-release-002")],
        Some(json!({
            "channel": "stable",
            "version": "1.0.1",
            "platform": "firmware",
            "arch": "arm64",
            "title": "1.0.1",
            "publish": true,
            "artifacts": [
                { "file_id": file_id2, "name": "fw-1.0.1.bin", "kind": "firmware" }
            ]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let published = body_json(response).await;
    let release2_id = published["data"]["id"]
        .as_str()
        .expect("release id")
        .to_owned();
    assert_eq!(published["data"]["status"], "published");

    let response = open_call(
        app,
        Method::GET,
        "/api/v1/public/products/ai-fw/releases",
        &draft_token,
        &[],
        None,
    )
    .await;
    let releases = body_json(response).await;
    let versions: Vec<&str> = releases["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["version"].as_str())
        .collect();
    assert!(versions.contains(&"1.0.1"));

    // Yank via Open API removes it from public releases.
    let response = open_call(
        app,
        Method::POST,
        &format!("/api/v1/open/releases/{release2_id}/yank"),
        &publish_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "yanked");
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/public/products/ai-fw/releases",
        &[],
        None,
    )
    .await;
    let releases = body_json(response).await;
    let versions: Vec<&str> = releases["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["version"].as_str())
        .collect();
    assert!(!versions.contains(&"1.0.1"));

    // Metrics overview available with metrics:read.
    let response = open_call(
        app,
        Method::GET,
        &format!("/api/v1/open/metrics/overview?product_id={product_id}"),
        &publish_token,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let overview = body_json(response).await;
    assert_eq!(overview["data"]["items"][0]["product_id"], product_id);
    assert_eq!(overview["data"]["items"][0]["slug"], "ai-fw");
}
