use apphub_api::{build_router, AppState};
use apphub_db::{ConnectOptions, Database, DbTarget};
use apphub_storage::LocalStorage;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use tempfile::TempDir;
use tower::ServiceExt;

async fn test_app() -> (Router, TempDir) {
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

    let state = AppState {
        db,
        storage,
        version: "test",
        max_body_bytes: 1024 * 1024,
    };
    (build_router(state), dir)
}

async fn get(app: Router, uri: &str) -> axum::response::Response {
    app.oneshot(
        Request::builder()
            .uri(uri)
            .header("host", "localhost")
            .body(Body::empty())
            .expect("request"),
    )
    .await
    .expect("response")
}

async fn body_json(response: axum::response::Response) -> serde_json::Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

#[tokio::test]
async fn health_endpoints_report_ok_and_ready() {
    let (app, _dir) = test_app().await;

    let health = get(app.clone(), "/healthz").await;
    assert_eq!(health.status(), StatusCode::OK);
    assert_eq!(body_json(health).await["status"], "ok");

    let ready = get(app, "/readyz").await;
    assert_eq!(ready.status(), StatusCode::OK);
    assert_eq!(body_json(ready).await["status"], "ready");
}

#[tokio::test]
async fn public_home_uses_response_envelope_and_request_id() {
    let (app, _dir) = test_app().await;
    let response = get(app, "/api/v1/public/home").await;

    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().contains_key("x-request-id"));
    assert!(response.headers().contains_key("content-security-policy"));
    assert_eq!(
        response
            .headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );

    let json = body_json(response).await;
    assert_eq!(json["success"], true);
    assert!(json["data"]["featured"].is_array());
    assert!(json["data"]["latest"].is_array());
    assert!(json["data"]["hot"].is_array());
    assert!(json["meta"]["request_id"].is_string());
}

#[tokio::test]
async fn unknown_api_route_returns_json_404() {
    let (app, _dir) = test_app().await;
    let response = get(app, "/api/v1/does-not-exist").await;

    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let json = body_json(response).await;
    assert_eq!(json["success"], false);
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}

#[tokio::test]
async fn spa_routes_fall_back_to_index_html() {
    let (app, _dir) = test_app().await;
    let response = get(app, "/products/example").await;

    assert_eq!(response.status(), StatusCode::OK);
    let content_type = response
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    assert!(content_type.starts_with("text/html"), "got {content_type}");
}

#[tokio::test]
async fn openapi_skeleton_is_served() {
    let (app, _dir) = test_app().await;
    let response = get(app, "/api/v1/open/openapi.json").await;

    assert_eq!(response.status(), StatusCode::OK);
    let json = body_json(response).await;
    assert_eq!(json["openapi"], "3.1.0");
    assert!(json["components"]["securitySchemes"]["bearerAuth"].is_object());
}
