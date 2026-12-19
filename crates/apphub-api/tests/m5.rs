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

    let mut state = AppState::with_defaults(db, storage, "test", 1024 * 1024);
    state.cookie_secure = false;
    TestApp {
        app: build_router(state),
        _dir: dir,
    }
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    headers: &[(&str, &str)],
    body: Option<String>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost");
    for (name, value) in headers {
        builder = builder.header(*name, *value);
    }
    let body = match body {
        Some(text) => {
            builder = builder.header("content-type", "application/json");
            Body::from(text)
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
    body: Vec<u8>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost")
        .header("content-type", "application/octet-stream");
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

struct Auth {
    cookie: String,
    csrf: String,
}

async fn login(app: &Router, extra_headers: &[(&str, &str)]) -> Auth {
    let mut builder = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/admin/auth/login")
        .header("host", "localhost")
        .header("content-type", "application/json");
    for (name, value) in extra_headers {
        builder = builder.header(*name, *value);
    }
    let request = builder
        .body(Body::from(
            json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD }).to_string(),
        ))
        .expect("request");
    let response = app.clone().oneshot(request).await.expect("login");
    assert_eq!(response.status(), StatusCode::OK, "login should succeed");
    let set_cookie = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .expect("set-cookie")
        .to_owned();
    assert!(set_cookie.contains("HttpOnly"));
    assert!(set_cookie.contains("SameSite=Lax"));
    let cookie = set_cookie
        .split(';')
        .next()
        .expect("cookie pair")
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

#[tokio::test]
async fn security_headers_origin_checks_and_cookie_flags() {
    let test = test_app().await;
    let app = &test.app;

    // Security headers are applied to responses.
    let response = send(app, Method::GET, "/api/v1/public/home", &[], None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let headers = response.headers();
    assert_eq!(
        headers
            .get("x-content-type-options")
            .and_then(|value| value.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        headers
            .get("x-frame-options")
            .and_then(|value| value.to_str().ok()),
        Some("DENY")
    );
    let csp = headers
        .get("content-security-policy")
        .and_then(|value| value.to_str().ok())
        .expect("csp");
    assert!(csp.contains("default-src 'self'"));
    assert!(csp.contains("object-src 'none'"));
    assert!(csp.contains("frame-ancestors 'none'"));
    assert!(headers.contains_key("x-request-id"));
    assert!(headers.contains_key("referrer-policy"));

    // Cross-origin login request is rejected before checking credentials.
    let response = send(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[("origin", "https://evil.example")],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD }).to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(response).await["error"]["code"], "CSRF_INVALID");

    // Same-origin login succeeds and sets a hardened cookie.
    let auth = login(app, &[("origin", "http://localhost")]).await;

    // Unsafe admin request with valid CSRF but cross-origin Origin is rejected.
    let response = send(
        app,
        Method::POST,
        "/api/v1/admin/categories",
        &[
            ("cookie", auth.cookie.as_str()),
            ("x-csrf-token", auth.csrf.as_str()),
            ("origin", "https://evil.example"),
        ],
        Some(json!({ "slug": "blocked", "name": "拒绝" }).to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(body_json(response).await["error"]["code"], "CSRF_INVALID");

    // Same-origin unsafe request with CSRF succeeds.
    let response = send(
        app,
        Method::POST,
        "/api/v1/admin/categories",
        &[
            ("cookie", auth.cookie.as_str()),
            ("x-csrf-token", auth.csrf.as_str()),
            ("origin", "http://localhost"),
        ],
        Some(json!({ "slug": "allowed", "name": "允许" }).to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);

    // Unauthorized response does not leak internal implementation details.
    let response = send(
        app,
        Method::GET,
        "/api/v1/admin/products/does-not-exist",
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body = body_json(response).await;
    let message = body["error"]["message"].as_str().expect("message");
    assert!(!message.contains("sqlx"));
    assert!(!message.contains("crates"));
}

async fn upload_media(
    app: &Router,
    auth: &Auth,
    purpose: &str,
    filename: &str,
    content_type: &str,
    data: &[u8],
) -> axum::response::Response {
    let sha = sha256_hex(data);
    let response = send(
        app,
        Method::POST,
        "/api/v1/admin/uploads/init",
        &[
            ("cookie", auth.cookie.as_str()),
            ("x-csrf-token", auth.csrf.as_str()),
        ],
        Some(
            json!({
                "filename": filename,
                "content_type": content_type,
                "size_bytes": data.len(),
                "sha256": sha,
                "chunk_size": 1024 * 1024,
                "purpose": purpose
            })
            .to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let init = body_json(response).await;
    let upload_id = init["data"]["upload_id"]
        .as_str()
        .expect("upload id")
        .to_owned();
    let response = send_raw(
        app,
        Method::PUT,
        &format!("/api/v1/admin/uploads/{upload_id}/chunks/0"),
        &[
            ("cookie", auth.cookie.as_str()),
            ("x-csrf-token", auth.csrf.as_str()),
        ],
        data.to_vec(),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    send(
        app,
        Method::POST,
        &format!("/api/v1/admin/uploads/{upload_id}/complete"),
        &[
            ("cookie", auth.cookie.as_str()),
            ("x-csrf-token", auth.csrf.as_str()),
        ],
        None,
    )
    .await
}

fn png_bytes() -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    bytes.extend_from_slice(&[0u8; 120]);
    bytes
}

fn mp4_bytes() -> Vec<u8> {
    let mut bytes = vec![0x00, 0x00, 0x00, 0x18];
    bytes.extend_from_slice(b"ftypmp42");
    bytes.extend_from_slice(&[0u8; 120]);
    bytes
}

#[tokio::test]
async fn media_uploads_are_validated_by_magic_bytes() {
    let test = test_app().await;
    let app = &test.app;
    let auth = login(app, &[]).await;

    // Disguised HTML as PNG is rejected.
    let fake_html = b"<html><script>alert('xss')</script></html>".repeat(4);
    let response = upload_media(app, &auth, "image", "evil.png", "image/png", &fake_html).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "VALIDATION_ERROR"
    );

    // Valid PNG succeeds and its content type is normalized from magic bytes
    // (even though the client declared image/jpeg).
    let png = png_bytes();
    let response = upload_media(app, &auth, "image", "cover.jpg", "image/jpeg", &png).await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    assert_eq!(body["data"]["content_type"], "image/png");
    assert_eq!(body["data"]["sha256"], sha256_hex(&png));

    // Invalid video is rejected; valid MP4 is accepted.
    let fake_video = b"not a real video file at all.................................................................................";
    let response = upload_media(app, &auth, "video", "fake.mp4", "video/mp4", fake_video).await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let mp4 = mp4_bytes();
    let response = upload_media(app, &auth, "video", "clip.mp4", "video/mp4", &mp4).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["content_type"],
        "video/mp4"
    );

    // Artifact uploads are not restricted by media magic checks.
    let artifact = b"arbitrary firmware payload bytes";
    let response = upload_media(
        app,
        &auth,
        "artifact",
        "fw.bin",
        "application/octet-stream",
        artifact,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["content_type"],
        "application/octet-stream"
    );
}
