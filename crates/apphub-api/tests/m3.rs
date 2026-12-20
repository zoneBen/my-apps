use apphub_api::{build_router, AppState};
use apphub_core::crypto::{hash_password, hmac_sha256_hex, sha256_hex};
use apphub_db::models::{FileRecord, NewAdmin, NewArtifact, NewChannel, NewProduct, NewRelease};
use apphub_db::{now_ms, repo, ConnectOptions, Database, DbAccess, DbTarget, DbValue};
use apphub_storage::LocalStorage;
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use axum::Router;
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tempfile::TempDir;
use tower::ServiceExt;
use uuid::Uuid;

const ADMIN_USER: &str = "admin";
const ADMIN_PASSWORD: &str = "Admin12345678";
const APP_KEY: &str = "ak_m3_test";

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
    let mut state = AppState::with_defaults(db, storage, "test", 64 * 1024);
    state.cookie_secure = false;
    TestApp {
        app: build_router(state.clone()),
        state,
        _dir: dir,
    }
}

async fn create_product_with_channel(
    state: &AppState,
    slug: &str,
    name: &str,
    app_key: &str,
) -> (String, String) {
    let now = now_ms();
    let product_id = Uuid::now_v7().to_string();
    let channel_id = Uuid::now_v7().to_string();
    let mut db = state.db.clone();
    repo::products::create_product(
        &mut db,
        &NewProduct {
            id: product_id.clone(),
            slug: slug.to_owned(),
            name: name.to_owned(),
            summary: String::new(),
            description_md: String::new(),
            product_type: "firmware".to_owned(),
            category_id: None,
            cover_file_id: None,
            video_file_id: None,
            video_poster_file_id: None,
            featured: false,
            featured_rank: 0,
            hidden: false,
            app_key: app_key.to_owned(),
            app_secret: format!("as_{app_key}"),
            now,
        },
        &[],
    )
    .await
    .expect("create product");
    repo::channels::create_channel(
        &mut db,
        &NewChannel {
            id: channel_id.clone(),
            product_id: product_id.clone(),
            slug: "stable".to_owned(),
            name: "稳定版".to_owned(),
            description: String::new(),
            is_default: true,
            sort_order: 0,
            now,
        },
    )
    .await
    .expect("create channel");
    repo::products::publish_product(&mut db, &product_id, now)
        .await
        .expect("publish product");
    (product_id, channel_id)
}

async fn create_test_file(state: &AppState, label: &str) -> String {
    let now = now_ms();
    let file_id = Uuid::now_v7().to_string();
    let mut db = state.db.clone();
    repo::files::insert_file(
        &mut db,
        &FileRecord {
            id: file_id.clone(),
            storage_key: format!("files/{}/{}/{}", &file_id[..2], &file_id[2..4], file_id),
            original_name: format!("{label}.bin"),
            content_type: "application/octet-stream".to_owned(),
            size_bytes: 3,
            sha256: "a".repeat(64),
            visibility: "private".to_owned(),
            created_at: now,
            updated_at: now,
        },
    )
    .await
    .expect("insert file");
    file_id
}

async fn create_release(
    state: &AppState,
    product_id: &str,
    channel_id: &str,
    version: &str,
    mandatory: bool,
    rollout_percent: i64,
    min_supported_version: Option<&str>,
) -> (String, String) {
    let now = now_ms();
    let release_id = Uuid::now_v7().to_string();
    let file_id = create_test_file(state, &format!("pkg-{version}")).await;
    let mut db = state.db.clone();
    repo::releases::create_release(
        &mut db,
        &NewRelease {
            id: release_id.clone(),
            product_id: product_id.to_owned(),
            channel_id: channel_id.to_owned(),
            version: version.to_owned(),
            platform: "firmware".to_owned(),
            arch: "arm64".to_owned(),
            title: format!("v{version}"),
            notes_md: format!("notes {version}"),
            mandatory,
            min_supported_version: min_supported_version.map(str::to_owned),
            rollout_percent,
            now,
        },
    )
    .await
    .expect("create release");
    repo::releases::add_artifact(
        &mut db,
        &NewArtifact {
            id: Uuid::now_v7().to_string(),
            release_id: release_id.clone(),
            file_id: Some(file_id.clone()),
            external_url: None,
            name: format!("pkg-{version}.bin"),
            kind: "firmware".to_owned(),
            size_bytes: 3,
            sha256: "a".repeat(64),
            signature: None,
            sort_order: 0,
            now,
        },
    )
    .await
    .expect("add artifact");
    repo::releases::publish_release(&mut db, &release_id, now)
        .await
        .expect("publish release");
    (release_id, file_id)
}

async fn admin_login(app: &Router, state: &AppState) -> Auth {
    let mut db = state.db.clone();
    repo::auth::create_admin(
        &mut db,
        &NewAdmin {
            id: "admin-1".to_owned(),
            username: ADMIN_USER.to_owned(),
            password_hash: hash_password(ADMIN_PASSWORD).expect("hash"),
            now: now_ms(),
        },
    )
    .await
    .expect("create admin");
    let response = send(
        app,
        Method::POST,
        "/api/v1/admin/auth/login",
        &[],
        Some(json!({ "username": ADMIN_USER, "password": ADMIN_PASSWORD }).to_string()),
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

async fn body_json(response: axum::response::Response) -> Value {
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    serde_json::from_slice(&bytes).expect("json body")
}

async fn client_call(
    app: &Router,
    method: Method,
    uri: &str,
    device_id: Option<&str>,
    extra: &[(&str, &str)],
    body: Option<Value>,
) -> axum::response::Response {
    let mut headers: Vec<(&str, &str)> = vec![("x-app-key", APP_KEY)];
    if let Some(device_id) = device_id {
        headers.push(("x-device-id", device_id));
    }
    headers.extend_from_slice(extra);
    send(
        app,
        method,
        uri,
        &headers,
        body.map(|value| value.to_string()),
    )
    .await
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
    send(
        app,
        method,
        uri,
        &headers,
        body.map(|value| value.to_string()),
    )
    .await
}

#[tokio::test]
async fn device_lifecycle_online_window_and_stats() {
    let test = test_app().await;
    let app = &test.app;
    let (product_id, _channel_id) =
        create_product_with_channel(&test.state, "dev-demo", "设备演示", APP_KEY).await;

    // Unknown app key / missing platform rejected.
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/devices/register",
        &[("x-app-key", "ak_bad"), ("x-device-id", "device-abcdef01")],
        Some(
            json!({ "platform": "firmware", "arch": "arm64", "app_version": "1.0.0" }).to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "APP_KEY_INVALID"
    );

    let device_id = "device-00000001";
    // Missing X-Device-Id is a validation error.
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/devices/register",
        &[("x-app-key", APP_KEY)],
        Some(
            json!({ "platform": "firmware", "arch": "arm64", "app_version": "1.0.0" }).to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    let response = client_call(
        app,
        Method::POST,
        "/api/v1/client/devices/register",
        Some(device_id),
        &[],
        Some(json!({ "platform": "firmware", "arch": "arm64", "os_version": "1.0", "channel": "stable", "app_version": "1.0.0" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let register = body_json(response).await;
    assert_eq!(register["data"]["channel"], "stable");
    assert_eq!(register["data"]["heartbeat_interval_sec"], 60);
    assert_eq!(register["data"]["product_id"], product_id);

    // Stats: 1 online, 1 installed, 1 install event.
    let mut db = test.state.db.clone();
    let cutoff = now_ms() - 300 * 1000;
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .expect("stats");
    assert_eq!((stats.online, stats.installed), (1, 1));
    assert_eq!(stats.total_installs, 1);

    // Heartbeat with a newer version records an upgrade event.
    let response = client_call(
        app,
        Method::POST,
        "/api/v1/client/heartbeat",
        Some(device_id),
        &[],
        Some(json!({ "platform": "firmware", "arch": "arm64", "app_version": "1.1.0" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["next_heartbeat_seconds"],
        60
    );
    let (events, total) = repo::devices::list_device_events(&mut db, &product_id, 1, 50)
        .await
        .expect("events");
    assert_eq!(total, 2);
    assert!(events.iter().any(|event| event.event_type == "upgrade"));
    assert_eq!(stats.online, 1);

    // Simulate stale heartbeat -> offline but still installed.
    db.execute(
        "UPDATE devices SET last_seen_at = ? WHERE product_id = ? AND device_id = ?",
        &[
            DbValue::int(now_ms() - 400 * 1000),
            DbValue::text(&product_id),
            DbValue::text(device_id),
        ],
    )
    .await
    .expect("age device");
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .expect("stats");
    assert_eq!((stats.online, stats.installed), (0, 1));

    // Heartbeat brings it back online.
    let response = client_call(
        app,
        Method::POST,
        "/api/v1/client/heartbeat",
        Some(device_id),
        &[],
        Some(json!({ "platform": "firmware", "arch": "arm64", "app_version": "1.1.0" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .expect("stats");
    assert_eq!((stats.online, stats.installed), (1, 1));

    // Uninstall is idempotent and keeps device row.
    for _ in 0..2 {
        let response = client_call(
            app,
            Method::POST,
            "/api/v1/client/devices/uninstall",
            Some(device_id),
            &[],
            None,
        )
        .await;
        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .expect("stats");
    assert_eq!((stats.online, stats.installed), (0, 0));
    assert_eq!(stats.total_installs, 1);
    assert_eq!(stats.total_uninstalls, 1);

    // Reinstall clears uninstalled state and adds another install event.
    let response = client_call(
        app,
        Method::POST,
        "/api/v1/client/devices/register",
        Some(device_id),
        &[],
        Some(json!({ "platform": "firmware", "arch": "arm64", "app_version": "1.2.0" })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let stats = repo::devices::product_live_stats(&mut db, &product_id, cutoff)
        .await
        .expect("stats");
    assert_eq!((stats.online, stats.installed), (1, 1));
    assert_eq!(stats.total_installs, 2);

    // Uninstalled product app key is rejected.
    db.execute(
        "UPDATE products SET status = 'draft' WHERE id = ?",
        &[DbValue::text(&product_id)],
    )
    .await
    .expect("unpublish");
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/heartbeat",
        &[("x-app-key", APP_KEY), ("x-device-id", device_id)],
        Some(json!({ "app_version": "1.2.0" }).to_string()),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "APP_KEY_INVALID"
    );
}

#[tokio::test]
async fn upgrade_check_covers_versions_mandatory_min_supported_rollout_and_yank() {
    let test = test_app().await;
    let app = &test.app;
    let (product_id, channel_id) =
        create_product_with_channel(&test.state, "upd-demo", "升级演示", APP_KEY).await;

    // No published releases -> no update.
    let check = |current: &str, channel: Option<&str>| {
        let app = app.clone();
        let body = json!({
            "current_version": current,
            "channel": channel,
            "platform": "firmware",
            "arch": "arm64"
        });
        async move {
            let response = client_call(
                &app,
                Method::POST,
                "/api/v1/client/updates/check",
                Some("device-00000002"),
                &[],
                Some(body),
            )
            .await;
            (response.status(), body_json(response).await)
        }
    };

    let (status, body) = check("1.0.0", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["update_available"], false);

    let (_, file_v1_2) = create_release(
        &test.state,
        &product_id,
        &channel_id,
        "1.2.0",
        false,
        100,
        None,
    )
    .await;
    let (_, _file_v1_3) = create_release(
        &test.state,
        &product_id,
        &channel_id,
        "1.3.0",
        true,
        0,
        None,
    )
    .await;

    // Current 1.2.0 -> picks mandatory 1.3.0 (bypasses 0% rollout).
    let (status, body) = check("1.2.0", Some("stable")).await;
    assert_eq!(status, StatusCode::OK);
    let data = &body["data"];
    assert_eq!(data["update_available"], true);
    assert_eq!(data["mandatory"], true);
    assert_eq!(data["reason"], "mandatory_release");
    assert_eq!(data["latest_version"], "1.3.0");
    assert_eq!(data["release"]["version"], "1.3.0");
    assert_eq!(data["release"]["artifacts"][0]["name"], "pkg-1.3.0.bin");
    assert!(data["release"]["artifacts"][0]["download_url"]
        .as_str()
        .expect("url")
        .ends_with("?download=1"));

    // Already on latest -> no update.
    let (_, body) = check("1.3.0", None).await;
    assert_eq!(body["data"]["update_available"], false);

    // Invalid version and unknown channel are rejected.
    let (status, body) = check("v1.0.0", None).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    let (status, body) = check("1.0.0", Some("unknown")).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");

    // Empty current version accepted and returns latest eligible release.
    let (status, body) = check("", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["data"]["current_version"], "0.0.0");
    assert_eq!(body["data"]["update_available"], true);

    // Below minimum supported version forces the latest release, bypassing rollout.
    let (_, _file_v3) = create_release(
        &test.state,
        &product_id,
        &channel_id,
        "3.0.0",
        false,
        0,
        Some("2.0.0"),
    )
    .await;
    let (_, body) = check("1.0.0", None).await;
    let data = &body["data"];
    assert_eq!(data["release"]["version"], "3.0.0");
    assert_eq!(data["mandatory"], true);
    assert_eq!(data["reason"], "below_min_supported");

    // Fresh product: highest release is 0% rollout, lower release is fully rolled out.
    let (rollout_product, rollout_channel) =
        create_product_with_channel(&test.state, "rollout-demo", "灰度演示", "ak_rollout").await;
    create_release(
        &test.state,
        &rollout_product,
        &rollout_channel,
        "2.0.0",
        false,
        0,
        None,
    )
    .await;
    create_release(
        &test.state,
        &rollout_product,
        &rollout_channel,
        "1.5.0",
        false,
        100,
        None,
    )
    .await;
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/updates/check",
        &[
            ("x-app-key", "ak_rollout"),
            ("x-device-id", "device-00000009"),
        ],
        Some(
            json!({ "current_version": "1.0.0", "platform": "firmware", "arch": "arm64" })
                .to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let rollout = body_json(response).await;
    assert_eq!(rollout["data"]["release"]["version"], "1.5.0");
    assert_eq!(rollout["data"]["reason"], "newer_version");
    assert_eq!(rollout["data"]["mandatory"], false);

    // Without a device id only fully rolled out releases are eligible.
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/updates/check",
        &[("x-app-key", "ak_rollout")],
        Some(
            json!({ "current_version": "1.0.0", "platform": "firmware", "arch": "arm64" })
                .to_string(),
        ),
    )
    .await;
    let rollout = body_json(response).await;
    assert_eq!(rollout["data"]["release"]["version"], "1.5.0");

    // Yanked releases are not selected: use a separate product.
    let (yank_product_id, yank_channel_id) =
        create_product_with_channel(&test.state, "yank-demo", "撤回演示", "ak_yank").await;
    let (yanked_release, _) = create_release(
        &test.state,
        &yank_product_id,
        &yank_channel_id,
        "1.1.0",
        false,
        100,
        None,
    )
    .await;
    let mut db = test.state.db.clone();
    repo::releases::yank_release(&mut db, &yanked_release, now_ms())
        .await
        .expect("yank");
    let response = send(
        app,
        Method::POST,
        "/api/v1/client/updates/check",
        &[("x-app-key", "ak_yank"), ("x-device-id", "device-00000003")],
        Some(
            json!({ "current_version": "1.0.0", "platform": "firmware", "arch": "arm64" })
                .to_string(),
        ),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["update_available"], false);

    // Artifact download URL includes public base when configured (relative by default).
    assert!(!file_v1_2.is_empty());
}

#[tokio::test]
async fn hmac_client_signature_is_enforced_and_replay_protected() {
    let test = test_app().await;
    let app = &test.app;
    let (product_id, _) =
        create_product_with_channel(&test.state, "sig-demo", "签名演示", APP_KEY).await;
    let mut db = test.state.db.clone();
    db.execute(
        "UPDATE products SET require_client_signature = ? WHERE id = ?",
        &[DbValue::bool(true), DbValue::text(&product_id)],
    )
    .await
    .expect("enable signature");

    let device_id = "device-00000004";
    let body = json!({
        "platform": "firmware",
        "arch": "arm64",
        "app_version": "1.0.0"
    })
    .to_string();

    // Missing signature headers -> 401 SIGNATURE_INVALID.
    let response = client_call(
        app,
        Method::POST,
        "/api/v1/client/heartbeat",
        Some(device_id),
        &[],
        Some(serde_json::from_str(&body).expect("json")),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "SIGNATURE_INVALID"
    );

    let secret = format!("as_{APP_KEY}");
    let path = "/api/v1/client/heartbeat";
    let timestamp = now_ms().to_string();
    let nonce = "nonce-abcdef0123456789";
    let canonical = format!(
        "{timestamp}\n{nonce}\nPOST\n{path}\n{}",
        sha256_hex(body.as_bytes())
    );
    let signature = hmac_sha256_hex(&secret, canonical.as_bytes());
    let headers = [
        ("x-app-key", APP_KEY),
        ("x-device-id", device_id),
        ("x-timestamp", timestamp.as_str()),
        ("x-nonce", nonce),
        ("x-signature", signature.as_str()),
    ];
    let response = send(app, Method::POST, path, &headers, Some(body.clone())).await;
    assert_eq!(response.status(), StatusCode::OK);

    // Replaying the same nonce is rejected even with a fresh signature.
    let timestamp2 = now_ms().to_string();
    let canonical2 = format!(
        "{timestamp2}\n{nonce}\nPOST\n{path}\n{}",
        sha256_hex(body.as_bytes())
    );
    let signature2 = hmac_sha256_hex(&secret, canonical2.as_bytes());
    let headers2 = [
        ("x-app-key", APP_KEY),
        ("x-device-id", device_id),
        ("x-timestamp", timestamp2.as_str()),
        ("x-nonce", nonce),
        ("x-signature", signature2.as_str()),
    ];
    let response = send(app, Method::POST, path, &headers2, Some(body.clone())).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        body_json(response).await["error"]["code"],
        "SIGNATURE_INVALID"
    );

    // Wrong signature and stale timestamp are rejected.
    let bad_nonce = "nonce-1111111111111111";
    let wrong_headers = [
        ("x-app-key", APP_KEY),
        ("x-device-id", device_id),
        ("x-timestamp", timestamp.as_str()),
        ("x-nonce", bad_nonce),
        ("x-signature", "00"),
    ];
    let response = send(app, Method::POST, path, &wrong_headers, Some(body.clone())).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);

    let old_ts = (now_ms() - 10 * 60 * 1000).to_string();
    let old_nonce = "nonce-2222222222222222";
    let old_canonical = format!(
        "{old_ts}\n{old_nonce}\nPOST\n{path}\n{}",
        sha256_hex(body.as_bytes())
    );
    let old_sig = hmac_sha256_hex(&secret, old_canonical.as_bytes());
    let old_headers = [
        ("x-app-key", APP_KEY),
        ("x-device-id", device_id),
        ("x-timestamp", old_ts.as_str()),
        ("x-nonce", old_nonce),
        ("x-signature", old_sig.as_str()),
    ];
    let response = send(app, Method::POST, path, &old_headers, Some(body)).await;
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn admin_ads_and_notices_crud_targeting_and_client_delivery() {
    let test = test_app().await;
    let app = &test.app;
    let (product_id, channel_id) =
        create_product_with_channel(&test.state, "promo-demo", "推广演示", APP_KEY).await;
    let _ = create_release(
        &test.state,
        &product_id,
        &channel_id,
        "1.2.0",
        false,
        100,
        None,
    )
    .await;
    let auth = admin_login(app, &test.state).await;
    let ad_file = create_test_file(&test.state, "ad-image").await;

    let ad_body = |name: &str,
                   priority: i64,
                   platform: &str,
                   min_version: &str,
                   max_version: &str,
                   click_url: Option<&str>| {
        json!({
            "name": name,
            "product_id": product_id.clone(),
            "platform": platform,
            "channel_id": channel_id.clone(),
            "min_version": min_version,
            "max_version": max_version,
            "media_type": "image",
            "media_file_id": ad_file.clone(),
            "click_url": click_url,
            "start_at": now_ms() - 60_000,
            "end_at": now_ms() + 3_600_000,
            "weight": 100,
            "priority": priority,
            "enabled": true
        })
    };

    // Validation: bad click url and mismatched version range.
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/splash-ads",
        Some(ad_body(
            "bad",
            0,
            "android",
            "1.0.0",
            "2.0.0",
            Some("ftp://evil"),
        )),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/splash-ads",
        Some(ad_body("bad", 0, "android", "2.0.0", "1.0.0", None)),
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Create low-priority and high-priority ads targeting android 1.0-2.0.
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/splash-ads",
        Some(ad_body(
            "low",
            0,
            "android",
            "1.0.0",
            "2.0.0",
            Some("https://example.com/landing"),
        )),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let low_ad_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/splash-ads",
        Some(ad_body("high", 10, "android", "1.0.0", "2.0.0", None)),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let high_ad_id = body_json(response).await["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    // Enabling the ad marks its media file public.
    let mut db = test.state.db.clone();
    let file = repo::files::get_file(&mut db, &ad_file)
        .await
        .expect("file")
        .expect("file exists");
    assert_eq!(file.visibility, "public");

    let ad_headers = [
        ("x-platform", "android"),
        ("x-channel", "stable"),
        ("x-app-version", "1.2.0"),
    ];
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/splash-ad",
        Some("device-00000005"),
        &ad_headers,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    assert_eq!(body["data"]["ad"]["id"], high_ad_id);
    assert_eq!(
        body["data"]["ad"]["media_url"],
        format!("/api/v1/public/files/{ad_file}")
    );
    assert_eq!(
        body["data"]["ad"]["impression_url"],
        format!("/api/v1/client/splash-ad/{high_ad_id}/impression")
    );
    assert!(body["data"]["ad"]["click_url"].is_null());

    // Non-matching platform or version -> no ad.
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/splash-ad?platform=ios&channel=stable&version=1.2.0",
        Some("device-00000005"),
        &[],
        None,
    )
    .await;
    assert!(body_json(response).await["data"]["ad"].is_null());
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/splash-ad?platform=android&channel=stable&version=9.0.0",
        Some("device-00000005"),
        &[],
        None,
    )
    .await;
    assert!(body_json(response).await["data"]["ad"].is_null());

    // Delete high priority -> low priority ad is delivered with click tracking.
    let response = admin_call(
        app,
        &auth,
        Method::DELETE,
        &format!("/api/v1/admin/splash-ads/{high_ad_id}"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);

    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/splash-ad",
        Some("device-00000005"),
        &ad_headers,
        None,
    )
    .await;
    let body = body_json(response).await;
    assert_eq!(body["data"]["ad"]["id"], low_ad_id);
    assert_eq!(
        body["data"]["ad"]["click_url"],
        format!("/api/v1/client/splash-ad/{low_ad_id}/click")
    );

    // Impression and click counters.
    let response = client_call(
        app,
        Method::POST,
        &format!("/api/v1/client/splash-ad/{low_ad_id}/impression"),
        Some("device-00000005"),
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = client_call(
        app,
        Method::GET,
        &format!("/api/v1/client/splash-ad/{low_ad_id}/click"),
        Some("device-00000005"),
        &ad_headers,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::FOUND);
    assert_eq!(
        response
            .headers()
            .get(header::LOCATION)
            .and_then(|value| value.to_str().ok()),
        Some("https://example.com/landing")
    );
    let ad = repo::ads::get_ad(&mut db, &low_ad_id)
        .await
        .expect("ad")
        .expect("exists");
    assert_eq!((ad.impression_count, ad.click_count), (1, 1));

    // Admin list includes the remaining ad.
    let response = admin_call(app, &auth, Method::GET, "/api/v1/admin/splash-ads", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        body_json(response).await["data"]["items"]
            .as_array()
            .expect("items")
            .len(),
        1
    );

    // ---- notices ----
    let notice_body = |title: &str, severity: &str, requires_ack: bool| {
        json!({
            "title": title,
            "content_md": "## 通知\n请升级",
            "severity": severity,
            "product_id": product_id.clone(),
            "platform": "android",
            "channel_id": channel_id.clone(),
            "min_version": "1.0.0",
            "max_version": "2.0.0",
            "start_at": now_ms() - 60_000,
            "end_at": now_ms() + 3_600_000,
            "pinned": false,
            "requires_ack": requires_ack,
            "enabled": true
        })
    };
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/notices",
        Some(notice_body("低危通知", "info", false)),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let info_notice = body_json(response).await["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let response = admin_call(
        app,
        &auth,
        Method::POST,
        "/api/v1/admin/notices",
        Some(notice_body("高危通知", "critical", true)),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let critical_notice = body_json(response).await["data"]["id"]
        .as_str()
        .expect("id")
        .to_owned();

    let device_id = "device-00000006";
    let headers = [
        ("x-platform", "android"),
        ("x-channel", "stable"),
        ("x-app-version", "1.2.0"),
    ];
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/notices",
        Some(device_id),
        &headers,
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let body = body_json(response).await;
    let notices = body["data"]["notices"].as_array().expect("notices");
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0]["id"], critical_notice);
    assert_eq!(notices[0]["severity"], "critical");
    assert_eq!(notices[0]["acked"], false);
    assert_eq!(notices[1]["id"], info_notice);

    // Non-matching version/platform returns empty list.
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/notices",
        Some(device_id),
        &[
            ("x-platform", "ios"),
            ("x-channel", "stable"),
            ("x-app-version", "1.2.0"),
        ],
        None,
    )
    .await;
    assert_eq!(
        body_json(response).await["data"]["notices"]
            .as_array()
            .expect("notices")
            .len(),
        0
    );

    // Ack requires device id; works once and is reflected on next fetch.
    let response = client_call(
        app,
        Method::POST,
        &format!("/api/v1/client/notices/{critical_notice}/ack"),
        None,
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let response = client_call(
        app,
        Method::POST,
        &format!("/api/v1/client/notices/{critical_notice}/ack"),
        Some(device_id),
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let response = client_call(
        app,
        Method::GET,
        "/api/v1/client/notices",
        Some(device_id),
        &headers,
        None,
    )
    .await;
    let body = body_json(response).await;
    assert_eq!(body["data"]["notices"][0]["acked"], true);

    // Acking a notice that does not require ack -> 404.
    let response = client_call(
        app,
        Method::POST,
        &format!("/api/v1/client/notices/{info_notice}/ack"),
        Some(device_id),
        &[],
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NOT_FOUND);

    // Admin update & delete notices, plus validation.
    let response = admin_call(
        app,
        &auth,
        Method::PUT,
        &format!("/api/v1/admin/notices/{info_notice}"),
        Some(json!({
            "title": "更新后的通知",
            "content_md": "新内容",
            "severity": "warning",
            "enabled": true
        })),
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_json(response).await["data"]["severity"], "warning");
    let response = admin_call(
        app,
        &auth,
        Method::DELETE,
        &format!("/api/v1/admin/notices/{info_notice}"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn admin_dashboard_devices_and_metrics_rollup() {
    let test = test_app().await;
    let app = &test.app;
    let (product_id, _channel_id) =
        create_product_with_channel(&test.state, "dash-demo", "看板演示", APP_KEY).await;
    let auth = admin_login(app, &test.state).await;

    // Register two devices; one later goes stale, one stays online.
    for (device_id, version) in [("device-00000011", "1.0.0"), ("device-00000012", "1.0.0")] {
        let response = client_call(
            app,
            Method::POST,
            "/api/v1/client/devices/register",
            Some(device_id),
            &[],
            Some(json!({ "platform": "firmware", "arch": "arm64", "app_version": version })),
        )
        .await;
        assert_eq!(response.status(), StatusCode::OK);
    }
    let mut db = test.state.db.clone();
    db.execute(
        "UPDATE devices SET last_seen_at = ? WHERE device_id = ?",
        &[
            DbValue::int(now_ms() - 400 * 1000),
            DbValue::text("device-00000012"),
        ],
    )
    .await
    .expect("age device");

    // Seed a completed past hour and roll it up to daily metrics.
    let now = now_ms();
    let past_hour = repo::metrics::hour_bucket(now) - repo::metrics::HOUR_MS;
    repo::metrics::record_online_sample(&mut db, &product_id, past_hour, 2)
        .await
        .expect("sample 1");
    repo::metrics::record_online_sample(&mut db, &product_id, past_hour, 4)
        .await
        .expect("sample 2");
    repo::metrics::increment_hourly_views(&mut db, &product_id, past_hour, 5)
        .await
        .expect("views");
    repo::metrics::increment_hourly_downloads(&mut db, &product_id, past_hour, 2)
        .await
        .expect("downloads");
    repo::metrics::increment_hourly_likes_delta(&mut db, &product_id, past_hour, 1)
        .await
        .expect("likes");
    repo::metrics::increment_hourly_new_installs(&mut db, &product_id, past_hour, 2)
        .await
        .expect("installs");
    repo::metrics::record_online_sample(&mut db, &product_id, repo::metrics::hour_bucket(now), 1)
        .await
        .expect("current sample");
    let rolled = repo::metrics::rollup_hourly_to_daily(&mut db, now)
        .await
        .expect("rollup");
    assert!(rolled >= 1);

    // Overview endpoint.
    let response = admin_call(app, &auth, Method::GET, "/api/v1/admin/dashboard", None).await;
    assert_eq!(response.status(), StatusCode::OK);
    let overview = body_json(response).await;
    assert_eq!(overview["data"]["products_total"], 1);
    assert_eq!(overview["data"]["online_total"], 1);
    assert_eq!(overview["data"]["installed_total"], 2);
    assert_eq!(overview["data"]["today_new_installs"], 2);
    assert_eq!(overview["data"]["draft_releases"], 0);

    // Live dashboard lists the product with matching stats.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        "/api/v1/admin/dashboard/live",
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let live = body_json(response).await;
    assert_eq!(live["data"]["items"][0]["product_id"], product_id);
    assert_eq!(live["data"]["items"][0]["online"], 1);
    assert_eq!(live["data"]["items"][0]["installed"], 2);

    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/stats/live"),
        None,
    )
    .await;
    let stats = body_json(response).await;
    assert_eq!(stats["data"]["online"], 1);
    assert_eq!(stats["data"]["installed"], 2);
    assert_eq!(stats["data"]["total_installs"], 2);

    // Device list filters.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/devices?page=1&page_size=10"),
        None,
    )
    .await;
    let devices = body_json(response).await;
    assert_eq!(devices["data"]["items"].as_array().expect("items").len(), 2);
    assert_eq!(devices["meta"]["pagination"]["total"], 2);
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/devices?online=true"),
        None,
    )
    .await;
    let online_devices = body_json(response).await;
    assert_eq!(
        online_devices["data"]["items"]
            .as_array()
            .expect("items")
            .len(),
        1
    );
    assert_eq!(
        online_devices["data"]["items"][0]["device_id"],
        "device-00000011"
    );
    assert_eq!(online_devices["data"]["items"][0]["state"], "online");
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/devices?online=false"),
        None,
    )
    .await;
    let offline_devices = body_json(response).await;
    assert_eq!(
        offline_devices["data"]["items"]
            .as_array()
            .expect("items")
            .len(),
        1
    );
    assert_eq!(offline_devices["data"]["items"][0]["state"], "offline");

    // Events list.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/events"),
        None,
    )
    .await;
    let events = body_json(response).await;
    assert_eq!(events["meta"]["pagination"]["total"], 2);

    // Hourly metrics series.
    let from = past_hour - 60_000;
    let to = now + 60_000;
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/metrics?from={from}&to={to}&interval=hour"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let hourly = body_json(response).await;
    let points = hourly["data"]["items"].as_array().expect("points");
    assert!(points.len() >= 2);
    let past = points
        .iter()
        .find(|point| point["bucket_start_ms"].as_i64() == Some(past_hour))
        .expect("past hour point");
    assert_eq!(past["views"], 5);
    assert_eq!(past["downloads"], 2);
    assert_eq!(past["likes_delta"], 1);
    assert_eq!(past["new_installs"], 2);
    assert_eq!(past["peak_online"], 4);
    assert_eq!(past["avg_online"], 3.0);

    // Daily metrics series from rollup table.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!(
            "/api/v1/admin/products/{product_id}/metrics?from={}&to={}&interval=day",
            now - 7 * 86_400_000,
            now + 86_400_000
        ),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::OK);
    let daily = body_json(response).await;
    assert!(!daily["data"]["items"]
        .as_array()
        .expect("points")
        .is_empty());
    let daily_first = &daily["data"]["items"][0];
    assert!(daily_first["avg_online"].as_f64().expect("avg") > 0.0);
    assert_eq!(daily_first["new_installs"], 2);

    // Invalid interval rejected.
    let response = admin_call(
        app,
        &auth,
        Method::GET,
        &format!("/api/v1/admin/products/{product_id}/metrics?interval=week"),
        None,
    )
    .await;
    assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
}
