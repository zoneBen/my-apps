use apphub_api::{build_router, AppState};
use apphub_core::crypto::{hash_password, sha256_hex};
use apphub_db::models::NewAdmin;
use apphub_db::{now_ms, repo, ConnectOptions, Database, DbTarget};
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
    _dir: TempDir,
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

    // Keep JSON body limit small so chunk uploads prove their route override works.
    let mut state = AppState::with_defaults(db, storage, "test", 64 * 1024);
    state.cookie_secure = false;
    state.upload_chunk_size_bytes = 1024 * 1024;
    TestApp {
        app: build_router(state),
        _dir: dir,
    }
}

struct Auth {
    cookie: String,
    csrf: String,
}

async fn login(app: &Router, username: &str, password: &str) -> Auth {
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        None,
        None,
        Some(json!({ "username": username, "password": password })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK, "login should succeed");
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("set-cookie")
        .to_owned();
    let cookie = set_cookie
        .split(';')
        .next()
        .expect("cookie pair")
        .to_owned();
    let json = body_json(response).await;
    let csrf = json["data"]["csrf_token"]
        .as_str()
        .expect("csrf token")
        .to_owned();
    Auth { cookie, csrf }
}

async fn send_json(
    app: &Router,
    method: Method,
    uri: &str,
    cookie: Option<&str>,
    csrf: Option<&str>,
    body: Option<Value>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost");
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    if let Some(csrf) = csrf {
        builder = builder.header("x-csrf-token", csrf);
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
    auth: &Auth,
    body: Vec<u8>,
) -> axum::response::Response {
    let request = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost")
        .header("cookie", &auth.cookie)
        .header("x-csrf-token", &auth.csrf)
        .header("content-type", "application/octet-stream")
        .body(Body::from(body))
        .expect("request");
    app.clone().oneshot(request).await.expect("response")
}

async fn send_get(app: &Router, uri: &str) -> axum::response::Response {
    let request = Request::builder()
        .uri(uri)
        .header("host", "localhost")
        .body(Body::empty())
        .expect("request");
    app.clone().oneshot(request).await.expect("response")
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

fn sample_data(len: usize) -> Vec<u8> {
    (0..len).map(|index| (index % 251) as u8).collect()
}

#[tokio::test]
async fn auth_csrf_and_password_flow() {
    let test = test_app().await;
    let app = &test.app;

    // Protected endpoint without session -> 401.
    let response = send_json(app, Method::GET, "/api/v1/admin/products", None, None, None).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let json = body_json(response).await;
    assert_eq!(json["error"]["code"], "UNAUTHORIZED");

    // Wrong password -> 401.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        None,
        None,
        Some(json!({ "username": ADMIN_USER, "password": "wrong-password-1" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let auth = login(app, ADMIN_USER, ADMIN_PASSWORD).await;

    // GET me works with session cookie.
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/admin/auth/me",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["data"]["admin"]["username"], ADMIN_USER);
    assert_eq!(json["data"]["csrf_token"], auth.csrf);

    // Unsafe request without CSRF token -> 403 CSRF_INVALID.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        None,
        Some(json!({ "slug": "tools", "name": "工具" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(response).await["error"]["code"], "CSRF_INVALID");

    // With CSRF token -> succeeds.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "tools", "name": "工具", "sort_order": 2 })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let category = body_json(response).await;
    assert_eq!(category["data"]["slug"], "tools");

    // Duplicate category slug -> 409.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "tools", "name": "重复" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);

    // Password change: wrong current rejected; valid change invalidates other sessions.
    let other_auth = login(app, ADMIN_USER, ADMIN_PASSWORD).await;
    let response = send_json(
        app,
        Method::PUT,
        "/api/v1/admin/auth/password",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "current_password": "nope-nope-123", "new_password": "NewAdmin123456" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let response = send_json(
        app,
        Method::PUT,
        "/api/v1/admin/auth/password",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "current_password": ADMIN_PASSWORD, "new_password": "NewAdmin123456" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // Other session was revoked.
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/admin/products",
        Some(&other_auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    // Old password fails, new password works.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        None,
        None,
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let new_auth = login(app, ADMIN_USER, "NewAdmin123456").await;

    // Logout revokes the session.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/auth/logout",
        Some(&new_auth.cookie),
        Some(&new_auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/admin/auth/me",
        Some(&new_auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn chunked_upload_checksum_resume_and_cancel() {
    let test = test_app().await;
    let app = &test.app;
    let auth = login(app, ADMIN_USER, ADMIN_PASSWORD).await;

    let data = sample_data(1024 * 1024 + 700 * 1024);
    let sha = sha256_hex(&data);
    let chunk_size = 1024 * 1024;

    // Init upload with two chunks.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/uploads/init",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "filename": "fw-1.3.0.bin",
            "content_type": "application/octet-stream",
            "size_bytes": data.len(),
            "sha256": sha,
            "chunk_size": chunk_size,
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
    assert_eq!(init["data"]["total_chunks"], 2);

    // Wrong chunk length is rejected.
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/admin/uploads/{upload_id}/chunks/0"),
        &auth,
        vec![0u8; 10],
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Upload chunk 0 (1 MiB exceeds the 64 KiB global JSON limit, proving the
    // route-specific body limit applies) and check resume progress.
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/admin/uploads/{upload_id}/chunks/0"),
        &auth,
        data[..chunk_size].to_vec(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/uploads/{upload_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let status = body_json(response).await;
    assert_eq!(status["data"]["uploaded_chunks"], json!([0]));

    // Missing chunk 1 -> complete fails with missing_chunk details.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{upload_id}/complete"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let body = body_json(response).await;
    assert_eq!(body["error"]["details"]["missing_chunk"], 1);

    // Upload remaining chunk, complete, verify idempotency and content.
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/admin/uploads/{upload_id}/chunks/1"),
        &auth,
        data[chunk_size..].to_vec(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{upload_id}/complete"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let completed = body_json(response).await;
    let file_id = completed["data"]["id"]
        .as_str()
        .expect("file id")
        .to_owned();
    assert_eq!(completed["data"]["sha256"], sha);
    assert_eq!(completed["data"]["visibility"], "private");

    // Complete again returns the same file id.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{upload_id}/complete"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["id"], file_id);

    // Admin can download the private file; public cannot.
    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/files/{file_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_bytes(response).await, data);

    let response = send_get(app, &format!("/api/v1/public/files/{file_id}")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Checksum mismatch flow keeps the session retryable and allows cancel.
    let bad_sha = "0".repeat(64);
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/uploads/init",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "filename": "bad.bin",
            "size_bytes": chunk_size,
            "sha256": bad_sha,
            "chunk_size": chunk_size,
            "purpose": "artifact"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let bad_id = body_json(response).await["data"]["upload_id"]
        .as_str()
        .expect("upload id")
        .to_owned();
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/admin/uploads/{bad_id}/chunks/0"),
        &auth,
        sample_data(chunk_size),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{bad_id}/complete"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "CHECKSUM_MISMATCH"
    );
    let response = send_json(
        app,
        Method::DELETE,
        &format!("/api/v1/admin/uploads/{bad_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn product_channels_releases_publish_and_public_download_flow() {
    let test = test_app().await;
    let app = &test.app;
    let auth = login(app, ADMIN_USER, ADMIN_PASSWORD).await;

    // Create a product with tags.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/products",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "fw-demo",
            "name": "演示固件",
            "type": "firmware",
            "summary": "一款演示固件",
            "description_md": "# 演示固件\n\n详细说明",
            "tags": ["Linux", "工具", "linux"],
            "featured": false
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let product = body_json(response).await;
    let product_id = product["data"]["id"]
        .as_str()
        .expect("product id")
        .to_owned();
    assert_eq!(product["data"]["status"], "draft");
    assert_eq!(product["data"]["tags"], json!(["linux", "工具"]));
    assert!(product["data"]["app_key"]
        .as_str()
        .expect("app key")
        .starts_with("ak_"));
    assert!(product.get("app_secret").is_none());

    // Duplicate slug -> 409.
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/products",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "fw-demo", "name": "重复", "type": "firmware" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);

    // Default channel was created automatically.
    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/channels"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let channels = body_json(response).await;
    let stable_id = channels["data"]["items"][0]["id"]
        .as_str()
        .expect("channel id")
        .to_owned();
    assert_eq!(channels["data"]["items"][0]["slug"], "stable");
    assert_eq!(channels["data"]["items"][0]["is_default"], true);

    // Channel default invariants.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/channels"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "beta", "name": "测试版", "is_default": false })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let beta_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("beta id")
        .to_owned();
    // Cannot unset the only default channel.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/channels/{stable_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "stable", "name": "稳定版", "is_default": false })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    // Setting beta as default clears stable default; then beta cannot be deleted.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/channels/{beta_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "beta", "name": "测试版", "is_default": true })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_json(
        app,
        Method::DELETE,
        &format!("/api/v1/admin/channels/{beta_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);
    // Switch default back to stable for the rest of the flow.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/channels/{stable_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "stable", "name": "稳定版", "is_default": true })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // Create an artifact file through the upload API.
    let data = sample_data(1500 * 1024);
    let sha = sha256_hex(&data);
    let chunk_size = 1024 * 1024;
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/uploads/init",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "filename": "fw-demo-1.2.0.bin",
            "content_type": "application/octet-stream",
            "size_bytes": data.len(),
            "sha256": sha,
            "chunk_size": chunk_size,
            "purpose": "artifact"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let upload_id = body_json(response).await["data"]["upload_id"]
        .as_str()
        .expect("upload id")
        .to_owned();
    for (index, chunk) in data.chunks(chunk_size as usize).enumerate() {
        let response = send_raw(
            app,
            Method::PUT,
            &format!("/api/v1/admin/uploads/{upload_id}/chunks/{index}"),
            &auth,
            chunk.to_vec(),
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{upload_id}/complete"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let file_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("file id")
        .to_owned();

    // Invalid semver rejected.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": stable_id,
            "version": "v1.2.0",
            "platform": "firmware",
            "arch": "arm64"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Create release draft with artifact.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": stable_id,
            "version": "1.2.0",
            "platform": "firmware",
            "arch": "arm64",
            "title": "1.2.0 稳定版",
            "notes_md": "## 更新\n- 首个版本",
            "rollout_percent": 100,
            "artifacts": [{
                "file_id": file_id,
                "name": "fw-demo-1.2.0.bin",
                "kind": "firmware"
            }]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let release = body_json(response).await;
    let release_id = release["data"]["id"]
        .as_str()
        .expect("release id")
        .to_owned();
    assert_eq!(release["data"]["status"], "draft");
    assert_eq!(release["data"]["artifacts"][0]["sha256"], sha);

    // Invalid platform/arch values are rejected (must start/end alphanumeric).
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": stable_id,
            "version": "9.9.9",
            "platform": "-",
            "arch": "arm64"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Duplicate version -> 409.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": stable_id,
            "version": "1.2.0",
            "platform": "firmware",
            "arch": "arm64"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::CONFLICT);

    // Draft release with no artifacts cannot be published; draft can be deleted.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": stable_id,
            "version": "2.0.0",
            "platform": "firmware",
            "arch": "arm64"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let empty_release_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("release id")
        .to_owned();
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/releases/{empty_release_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "RELEASE_INCOMPLETE"
    );
    let response = send_json(
        app,
        Method::DELETE,
        &format!("/api/v1/admin/releases/{empty_release_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    // Product cannot be published without cover or published release.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Before release publish, artifact file stays private and public endpoint 404s.
    let response = send_get(app, &format!("/api/v1/public/files/{file_id}")).await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Publish release -> artifact becomes public.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/releases/{release_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "published");

    // Publishing the product now succeeds.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let published = body_json(response).await;
    assert_eq!(published["data"]["status"], "published");
    assert!(published["data"]["published_at"].as_i64().is_some());

    // Public home lists the product.
    let response = send_get(app, "/api/v1/public/home").await;
    assert_eq!(response.status(), StatusCode::OK);
    let home = body_json(response).await;
    assert_eq!(home["data"]["latest"][0]["slug"], "fw-demo");
    assert_eq!(home["data"]["latest"][0]["latest_version"], "1.2.0");
    assert_eq!(home["data"]["latest"][0]["tags"], json!(["linux", "工具"]));

    // Public list search works.
    let response = send_get(
        app,
        "/api/v1/public/products?q=演示&type=firmware&sort=latest",
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let list = body_json(response).await;
    assert_eq!(list["data"]["items"][0]["slug"], "fw-demo");
    assert_eq!(list["meta"]["pagination"]["total"], 1);

    // Public detail.
    let response = send_get(app, "/api/v1/public/products/fw-demo").await;
    assert_eq!(response.status(), StatusCode::OK);
    let detail = body_json(response).await;
    assert_eq!(detail["data"]["name"], "演示固件");
    assert_eq!(detail["data"]["releases_summary"][0]["version"], "1.2.0");

    // Public releases list includes download URL.
    let response = send_get(app, "/api/v1/public/products/fw-demo/releases").await;
    assert_eq!(response.status(), StatusCode::OK);
    let releases = body_json(response).await;
    assert_eq!(releases["data"]["items"][0]["version"], "1.2.0");
    assert_eq!(releases["data"]["items"][0]["channel"], "stable");
    let download_url = releases["data"]["items"][0]["artifacts"][0]["download_url"]
        .as_str()
        .expect("download url")
        .to_owned();
    assert_eq!(
        download_url,
        format!("/api/v1/public/files/{file_id}?download=1")
    );

    // Public file download returns original bytes; Range works; download increments count.
    let response = send_get(app, &format!("/api/v1/public/files/{file_id}")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_bytes(response).await, data);

    let request = Request::builder()
        .uri(format!("/api/v1/public/files/{file_id}"))
        .header("host", "localhost")
        .header("range", "bytes=0-3")
        .body(Body::empty())
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::PARTIAL_CONTENT);
    assert_eq!(body_bytes(response).await, data[..4].to_vec());

    let response = send_get(app, &download_url).await;
    assert_eq!(response.status(), StatusCode::OK);
    let response_admin = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let admin_product = body_json(response_admin).await;
    assert_eq!(admin_product["data"]["download_count"], 1);

    // Hidden product: excluded from home/list, still reachable via direct detail slug or product id.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "演示固件",
            "type": "firmware",
            "summary": "演示简介",
            "description_md": "",
            "hidden": true
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["hidden"], true);

    let response = send_get(app, "/api/v1/public/home").await;
    let home = body_json(response).await;
    assert!(home["data"]["latest"]
        .as_array()
        .expect("latest")
        .iter()
        .all(|item| item["slug"] != "fw-demo"));
    let response = send_get(app, "/api/v1/public/products?q=演示").await;
    let list = body_json(response).await;
    assert_eq!(list["meta"]["pagination"]["total"], 0);
    let response = send_get(app, "/api/v1/public/products/fw-demo").await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_get(app, &format!("/api/v1/public/products/{product_id}")).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["slug"], "fw-demo");
    let response = send_get(app, "/api/v1/public/products/fw-demo/releases").await;
    assert_eq!(response.status(), StatusCode::OK);

    // Unhide restores listing visibility.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "演示固件",
            "type": "firmware",
            "summary": "演示简介",
            "description_md": "",
            "hidden": false
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_get(app, "/api/v1/public/products?q=演示").await;
    assert_eq!(body_json(response).await["meta"]["pagination"]["total"], 1);

    // Open API product publish endpoint: scope required, then idempotent publish.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/unpublish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let read_only_token = create_api_key_token(app, &auth, &["products:read"]).await;
    let response = open_api_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/publish"),
        &read_only_token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        body_json(response).await["error"]["details"]["required_scope"],
        "products:publish"
    );
    // Release publishing alone cannot shelf a product.
    let release_publish_token = create_api_key_token(app, &auth, &["releases:publish"]).await;
    let response = open_api_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/publish"),
        &release_publish_token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(
        body_json(response).await["error"]["details"]["required_scope"],
        "products:publish"
    );
    let publish_token = create_api_key_token(app, &auth, &["products:publish"]).await;
    let response = open_api_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/publish"),
        &publish_token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "published");
    let response = open_api_call(
        app,
        Method::POST,
        &format!("/api/v1/open/products/{product_id}/publish"),
        &publish_token,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // Archived product can be restored to published via admin publish endpoint.
    let response = send_json(
        app,
        Method::DELETE,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(body_json(response).await["data"]["status"], "archived");
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "published");

    // Yank release; public releases endpoint no longer lists it.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/releases/{release_id}/yank"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["status"], "yanked");
    let response = send_get(app, "/api/v1/public/products/fw-demo/releases").await;
    let releases = body_json(response).await;
    assert_eq!(
        releases["data"]["items"].as_array().expect("array").len(),
        0
    );

    // Unpublish hides product from public endpoints.
    let response = send_json(
        app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/unpublish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_get(app, "/api/v1/public/products/fw-demo").await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Settings read/update and audit logs.
    let response = send_json(
        app,
        Method::GET,
        "/api/v1/admin/settings",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["values"]["site.name"],
        "AppHub"
    );

    let response = send_json(
        app,
        Method::PUT,
        "/api/v1/admin/settings",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "values": { "site.name": "Test Hub", "hot.gravity": 2.0 } })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let settings = body_json(response).await;
    assert_eq!(settings["data"]["values"]["site.name"], "Test Hub");
    assert_eq!(settings["data"]["values"]["hot.gravity"], 2.0);

    let response = send_json(
        app,
        Method::GET,
        "/api/v1/admin/audit-logs?page=1&page_size=100",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let audits = body_json(response).await;
    let actions: Vec<String> = audits["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter_map(|item| item["action"].as_str().map(str::to_owned))
        .collect();
    assert!(actions.contains(&"product.create".to_owned()));
    assert!(actions.contains(&"upload.complete".to_owned()));
    assert!(actions.contains(&"release.publish".to_owned()));
    assert!(actions.contains(&"settings.update".to_owned()));
}

#[tokio::test]
async fn product_update_media_and_featured_endpoints() {
    let test = test_app().await;
    let app = &test.app;
    let auth = login(app, ADMIN_USER, ADMIN_PASSWORD).await;

    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/products",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "pc-tool",
            "name": "PC 工具",
            "type": "pc"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let product_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    // Update basic fields and tags.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "PC 工具 Pro",
            "type": "pc",
            "summary": "更新后的简介",
            "description_md": "新详情",
            "tags": ["Windows"],
            "featured": true,
            "featured_rank": 3
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = body_json(response).await;
    assert_eq!(updated["data"]["name"], "PC 工具 Pro");
    assert_eq!(updated["data"]["tags"], json!(["windows"]));
    assert_eq!(updated["data"]["featured"], true);
    assert_eq!(updated["data"]["featured_rank"], 3);

    // Invalid type rejected.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "name": "x", "type": "unknown" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Featured toggle endpoint.
    let response = send_json(
        app,
        Method::PUT,
        &format!("/api/v1/admin/products/{product_id}/featured"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "featured": false, "featured_rank": 0 })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["featured"], false);

    // Archive via DELETE.
    let response = send_json(
        app,
        Method::DELETE,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = send_json(
        app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(body_json(response).await["data"]["status"], "archived");
}

#[tokio::test]
async fn category_management_validation_update_delete_and_product_unlink_flow() {
    let TestApp { app, _dir } = test_app().await;
    let auth = login(&app, ADMIN_USER, ADMIN_PASSWORD).await;

    // Invalid slug / blank name are rejected.
    for payload in [
        json!({ "slug": "Bad Slug", "name": "坏分类" }),
        json!({ "slug": "tools", "name": "   " }),
    ] {
        let response = send_json(
            &app,
            Method::POST,
            "/api/v1/admin/categories",
            Some(&auth.cookie),
            Some(&auth.csrf),
            Some(payload),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Create category.
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "tools", "name": "工具链", "sort_order": 5 })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let created = body_json(response).await;
    let category_id = created["data"]["id"]
        .as_str()
        .expect("category id")
        .to_owned();
    assert_eq!(created["data"]["name"], "工具链");
    assert_eq!(created["data"]["sort_order"], 5);
    assert!(created["data"]["parent_id"].is_null());

    // Create a child category and a grandchild to verify unlimited nesting.
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "sub-tools",
            "name": "子工具",
            "sort_order": 0,
            "parent_id": category_id
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let child = body_json(response).await;
    let child_id = child["data"]["id"].as_str().expect("child id").to_owned();
    assert_eq!(child["data"]["parent_id"], category_id);

    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "sub-tools-deep",
            "name": "孙工具",
            "parent_id": child_id
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let grandchild = body_json(response).await;
    assert_eq!(grandchild["data"]["parent_id"], child_id);

    // Self-parenting, missing parent and moving under a descendant are rejected.
    for payload in [
        json!({ "slug": "tools", "name": "工具链", "parent_id": category_id }),
        json!({ "slug": "tools", "name": "工具链", "parent_id": child_id }),
        json!({ "slug": "tools", "name": "工具链", "parent_id": "missing-parent" }),
    ] {
        let response = send_json(
            &app,
            Method::PUT,
            &format!("/api/v1/admin/categories/{category_id}"),
            Some(&auth.cookie),
            Some(&auth.csrf),
            Some(payload),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // List returns the category.
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let listed = body_json(response).await;
    let root_item = listed["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|item| item["id"] == category_id)
        .expect("root category");
    assert_eq!(root_item["slug"], "tools");
    assert_eq!(
        listed["data"]["items"]
            .as_array()
            .expect("items")
            .iter()
            .filter(|item| item["parent_id"] == category_id)
            .count(),
        1
    );

    // Update category fields.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/categories/{category_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "dev-tools", "name": "开发工具", "sort_order": 1 })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = body_json(response).await;
    assert_eq!(updated["data"]["name"], "开发工具");
    assert_eq!(updated["data"]["slug"], "dev-tools");
    assert_eq!(updated["data"]["sort_order"], 1);

    // Updating a missing category returns 404.
    let response = send_json(
        &app,
        Method::PUT,
        "/api/v1/admin/categories/missing",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "slug": "missing", "name": "不存在" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Product references the category, then deletion clears the reference.
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/products",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "category-demo",
            "name": "分类演示产品",
            "type": "firmware",
            "summary": "分类关联测试",
            "description_md": "分类关联测试",
            "category_id": category_id.clone(),
            "tags": [],
            "featured": false
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let product = body_json(response).await;
    let product_id = product["data"]["id"]
        .as_str()
        .expect("product id")
        .to_owned();
    assert_eq!(product["data"]["category_id"], category_id);

    let response = send_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/admin/categories/{category_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let after = body_json(response).await;
    assert!(after["data"]["category_id"].is_null());

    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/categories",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let listed = body_json(response).await;
    assert_eq!(listed["data"]["items"].as_array().map(Vec::len), Some(2));
    let child_after = listed["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .find(|item| item["id"] == child_id)
        .expect("child remains");
    assert!(child_after["parent_id"].is_null());

    // Deleting again returns 404.
    let response = send_json(
        &app,
        Method::DELETE,
        &format!("/api/v1/admin/categories/{category_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn related_products_and_external_artifact_links_flow() {
    let TestApp { app, _dir } = test_app().await;
    let auth = login(&app, ADMIN_USER, ADMIN_PASSWORD).await;

    // Create three products.
    let mut product_ids = Vec::new();
    for (slug, name) in [
        ("rel-a", "关联产品 A"),
        ("rel-b", "关联产品 B"),
        ("rel-c", "关联产品 C"),
    ] {
        let response = send_json(
            &app,
            Method::POST,
            "/api/v1/admin/products",
            Some(&auth.cookie),
            Some(&auth.csrf),
            Some(json!({
                "slug": slug,
                "name": name,
                "type": "firmware",
                "summary": "关联测试",
                "description_md": ""
            })),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
        let body = body_json(response).await;
        product_ids.push(body["data"]["id"].as_str().expect("product id").to_owned());
    }
    let (a_id, b_id, c_id) = (
        product_ids[0].clone(),
        product_ids[1].clone(),
        product_ids[2].clone(),
    );

    // Update A with duplicate B -> deduplicated; relations are directional.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 A",
            "type": "firmware",
            "related_product_ids": [b_id.clone(), b_id.clone()]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = body_json(response).await;
    let related = updated["data"]["related_products"]
        .as_array()
        .expect("related");
    assert_eq!(related.len(), 1);
    assert_eq!(related[0]["id"], b_id);

    // B does not show A unless B itself selects A.
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let b_body = body_json(response).await;
    assert_eq!(
        b_body["data"]["related_products"].as_array().map(Vec::len),
        Some(0)
    );

    // B independently selects A -> both products can point to each other.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 B",
            "type": "firmware",
            "related_product_ids": [a_id.clone()]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let b_body = body_json(response).await;
    assert_eq!(b_body["data"]["related_products"][0]["id"], a_id);

    // Self relation and unknown product are rejected.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 A",
            "type": "firmware",
            "related_product_ids": [a_id.clone()]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 A",
            "type": "firmware",
            "related_product_ids": ["missing-product"]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Replacing A's outgoing list with C only does not affect C or B's own relation to A.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 A",
            "type": "firmware",
            "related_product_ids": [c_id.clone()]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let updated = body_json(response).await;
    assert_eq!(updated["data"]["related_products"][0]["id"], c_id);
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{c_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let c_body = body_json(response).await;
    assert_eq!(
        c_body["data"]["related_products"].as_array().map(Vec::len),
        Some(0)
    );
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let b_body = body_json(response).await;
    assert_eq!(b_body["data"]["related_products"][0]["id"], a_id);

    // Clearing A removes only A's list; B still points to A.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 A",
            "type": "firmware",
            "related_product_ids": []
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{a_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let a_body = body_json(response).await;
    assert_eq!(
        a_body["data"]["related_products"].as_array().map(Vec::len),
        Some(0)
    );
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let b_body = body_json(response).await;
    assert_eq!(b_body["data"]["related_products"][0]["id"], a_id);

    // Clear B as well.
    let response = send_json(
        &app,
        Method::PUT,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "name": "关联产品 B",
            "type": "firmware",
            "related_product_ids": []
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{b_id}"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    let b_body = body_json(response).await;
    assert_eq!(
        b_body["data"]["related_products"].as_array().map(Vec::len),
        Some(0)
    );

    // Create product for external link artifact tests.
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/products",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "slug": "link-fw",
            "name": "外链固件",
            "type": "firmware",
            "summary": "外链制品测试",
            "description_md": ""
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let created = body_json(response).await;
    let product_id = created["data"]["id"].as_str().expect("id").to_owned();
    let app_key = created["data"]["app_key"]
        .as_str()
        .expect("app key")
        .to_owned();

    let response = send_json(
        &app,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/channels"),
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let channels = body_json(response).await;
    let channel_id = channels["data"]["items"][0]["id"]
        .as_str()
        .expect("channel id")
        .to_owned();

    let sha = "A".repeat(64);
    let external_url = "https://downloads.example.com/fw-1.0.0.bin";
    let response = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/releases"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "channel_id": channel_id,
            "version": "1.0.0",
            "platform": "firmware",
            "arch": "arm64",
            "title": "外链版本",
            "artifacts": [{
                "url": external_url,
                "name": "fw-1.0.0.bin",
                "kind": "firmware",
                "sha256": sha,
                "size_bytes": 12345
            }]
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let release = body_json(response).await;
    let release_id = release["data"]["id"]
        .as_str()
        .expect("release id")
        .to_owned();
    let artifact = &release["data"]["artifacts"][0];
    assert_eq!(artifact["is_external"], true);
    assert_eq!(artifact["external_url"], external_url);
    assert!(artifact["file_id"].is_null());
    assert_eq!(artifact["file_url"], external_url);
    assert_eq!(artifact["sha256"], "a".repeat(64));
    assert_eq!(artifact["size_bytes"], 12345);

    // Invalid artifact sources are rejected.
    for payload in [
        json!({ "name": "bad", "kind": "firmware" }),
        json!({ "file_id": "x", "url": external_url, "name": "bad", "kind": "firmware" }),
        json!({ "url": "ftp://example.com/a", "name": "bad", "kind": "firmware" }),
        json!({ "url": external_url, "name": "bad", "kind": "firmware", "sha256": "xyz" }),
        json!({ "url": external_url, "name": "bad", "kind": "firmware", "size_bytes": -1 }),
    ] {
        let response = send_json(
            &app,
            Method::POST,
            &format!("/api/v1/admin/releases/{release_id}/artifacts"),
            Some(&auth.cookie),
            Some(&auth.csrf),
            Some(payload),
        )
        .await;
        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    // Add another external link artifact without checksum/size.
    let response = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/releases/{release_id}/artifacts"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({
            "url": "https://cdn.example.com/checksums.txt",
            "name": "checksums.txt",
            "kind": "checksum"
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let second_artifact = body_json(response).await;
    assert_eq!(second_artifact["data"]["is_external"], true);
    assert_eq!(second_artifact["data"]["size_bytes"], 0);
    assert_eq!(second_artifact["data"]["sha256"], "");

    // Publish release and product, then public + client endpoints point to the external URL.
    let response = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/releases/{release_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let response = send_json(
        &app,
        Method::POST,
        &format!("/api/v1/admin/products/{product_id}/publish"),
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/public/products/link-fw/releases",
        None,
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let public_releases = body_json(response).await;
    let public_artifact = &public_releases["data"]["items"][0]["artifacts"][0];
    assert_eq!(public_artifact["is_external"], true);
    assert_eq!(public_artifact["download_url"], external_url);

    let update_request = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/client/updates/check")
        .header("host", "localhost")
        .header("x-app-key", app_key.as_str())
        .header("x-device-id", "device-link-0001")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "current_version": "0.9.0",
                "platform": "firmware",
                "arch": "arm64"
            })
            .to_string(),
        ))
        .expect("request");
    let response = app.clone().oneshot(update_request).await.expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let update = body_json(response).await;
    assert_eq!(update["data"]["update_available"], true);
    assert_eq!(
        update["data"]["release"]["artifacts"][0]["download_url"],
        external_url
    );
}

async fn create_api_key_token(app: &Router, auth: &Auth, scopes: &[&str]) -> String {
    let response = send_json(
        app,
        Method::POST,
        "/api/v1/admin/api-keys",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "name": "test-open-key", "scopes": scopes })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    body_json(response).await["data"]["token"]
        .as_str()
        .expect("api key token")
        .to_owned()
}

async fn open_api_call(
    app: &Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> axum::response::Response {
    let authorization = format!("Bearer {token}");
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost")
        .header("authorization", authorization);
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

async fn raw_json_request(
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

#[tokio::test]
async fn login_lockout_mfa_audit_and_export_flow() {
    let TestApp { app, _dir } = test_app().await;

    // Five failed logins from the same client IP trigger a 429 lock.
    for attempt in 1..=5 {
        let response = raw_json_request(
            &app,
            Method::POST,
            "/api/v1/admin/auth/login",
            &[("x-forwarded-for", "203.0.113.50")],
            Some(json!({ "username": ADMIN_USER, "password": "WrongPass12345" })),
        )
        .await;
        if attempt < 5 {
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        } else {
            assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        }
    }
    let response = raw_json_request(
        &app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[("x-forwarded-for", "203.0.113.50")],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);

    // A different client IP can still log in; admin responses are not cached.
    let auth = login(&app, ADMIN_USER, ADMIN_PASSWORD).await;
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/auth/me",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(
        response
            .headers()
            .get("cache-control")
            .and_then(|value| value.to_str().ok()),
        Some("no-store")
    );

    // Failed login attempts are recorded in the audit log and exportable as CSV.
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/audit-logs?action=auth.login_failed&page=1&page_size=20",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let audits = body_json(response).await;
    assert!(audits["data"]["items"].as_array().expect("items").len() >= 5);
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/audit-logs/export?action=auth.login_failed",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/csv")));
    let csv = String::from_utf8_lossy(&body_bytes(response).await).to_string();
    assert!(csv.contains("auth.login_failed"));

    // Audit filters support resource type and time range.
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/audit-logs?resource_type=admin&page=1&page_size=20",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let filtered = body_json(response).await;
    assert!(filtered["data"]["items"]
        .as_array()
        .expect("items")
        .iter()
        .all(|item| item["resource_type"] == "admin"));

    // MFA setup + enable requires a valid TOTP code; subsequent logins require the code.
    let response = send_json(
        &app,
        Method::GET,
        "/api/v1/admin/auth/mfa",
        Some(&auth.cookie),
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["enabled"], false);

    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/auth/mfa/setup",
        Some(&auth.cookie),
        Some(&auth.csrf),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let setup = body_json(response).await;
    let secret = setup["data"]["secret"].as_str().expect("secret").to_owned();
    assert!(setup["data"]["otpauth_uri"]
        .as_str()
        .expect("uri")
        .starts_with("otpauth://totp/"));
    let code = apphub_core::totp::totp_code(&secret, apphub_db::now_ms()).expect("code");
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/auth/mfa/enable",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "code": code })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["enabled"], true);

    let response = raw_json_request(
        &app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(response).await["error"]["code"], "MFA_REQUIRED");

    let response = raw_json_request(
        &app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD, "totp_code": "000000" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(body_json(response).await["error"]["code"], "MFA_INVALID");

    let code = apphub_core::totp::totp_code(&secret, apphub_db::now_ms()).expect("code");
    let response = raw_json_request(
        &app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD, "totp_code": code })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["admin"]["username"],
        ADMIN_USER
    );

    // Disable MFA using the current password.
    let response = send_json(
        &app,
        Method::POST,
        "/api/v1/admin/auth/mfa/disable",
        Some(&auth.cookie),
        Some(&auth.csrf),
        Some(json!({ "password": ADMIN_PASSWORD })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["enabled"], false);
}
