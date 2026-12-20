use apphub_api::counters::flush_views;
use apphub_api::{build_router, AppState};
use apphub_db::models::{NewCategory, NewProduct};
use apphub_db::{now_ms, repo, ConnectOptions, Database, DbAccess, DbTarget, DbValue};
use apphub_storage::LocalStorage;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

struct TestApp {
    app: Router,
    state: AppState,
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
    let mut state = AppState::with_defaults(db, storage, "test", 64 * 1024);
    state.cookie_secure = false;
    TestApp {
        app: build_router(state.clone()),
        state,
        _dir: dir,
    }
}

async fn create_product(state: &AppState, slug: &str, name: &str, product_type: &str) -> String {
    let now = now_ms();
    let id = Uuid::now_v7().to_string();
    let mut db = state.db.clone();
    repo::products::create_product(
        &mut db,
        &NewProduct {
            id: id.clone(),
            slug: slug.to_owned(),
            name: name.to_owned(),
            summary: format!("{name} summary"),
            description_md: String::new(),
            product_type: product_type.to_owned(),
            category_id: None,
            cover_file_id: None,
            video_file_id: None,
            video_poster_file_id: None,
            featured: false,
            featured_rank: 0,
            hidden: false,
            app_key: format!("ak_{slug}"),
            app_secret: "as_test".to_owned(),
            now,
        },
        &[],
    )
    .await
    .expect("create product");
    id
}

async fn create_published_product(
    state: &AppState,
    slug: &str,
    name: &str,
    product_type: &str,
) -> String {
    let id = create_product(state, slug, name, product_type).await;
    let mut db = state.db.clone();
    repo::products::publish_product(&mut db, &id, now_ms())
        .await
        .expect("publish product");
    id
}

async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    visitor: Option<&str>,
    ip: Option<&str>,
) -> axum::response::Response {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "localhost");
    if let Some(visitor) = visitor {
        builder = builder.header("x-visitor-id", visitor);
    }
    if let Some(ip) = ip {
        builder = builder.header("x-forwarded-for", ip);
    }
    app.clone()
        .oneshot(builder.body(Body::empty()).expect("request"))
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

fn visitor(index: u32) -> String {
    format!("0193b8f0-0000-4000-8000-{index:012}")
}

#[tokio::test]
async fn likes_are_idempotent_toggle_and_rate_limited() {
    let test = test_app().await;
    let app = &test.app;
    create_published_product(&test.state, "like-demo", "点赞演示", "firmware").await;
    let v1 = visitor(1);
    let v2 = visitor(2);
    let ip = "198.51.100.10";

    // Missing visitor id -> 422.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/like-demo/like",
        None,
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // First like counts; duplicate like is idempotent.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/like-demo/like",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    assert_eq!(body["data"]["liked"], true);
    assert_eq!(body["data"]["like_count"], 1);

    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/like-demo/like",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    assert_eq!(body["data"]["like_count"], 1);

    // Second visitor increments count.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/like-demo/like",
        Some(&v2),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["like_count"], 2);

    // Detail reflects count and per-visitor liked state.
    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/like-demo",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let detail = body_json(response).await;
    assert_eq!(detail["data"]["like_count"], 2);
    assert_eq!(detail["data"]["liked"], true);

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/like-demo",
        Some(&visitor(3)),
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["liked"], false);

    // Unlike removes once; repeated unlike is idempotent.
    let response = send(
        app,
        Method::DELETE,
        "/api/v1/public/products/like-demo/like",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    assert_eq!(body["data"]["liked"], false);
    assert_eq!(body["data"]["like_count"], 1);

    let response = send(
        app,
        Method::DELETE,
        "/api/v1/public/products/like-demo/like",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["like_count"], 1);

    // Unpublished product returns 404.
    create_product(&test.state, "draft-demo", "草稿产品", "firmware").await;
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/draft-demo/like",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Rate limit: 10 likes per minute per IP; 11th is rejected.
    let limited_ip = "203.0.113.50";
    for index in 100..110 {
        let response = send(
            app,
            Method::POST,
            "/api/v1/public/products/like-demo/like",
            Some(&visitor(index)),
            Some(limited_ip),
        )
        .await;
        assert_eq!(
            response.status(),
            StatusCode::OK,
            "like #{index} should pass"
        );
    }
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/like-demo/like",
        Some(&visitor(110)),
        Some(limited_ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_json(response).await["error"]["code"], "RATE_LIMITED");
}

#[tokio::test]
async fn views_are_deduped_and_flushed() {
    let test = test_app().await;
    let app = &test.app;
    let product_id =
        create_published_product(&test.state, "view-demo", "浏览演示", "firmware").await;
    let v1 = visitor(1);
    let v2 = visitor(2);
    let ip = "198.51.100.20";

    // Missing visitor id -> 422.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/view-demo/view",
        None,
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/view-demo/view",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["counted"], true);

    // Same visitor on the same day is not counted again.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/view-demo/view",
        Some(&v1),
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["counted"], false);

    // Before flush the counter is still buffered in memory.
    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/view-demo",
        None,
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["view_count"], 0);

    flush_views(&test.state).await;

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/view-demo",
        None,
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["view_count"], 1);

    // A second visitor counts, and flush updates both product and hourly metrics.
    let response = send(
        app,
        Method::POST,
        "/api/v1/public/products/view-demo/view",
        Some(&v2),
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["counted"], true);
    flush_views(&test.state).await;

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/view-demo",
        None,
        Some(ip),
    )
    .await;
    assert_eq!(body_json(response).await["data"]["view_count"], 2);

    let mut db = test.state.db.clone();
    let row = db
        .fetch_one(
            "SELECT COALESCE(SUM(views), 0) AS total FROM metrics_hourly WHERE product_id = ?",
            &[DbValue::text(&product_id)],
        )
        .await
        .expect("metrics row");
    assert_eq!(row.i64("total").expect("total"), 2);
}

#[tokio::test]
async fn hot_score_recompute_orders_home_hot() {
    let test = test_app().await;
    let app = &test.app;
    let now = now_ms();

    let fresh_id = create_published_product(&test.state, "hot-fresh", "新作品", "firmware").await;
    let old_id = create_published_product(&test.state, "hot-old", "旧作品", "firmware").await;

    let mut db = test.state.db.clone();
    db.execute(
        "UPDATE products SET like_count = 10, view_count = 0, download_count = 0, published_at = ? \
         WHERE id = ?",
        &[DbValue::int(now), DbValue::text(&fresh_id)],
    )
    .await
    .expect("update fresh");
    db.execute(
        "UPDATE products SET like_count = 1000, view_count = 0, download_count = 0, published_at = ? \
         WHERE id = ?",
        &[
            DbValue::int(now - 100 * 86_400_000),
            DbValue::text(&old_id),
        ],
    )
    .await
    .expect("update old");

    let weights = repo::settings::hot_weights(&mut db).await.expect("weights");
    assert_eq!(weights.like_weight, 5.0);
    let updated = repo::products::recompute_hot_scores(&mut db, &weights, now)
        .await
        .expect("recompute");
    assert_eq!(updated, 2);

    let fresh = repo::products::get_product(&mut db, &fresh_id)
        .await
        .expect("get")
        .expect("fresh");
    let old = repo::products::get_product(&mut db, &old_id)
        .await
        .expect("get")
        .expect("old");
    assert!(fresh.hot_score > old.hot_score);
    assert!(fresh.hot_score > 0.0);

    let response = send(app, Method::GET, "/api/v1/public/home", None, None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let home = body_json(response).await;
    assert_eq!(home["data"]["hot"][0]["slug"], "hot-fresh");
    assert_eq!(home["data"]["hot"][1]["slug"], "hot-old");
    // Latest is ordered by published_at descending.
    assert_eq!(home["data"]["latest"][0]["slug"], "hot-fresh");

    // Settings weights override defaults used by the recompute task.
    repo::settings::upsert_setting(&mut db, "hot.like_weight", "1000", now)
        .await
        .expect("upsert setting");
    let weights = repo::settings::hot_weights(&mut db).await.expect("weights");
    assert_eq!(weights.like_weight, 1000.0);
}

#[tokio::test]
async fn public_catalog_filters_pagination_and_unpublished_hidden() {
    let test = test_app().await;
    let app = &test.app;
    let now = now_ms();
    let mut db = test.state.db.clone();

    let category = repo::categories::create_category(
        &mut db,
        &NewCategory {
            id: "cat-tools".to_owned(),
            slug: "tools".to_owned(),
            name: "工具".to_owned(),
            parent_id: None,
            sort_order: 0,
            now,
        },
    )
    .await
    .expect("category");

    let alpha_id =
        create_published_product(&test.state, "alpha-fw", "Alpha 固件", "firmware").await;
    repo::products::update_product(
        &mut db,
        &alpha_id,
        &apphub_db::models::UpdateProductRow {
            name: "Alpha 固件".to_owned(),
            summary: "固件简介".to_owned(),
            description_md: String::new(),
            product_type: "firmware".to_owned(),
            category_id: Some(category.id.clone()),
            cover_file_id: None,
            video_file_id: None,
            video_poster_file_id: None,
            featured: false,
            featured_rank: 0,
            hidden: false,
            updated_at: now,
        },
    )
    .await
    .expect("update alpha");
    db.execute(
        "UPDATE products SET like_count = 10 WHERE id = ?",
        &[DbValue::text(&alpha_id)],
    )
    .await
    .expect("set likes");

    create_published_product(&test.state, "beta-app", "Beta APP", "app").await;
    create_product(&test.state, "gamma-draft", "Gamma 草稿", "firmware").await;

    // Pagination metadata and sort by likes.
    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?page=1&page_size=1&sort=likes",
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let page1 = body_json(response).await;
    assert_eq!(page1["data"]["items"].as_array().expect("items").len(), 1);
    assert_eq!(page1["data"]["items"][0]["slug"], "alpha-fw");
    assert_eq!(page1["meta"]["pagination"]["total"], 2);
    assert_eq!(page1["meta"]["pagination"]["total_pages"], 2);

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?page=2&page_size=1&sort=likes",
        None,
        None,
    )
    .await;
    let page2 = body_json(response).await;
    assert_eq!(page2["data"]["items"][0]["slug"], "beta-app");

    // Filters: category slug, type, search query; draft never appears.
    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?category=tools",
        None,
        None,
    )
    .await;
    let filtered = body_json(response).await;
    assert_eq!(
        filtered["data"]["items"].as_array().expect("items").len(),
        1
    );
    assert_eq!(filtered["data"]["items"][0]["slug"], "alpha-fw");

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?type=app",
        None,
        None,
    )
    .await;
    let filtered = body_json(response).await;
    assert_eq!(filtered["data"]["items"][0]["slug"], "beta-app");

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?q=alpha",
        None,
        None,
    )
    .await;
    let searched = body_json(response).await;
    assert_eq!(
        searched["data"]["items"].as_array().expect("items").len(),
        1
    );
    assert_eq!(searched["data"]["items"][0]["slug"], "alpha-fw");

    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products/gamma-draft",
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Unknown category slug yields an empty page, not an error.
    let response = send(
        app,
        Method::GET,
        "/api/v1/public/products?category=missing",
        None,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["items"], json!([]));
}
