use std::sync::Arc;
use std::time::Duration;

use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;

use devbox::build_router;
use devbox::config::AppConfig;
use devbox::db::init_memory_pool;
use devbox::jobs::runner::JobRunner;
use devbox::logs::{LogLevel, LogStore, DEFAULT_LOG_CAPACITY};
use devbox::secrets::SecretStore;
use devbox::state::AppState;
use devbox::temp_manager::TempManager;
use devbox::tools::file_utils::rename::FileUndoStore;
use devbox::tools::network::lan_drop::LanDropManager;

async fn setup_test_app() -> (axum::Router, tempfile::TempDir) {
    let tmp = tempfile::tempdir().expect("create tempdir");
    let db = init_memory_pool().await.expect("init memory db");
    let temp = Arc::new(TempManager::new(
        tmp.path().join("tmp"),
        Duration::from_secs(3600),
    ));
    temp.ensure_dir().await.expect("ensure temp dir");

    let config = Arc::new(AppConfig {
        host: "127.0.0.1".to_string(),
        port: 3000,
        data_dir: tmp.path().to_path_buf(),
        db_path: tmp.path().join("devbox.db"),
        temp_dir: tmp.path().join("tmp"),
        temp_ttl_secs: 3600,
        static_dir: None,
        open_browser: false,
    });

    let lan_drop = Arc::new(LanDropManager::new(Arc::clone(&temp)));
    let jobs = Arc::new(JobRunner::new(db.clone(), Arc::clone(&temp)));
    let logs = Arc::new(LogStore::new(DEFAULT_LOG_CAPACITY));

    let state = AppState {
        db,
        http: reqwest::Client::new(),
        temp,
        lan_drop,
        jobs,
        logs,
        file_undo: Arc::new(FileUndoStore::new()),
        secrets: SecretStore::in_memory(),
        config,
    };

    (build_router(state), tmp)
}

async fn send_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let builder = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(json_body) => builder
            .header("content-type", "application/json")
            .body(Body::from(json_body.to_string()))
            .expect("build json request"),
        None => builder.body(Body::empty()).expect("build empty request"),
    };

    let response = app.clone().oneshot(request).await.expect("oneshot request");
    let status = response.status();
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect response body")
        .to_bytes();

    let parsed = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).expect("parse response json")
    };

    (status, parsed)
}

#[tokio::test]
async fn health_and_tools_endpoints_return_expected_metadata() {
    let (app, _tmp) = setup_test_app().await;

    let (status, body) = send_json(&app, Method::GET, "/api/health", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
    assert_eq!(body["bind"], "127.0.0.1:3000");

    let (status, tools) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(status, StatusCode::OK);
    let arr = tools.as_array().expect("tools array");
    assert!(arr
        .iter()
        .any(|t| t["id"] == "discovery-inbox" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "hash-encoding" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "jwt-inspector" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "qr" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "formatters" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "image-tools" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "port-inspector" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "lan-drop" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "ai-settings" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "youtube-media" && t["status"] == "active"));
    assert!(arr
        .iter()
        .any(|t| t["id"] == "pdf-docx" && t["status"] == "active"));
}

#[tokio::test]
async fn inbox_crud_validation_dedup_and_fts5_search() {
    let (app, _tmp) = setup_test_app().await;

    // Reject unsafe schemes.
    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox",
        Some(json!({ "url": "javascript:alert(1)" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Save GitHub repo manually without external HTTP call.
    let (status, created) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox",
        Some(json!({
            "url": "https://github.com/tokio-rs/axum/",
            "tags": ["Rust", "Web"],
            "notes": "Ergonomic router crate",
            "auto_enrich": false
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    assert_eq!(created["url"], "https://github.com/tokio-rs/axum");
    assert_eq!(created["category"], "repo");
    assert_eq!(created["status"], "inbox");
    assert_eq!(created["tags"], json!(["rust", "web"]));

    let item_id = created["id"].as_str().expect("item id").to_string();

    // Duplicate URL (without trailing slash) returns 409 Conflict.
    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox",
        Some(json!({
            "url": "https://github.com/tokio-rs/axum",
            "auto_enrich": false
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Search via FTS5 including punctuation.
    let (status, search_res) =
        send_json(&app, Method::GET, "/api/tools/inbox?q=tokio-rs/axum", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(search_res["items"].as_array().expect("items").len(), 1);
    assert_eq!(search_res["counts"]["inbox"], 1);

    // Update status, tags, and notes; verify FTS5 updates via trigger.
    let (status, updated) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/tools/inbox/{item_id}"),
        Some(json!({
            "status": "trying",
            "notes": "Check tower middleware layering",
            "tags": ["rust", "axum"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(updated["status"], "trying");

    let (status, search_updated) =
        send_json(&app, Method::GET, "/api/tools/inbox?q=middleware", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(search_updated["items"].as_array().expect("items").len(), 1);
    assert_eq!(search_updated["counts"]["trying"], 1);

    // Delete item and verify removal.
    let (status, _) = send_json(
        &app,
        Method::DELETE,
        &format!("/api/tools/inbox/{item_id}"),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NO_CONTENT);

    let (status, after_delete) = send_json(&app, Method::GET, "/api/tools/inbox", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(after_delete["items"].as_array().expect("items").len(), 0);
    assert_eq!(after_delete["counts"]["all"], 0);
}

#[tokio::test]
async fn system_status_and_temp_cleanup_work() {
    let (app, tmp) = setup_test_app().await;

    let scratch = tmp.path().join("tmp").join("sample.txt");
    tokio::fs::write(&scratch, b"temporary data")
        .await
        .expect("write temp file");

    let (status, status_body) = send_json(&app, Method::GET, "/api/system/status", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(status_body["temp"]["entry_count"], 1);
    assert_eq!(status_body["temp"]["total_bytes"], 14);

    let (status, report) = send_json(
        &app,
        Method::POST,
        "/api/system/temp/cleanup?force=true",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(report["removed_entries"], 1);
    assert_eq!(report["freed_bytes"], 14);
    assert!(!scratch.exists());
}

#[tokio::test]
async fn crypto_hash_hmac_encode_and_ids_endpoints_work() {
    let (app, _tmp) = setup_test_app().await;

    // Text digest (SHA-256 + BLAKE3 on "abc").
    let (status, hash_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/hash",
        Some(json!({
            "input": "abc",
            "algorithms": ["sha256", "blake3"]
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hash_res["mode"], "digest");
    assert_eq!(
        hash_res["results"][0]["hex"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hash_res["results"][1]["hex"],
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );

    // HMAC-SHA256 with key.
    let (status, hmac_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/hash",
        Some(json!({
            "input": "hello",
            "algorithms": ["sha256"],
            "hmac_key": "secret"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(hmac_res["mode"], "hmac");
    assert_eq!(
        hmac_res["results"][0]["hex"],
        "88aab3ede8d3adf94d26ab90d3bafd4a2083070c3bcce9c014ee04a443847c0b"
    );

    // Encoding round-trip and invalid Hex rejection.
    let (status, encoded) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/encode",
        Some(json!({
            "mode": "encode",
            "codec": "base64",
            "input": "devbox-local"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(encoded["output"], "ZGV2Ym94LWxvY2Fs");

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/encode",
        Some(json!({
            "mode": "decode",
            "codec": "hex",
            "input": "zzzz"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // ID generation and bounds validation.
    let (status, ids_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/ids",
        Some(json!({
            "kind": "nano_id",
            "count": 3,
            "length": 12
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ids_res["count"], 3);
    assert_eq!(ids_res["ids"][0].as_str().expect("id str").len(), 12);

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/crypto/ids",
        Some(json!({
            "kind": "uuid_v7",
            "count": 101
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn crypto_streaming_file_hash_works() {
    let (app, _tmp) = setup_test_app().await;
    let boundary = "----devbox-test-boundary";
    let body = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"algorithms\"\r\n\r\n\
         sha256,blake3\r\n\
         --{boundary}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"abc.txt\"\r\n\
         Content-Type: text/plain\r\n\r\n\
         abc\r\n\
         --{boundary}--\r\n"
    );

    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/crypto/hash/file")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .expect("build multipart request");

    let response = app.oneshot(request).await.expect("oneshot");
    assert_eq!(response.status(), StatusCode::OK);

    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect")
        .to_bytes();
    let parsed: Value = serde_json::from_slice(&bytes).expect("parse json");

    assert_eq!(parsed["filename"], "abc.txt");
    assert_eq!(parsed["byte_len"], 3);
    assert_eq!(
        parsed["results"][0]["hex"],
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        parsed["results"][1]["hex"],
        "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85"
    );
}

#[tokio::test]
async fn auth_jwt_and_password_hash_endpoints_work() {
    let (app, _tmp) = setup_test_app().await;

    // Known HS256 token signed with secret "devbox-secret" containing sub="1234567890" and name="DevBox".
    let sample_jwt = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.\
        eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkRldkJveCIsImlhdCI6MTUxNjIzOTAyMn0.\
        J3m52X87W6J0jH8k8e76y2tI4tB4xA4r2N9S1hG7x8Q";

    let (status, unverified) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/jwt/inspect",
        Some(json!({ "token": sample_jwt })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unverified["algorithm"], "HS256");
    assert_eq!(unverified["claims"]["name"], "DevBox");
    assert_eq!(unverified["verification_status"], "unverified");

    // Wrong secret yields invalid signature.
    let (status, wrong_sig) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/jwt/inspect",
        Some(json!({
            "token": sample_jwt,
            "secret_or_pem": "wrong-secret"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(wrong_sig["verification_status"], "invalid");

    // Malformed JWT returns 400.
    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/jwt/inspect",
        Some(json!({ "token": "bad.jwt" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // Bcrypt hash (cost 4 for fast test) + verify.
    let (status, bcrypt_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/password/hash",
        Some(json!({
            "algorithm": "bcrypt",
            "password": "my-secret-password",
            "bcrypt_cost": 4
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let bcrypt_hash = bcrypt_res["hash"].as_str().expect("bcrypt hash str");

    let (status, verify_ok) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/password/verify",
        Some(json!({
            "password": "my-secret-password",
            "hash": bcrypt_hash
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(verify_ok["matched"], true);
    assert_eq!(verify_ok["detected_algorithm"], "bcrypt");

    // Argon2id hash + mismatch verify.
    let (status, argon_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/password/hash",
        Some(json!({
            "algorithm": "argon2id",
            "password": "seed-admin-password"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let argon_hash = argon_res["hash"].as_str().expect("argon hash str");

    let (status, verify_bad) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/password/verify",
        Some(json!({
            "password": "wrong-password",
            "hash": argon_hash
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(verify_bad["matched"], false);
    assert_eq!(verify_bad["detected_algorithm"], "argon2");

    // Unknown hash format returns 400.
    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/auth/password/verify",
        Some(json!({
            "password": "test",
            "hash": "plain-text"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn qr_generate_and_scan_roundtrip_and_upload_validation() {
    let (app, tmp) = setup_test_app().await;

    // Generate SVG QR.
    let svg_req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/qr/generate")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "text": "https://devbox.local/test",
                "format": "svg",
                "size_px": 256
            })
            .to_string(),
        ))
        .expect("build svg req");
    let svg_res = app.clone().oneshot(svg_req).await.expect("svg oneshot");
    assert_eq!(svg_res.status(), StatusCode::OK);
    let svg_ct = svg_res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(svg_ct.starts_with("image/svg+xml"));
    let svg_bytes = svg_res
        .into_body()
        .collect()
        .await
        .expect("svg body")
        .to_bytes();
    assert!(String::from_utf8_lossy(&svg_bytes).starts_with("<svg"));

    // Generate PNG QR.
    let png_req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/qr/generate")
        .header("content-type", "application/json")
        .body(Body::from(
            json!({
                "text": "https://devbox.local/test",
                "format": "png",
                "size_px": 320
            })
            .to_string(),
        ))
        .expect("build png req");
    let png_res = app.clone().oneshot(png_req).await.expect("png oneshot");
    assert_eq!(png_res.status(), StatusCode::OK);
    let png_ct = png_res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(png_ct, "image/png");
    let png_bytes = png_res
        .into_body()
        .collect()
        .await
        .expect("png body")
        .to_bytes();
    assert!(png_bytes.starts_with(&[0x89, b'P', b'N', b'G']));

    // Upload generated PNG to scan endpoint.
    let boundary = "----devbox-qr-boundary";
    let mut multipart_body = Vec::new();
    multipart_body.extend_from_slice(
        format!(
            "--{boundary}\r\n\
             Content-Disposition: form-data; name=\"file\"; filename=\"qr.png\"\r\n\
             Content-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    multipart_body.extend_from_slice(&png_bytes);
    multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

    let scan_req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/qr/scan")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(multipart_body))
        .expect("build scan req");
    let scan_res = app.clone().oneshot(scan_req).await.expect("scan oneshot");
    assert_eq!(scan_res.status(), StatusCode::OK);
    let scan_bytes = scan_res
        .into_body()
        .collect()
        .await
        .expect("scan body")
        .to_bytes();
    let scan_json: Value = serde_json::from_slice(&scan_bytes).expect("scan json");
    assert_eq!(scan_json["results"], json!(["https://devbox.local/test"]));

    // Ensure scoped temp directory was cleaned up after scanning.
    let leftover = std::fs::read_dir(tmp.path().join("tmp"))
        .expect("read tmp dir")
        .count();
    assert_eq!(leftover, 0);

    // Reject spoofed .png file containing plain text.
    let spoof_body = format!(
        "--{boundary}\r\n\
         Content-Disposition: form-data; name=\"file\"; filename=\"spoof.png\"\r\n\
         Content-Type: image/png\r\n\r\n\
         not actually an image\r\n\
         --{boundary}--\r\n"
    );
    let spoof_req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/qr/scan")
        .header(
            "content-type",
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(spoof_body))
        .expect("build spoof req");
    let spoof_res = app.oneshot(spoof_req).await.expect("spoof oneshot");
    assert_eq!(spoof_res.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn dev_text_formatters_jq_sql_regex_diff_time_cron_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Structured JSON -> YAML.
    let (status, structured) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/structured",
        Some(json!({
            "input": r#"{"service":"devbox","port":3000}"#,
            "input_format": "json",
            "output_format": "yaml"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(structured["output"]
        .as_str()
        .expect("yaml str")
        .contains("service: devbox"));

    // 2. jq query.
    let (status, jq_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/jq",
        Some(json!({
            "json_input": r#"{"data":[{"name":"Parangtritis","category":"pantai"},{"name":"Merapi","category":"gunung"}]}"#,
            "query": r#".data[] | select(.category == "pantai") | .name"#
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(jq_res["count"], 1);
    assert_eq!(jq_res["results"][0], "Parangtritis");

    // 3. SQL formatter.
    let (status, sql_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/sql",
        Some(json!({
            "sql": "select id, email from users where active = true",
            "indent": 2,
            "uppercase": true
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(sql_res["formatted"]
        .as_str()
        .expect("sql")
        .contains("SELECT"));

    // 4. Regex tester.
    let (status, regex_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/regex",
        Some(json!({
            "pattern": r"(\+62|0)8\d+",
            "text": "call +62812345678 or 08561234567"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(regex_res["match_count"], 2);

    // 5. Text diff.
    let (status, diff_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/diff",
        Some(json!({
            "left": "PORT=3000\n",
            "right": "PORT=3001\n",
            "mode": "lines"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(diff_res["removed"], 1);
    assert_eq!(diff_res["added"], 1);

    // 6. Timestamp converter & invalid timezone.
    let (status, time_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/time",
        Some(json!({
            "input": "1765596000",
            "timezone": "Asia/Jakarta"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(time_res["local_formatted"]
        .as_str()
        .expect("local time")
        .contains("+07:00"));

    // 7. Cron explainer & invalid cron.
    let (status, cron_res) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/cron",
        Some(json!({
            "expression": "0 2 * * 1-5",
            "timezone": "Asia/Jakarta",
            "count": 5
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(cron_res["next_runs"].as_array().expect("runs").len(), 5);

    let (status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/text/cron",
        Some(json!({ "expression": "invalid cron" })),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

fn build_test_png(width: u32, height: u32) -> Vec<u8> {
    let img = image::ImageBuffer::from_fn(width, height, |x, y| {
        image::Rgba([(x % 255) as u8, (y % 255) as u8, 96, 255])
    });
    let dyn_img = image::DynamicImage::ImageRgba8(img);
    let mut out = Vec::new();
    dyn_img
        .write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png)
        .expect("encode test png");
    out
}

fn build_multipart_images_body(
    boundary: &str,
    fields: &[(&str, &str)],
    files: &[(&str, &[u8])],
) -> Vec<u8> {
    let mut body = Vec::new();
    for (name, val) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n{val}\r\n").as_bytes(),
        );
    }
    for (filename, bytes) in files {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!(
                "Content-Disposition: form-data; name=\"files\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    body
}

#[tokio::test]
async fn images_single_batch_zip_and_security_guards_work() {
    let (app, _dir) = setup_test_app().await;
    let png_a = build_test_png(160, 80);
    let png_b = build_test_png(120, 120);

    // 1. Single PNG -> resized WebP + download endpoint
    let boundary = "----DevBoxImageBoundarySingle";
    let body = build_multipart_images_body(
        boundary,
        &[("format", "webp"), ("max_width", "80"), ("quality", "85")],
        &[("sample.png", &png_a)],
    );
    let req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/images/process")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .expect("request");
    let resp = app.clone().oneshot(req).await.expect("response");
    assert_eq!(resp.status(), StatusCode::OK);
    let raw = resp.into_body().collect().await.expect("body").to_bytes();
    let json: Value = serde_json::from_slice(&raw).expect("json");
    assert_eq!(json["is_zip"], false);
    assert_eq!(json["download_filename"], "sample.webp");
    assert_eq!(json["items"][0]["output_width"], 80);
    assert_eq!(json["items"][0]["output_height"], 40);
    assert_eq!(json["items"][0]["exif_stripped"], true);

    let download_url = json["download_url"].as_str().expect("download_url");
    let dl_req = Request::builder()
        .method(Method::GET)
        .uri(download_url)
        .body(Body::empty())
        .expect("download req");
    let dl_resp = app.clone().oneshot(dl_req).await.expect("dl resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    assert_eq!(
        dl_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("image/webp")
    );

    // 2. Two PNGs -> JPEG ZIP archive
    let boundary_zip = "----DevBoxImageBoundaryZip";
    let zip_body = build_multipart_images_body(
        boundary_zip,
        &[("format", "jpg"), ("quality", "80")],
        &[("first.png", &png_a), ("second.png", &png_b)],
    );
    let zip_req = Request::builder()
        .method(Method::POST)
        .uri("/api/tools/images/process")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary_zip}"),
        )
        .body(Body::from(zip_body))
        .expect("zip req");
    let zip_resp = app.clone().oneshot(zip_req).await.expect("zip resp");
    assert_eq!(zip_resp.status(), StatusCode::OK);
    let zip_raw = zip_resp
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let zip_json: Value = serde_json::from_slice(&zip_raw).expect("json");
    assert_eq!(zip_json["is_zip"], true);
    assert_eq!(zip_json["download_filename"], "devbox-images.zip");
    assert_eq!(zip_json["file_count"], 2);

    let zip_dl_url = zip_json["download_url"].as_str().expect("download_url");
    let zip_dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(zip_dl_url)
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    assert_eq!(zip_dl_resp.status(), StatusCode::OK);
    let archive_bytes = zip_dl_resp
        .into_body()
        .collect()
        .await
        .expect("zip bytes")
        .to_bytes();
    assert_eq!(&archive_bytes[..2], b"PK");

    // 3. Magic-byte rejection for spoofed image upload + invalid batch_id rejection
    let boundary_bad = "----DevBoxImageBoundaryBad";
    let bad_body = build_multipart_images_body(
        boundary_bad,
        &[("format", "webp")],
        &[("spoof.png", b"not really a png file")],
    );
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/process")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary_bad}"),
                )
                .body(Body::from(bad_body))
                .expect("bad req"),
        )
        .await
        .expect("bad resp");
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    let traversal_resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/tools/images/download/not-a-uuid")
                .body(Body::empty())
                .expect("invalid id req"),
        )
        .await
        .expect("invalid id resp");
    assert_eq!(traversal_resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn network_port_inspector_and_lan_drop_lifecycle_work() {
    let (app, _dir) = setup_test_app().await;

    // 1. Port Inspector listing + protected process guardrails
    let (status, ports) = send_json(
        &app,
        Method::GET,
        "/api/tools/network/ports?protocol=tcp",
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(ports.is_array());

    let (kill_sys, _) =
        send_json(&app, Method::POST, "/api/tools/network/ports/4/kill", None).await;
    assert_eq!(kill_sys, StatusCode::BAD_REQUEST);

    let self_kill_uri = format!("/api/tools/network/ports/{}/kill", std::process::id());
    let (kill_self, _) = send_json(&app, Method::POST, &self_kill_uri, None).await;
    assert_eq!(kill_self, StatusCode::BAD_REQUEST);

    // 2. Start LAN Drop session in Loopback mode
    let (start_status, start_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/network/lan-drop/start",
        Some(json!({ "ttl_minutes": 10, "bind_mode": "loopback" })),
    )
    .await;
    assert_eq!(start_status, StatusCode::OK);
    assert_eq!(start_body["active"], true);

    let session = &start_body["session"];
    let url = session["url"].as_str().expect("session url");
    assert!(url.starts_with("http://127.0.0.1:"));
    let qr_svg = session["qr_svg"].as_str().expect("qr_svg");
    assert!(qr_svg.contains("<svg"));
    let port = session["port"].as_u64().expect("port");
    let token = url
        .split("token=")
        .nth(1)
        .expect("token query param")
        .to_string();

    // 3. Phone listener enforces constant-time token check
    let client = reqwest::Client::new();
    let base_url = format!("http://127.0.0.1:{port}");

    let missing_tok = client
        .get(&base_url)
        .send()
        .await
        .expect("get without token");
    assert_eq!(missing_tok.status(), reqwest::StatusCode::UNAUTHORIZED);

    let wrong_tok = client
        .get(format!("{base_url}/?token=wrong-token"))
        .send()
        .await
        .expect("get wrong token");
    assert_eq!(wrong_tok.status(), reqwest::StatusCode::UNAUTHORIZED);

    let ok_page = client.get(url).send().await.expect("get with valid token");
    assert_eq!(ok_page.status(), reqwest::StatusCode::OK);
    let html = ok_page.text().await.expect("html text");
    assert!(html.contains("DevBox LAN Drop"));

    // 4. PC uploads file -> Phone downloads it
    let pc_payload = b"hello from devbox pc".to_vec();
    let boundary_pc = "----DevBoxLanPcBoundary";
    let body_pc = build_multipart_images_body(boundary_pc, &[], &[("from-pc.txt", &pc_payload)]);
    let pc_up_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/network/lan-drop/files")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={boundary_pc}"),
                )
                .body(Body::from(body_pc))
                .expect("pc upload req"),
        )
        .await
        .expect("pc upload resp");
    assert_eq!(pc_up_resp.status(), StatusCode::OK);
    let pc_up_bytes = pc_up_resp
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let pc_up_json: Value = serde_json::from_slice(&pc_up_bytes).expect("json");
    let pc_file_id = pc_up_json[0]["id"].as_str().expect("pc file id");
    assert_eq!(pc_up_json[0]["origin"], "pc");

    let phone_dl_resp = client
        .get(format!("{base_url}/download/{pc_file_id}?token={token}"))
        .send()
        .await
        .expect("phone download");
    assert_eq!(phone_dl_resp.status(), reqwest::StatusCode::OK);
    assert_eq!(
        phone_dl_resp.bytes().await.expect("dl bytes").as_ref(),
        pc_payload.as_slice()
    );

    // 5. Phone uploads file -> PC reads status & downloads it
    let phone_payload = b"hello from phone browser".to_vec();
    let boundary_phone = "----DevBoxLanPhoneBoundary";
    let body_phone =
        build_multipart_images_body(boundary_phone, &[], &[("from-phone.txt", &phone_payload)]);
    let phone_up_resp = client
        .post(format!("{base_url}/upload?token={token}"))
        .header(reqwest::header::ACCEPT, "application/json")
        .header(
            reqwest::header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary_phone}"),
        )
        .body(body_phone)
        .send()
        .await
        .expect("phone upload");
    assert_eq!(phone_up_resp.status(), reqwest::StatusCode::OK);
    let phone_up_json: Value = phone_up_resp.json().await.expect("phone upload json");
    let phone_file_id = phone_up_json[0]["id"].as_str().expect("phone file id");
    assert_eq!(phone_up_json[0]["origin"], "phone");

    let (status_after, status_body) = send_json(
        &app,
        Method::GET,
        "/api/tools/network/lan-drop/status",
        None,
    )
    .await;
    assert_eq!(status_after, StatusCode::OK);
    assert_eq!(
        status_body["session"]["files"]
            .as_array()
            .expect("files")
            .len(),
        2
    );

    let pc_dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/tools/network/lan-drop/files/{phone_file_id}"))
                .body(Body::empty())
                .expect("pc dl req"),
        )
        .await
        .expect("pc dl resp");
    assert_eq!(pc_dl_resp.status(), StatusCode::OK);
    assert_eq!(
        pc_dl_resp
            .into_body()
            .collect()
            .await
            .expect("bytes")
            .to_bytes()
            .as_ref(),
        phone_payload.as_slice()
    );

    // 6. Stop LAN Drop session -> ephemeral listener closes
    let (stop_status, stop_body) =
        send_json(&app, Method::POST, "/api/tools/network/lan-drop/stop", None).await;
    assert_eq!(stop_status, StatusCode::OK);
    assert_eq!(stop_body["active"], false);

    let closed_check = client.get(url).send().await;
    assert!(
        closed_check.is_err(),
        "stopped listener should refuse connections"
    );
}

#[tokio::test]
async fn jobs_queue_sse_cancel_and_download_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Submit fast demo job and stream SSE events to completion
    let (submit_status, submitted) = send_json(
        &app,
        Method::POST,
        "/api/jobs/demo",
        Some(json!({ "steps": 3, "step_delay_ms": 50 })),
    )
    .await;
    assert_eq!(submit_status, StatusCode::OK);
    let job_id = submitted["id"].as_str().expect("job id").to_string();

    let sse_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/jobs/{job_id}/events"))
                .body(Body::empty())
                .expect("sse req"),
        )
        .await
        .expect("sse resp");
    assert_eq!(sse_resp.status(), StatusCode::OK);
    let ctype = sse_resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ctype.contains("text/event-stream"));

    let mut sse_body = sse_resp.into_body();
    let mut accumulated = String::new();
    while let Some(frame_res) = tokio::time::timeout(Duration::from_secs(5), sse_body.frame())
        .await
        .expect("sse frame timeout")
    {
        let frame = frame_res.expect("frame ok");
        if let Ok(data) = frame.into_data() {
            accumulated.push_str(&String::from_utf8_lossy(&data));
            if accumulated.contains("\"status\":\"completed\"") {
                break;
            }
        }
    }
    assert!(accumulated.contains("\"status\":\"completed\""));

    // 2. Download produced artifact
    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/jobs/{job_id}/download"))
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let disp = dl_resp
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(disp.contains("job-report.txt"));
    let dl_bytes = dl_resp
        .into_body()
        .collect()
        .await
        .expect("bytes")
        .to_bytes();
    let dl_text = String::from_utf8_lossy(&dl_bytes);
    assert!(dl_text.contains(&job_id));

    // 3. Submit slow demo job and cancel it
    let (slow_status, slow_job) = send_json(
        &app,
        Method::POST,
        "/api/jobs/demo",
        Some(json!({ "steps": 8, "step_delay_ms": 200 })),
    )
    .await;
    assert_eq!(slow_status, StatusCode::OK);
    let slow_id = slow_job["id"].as_str().expect("slow id");

    let (cancel_status, cancel_body) = send_json(
        &app,
        Method::POST,
        &format!("/api/jobs/{slow_id}/cancel"),
        None,
    )
    .await;
    assert_eq!(cancel_status, StatusCode::OK);
    assert_eq!(cancel_body["status"], "cancelled");

    // 4. Invalid UUID rejected & clear terminal history works
    let (bad_id_status, _) = send_json(&app, Method::GET, "/api/jobs/not-a-uuid", None).await;
    assert_eq!(bad_id_status, StatusCode::BAD_REQUEST);

    let (clear_status, clear_body) =
        send_json(&app, Method::DELETE, "/api/jobs/history", None).await;
    assert_eq!(clear_status, StatusCode::OK);
    assert!(clear_body["removed"].as_u64().unwrap_or(0) >= 2);
}

#[tokio::test]
async fn ai_settings_secret_isolation_and_mock_openai_test_work() {
    use axum::http::HeaderMap;
    use axum::routing::post;
    use tokio::net::TcpListener;

    let (app, _tmp) = setup_test_app().await;

    // 1. Default AI settings are disabled with no stored secret
    let (status, initial) = send_json(&app, Method::GET, "/api/settings/ai", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(initial["active_backend"], "none");
    assert_eq!(initial["has_key"], false);
    assert!(initial["key_preview"].is_null());

    // 2. Reject insecure non-loopback http:// base_url
    let (bad_url_status, _) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": "http://example.com/v1",
            "model": "gpt-4o-mini"
        })),
    )
    .await;
    assert_eq!(bad_url_status, StatusCode::BAD_REQUEST);

    // 3. Spin up local mock OpenAI-compatible server
    async fn mock_openai_handler(
        headers: HeaderMap,
        axum::Json(payload): axum::Json<Value>,
    ) -> axum::Json<Value> {
        let auth = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        assert_eq!(auth, "Bearer sk-test-1234567890abcd");
        assert_eq!(payload["model"], "mock-model");
        axum::Json(json!({
            "model": "mock-model",
            "choices": [{
                "message": { "role": "assistant", "content": "MOCK_OK" }
            }]
        }))
    }

    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock ai listener");
    let port = listener.local_addr().expect("addr").port();
    let mock_app = axum::Router::new().route("/v1/chat/completions", post(mock_openai_handler));
    let mock_task = tokio::spawn(async move {
        let _ = axum::serve(listener, mock_app).await;
    });

    // 4. Save OpenAI-compatible config + API key and verify raw secret never leaks
    let (save_status, saved) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "model": "mock-model",
            "api_key": "sk-test-1234567890abcd"
        })),
    )
    .await;
    assert_eq!(save_status, StatusCode::OK);
    assert_eq!(saved["active_backend"], "openai_compat");
    assert_eq!(saved["has_key"], true);
    assert_eq!(saved["key_preview"], "sk-t...abcd");
    assert!(!saved.to_string().contains("1234567890"));

    // 5. Run POST /api/settings/ai/test against mock server
    let (test_status, test_body) = send_json(
        &app,
        Method::POST,
        "/api/settings/ai/test",
        Some(json!({ "prompt": "Reply with OK." })),
    )
    .await;
    assert_eq!(test_status, StatusCode::OK);
    assert_eq!(test_body["ok"], true);
    assert_eq!(test_body["provider"], "openai_compat");
    assert_eq!(test_body["reply"], "MOCK_OK");

    // 6. Delete stored API key
    let (del_status, after_del) =
        send_json(&app, Method::DELETE, "/api/settings/ai/key", None).await;
    assert_eq!(del_status, StatusCode::OK);
    assert_eq!(after_del["has_key"], false);
    assert!(after_del["key_preview"].is_null());

    mock_task.abort();
}

#[tokio::test]
async fn media_youtube_capabilities_and_validation_work() {
    let (app, _tmp) = setup_test_app().await;

    let (cap_status, caps) =
        send_json(&app, Method::GET, "/api/tools/media/capabilities", None).await;
    assert_eq!(cap_status, StatusCode::OK);
    assert!(caps["install_hint"]
        .as_str()
        .unwrap_or("")
        .contains("winget install yt-dlp.yt-dlp Gyan.FFmpeg"));

    // Reject non-YouTube host and insecure http:// scheme
    let (bad_host_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/media/youtube/info",
        Some(json!({ "url": "https://example.com/watch?v=abc" })),
    )
    .await;
    assert_eq!(bad_host_status, StatusCode::BAD_REQUEST);

    let (bad_scheme_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/media/youtube/info",
        Some(json!({ "url": "http://youtube.com/watch?v=abc" })),
    )
    .await;
    assert_eq!(bad_scheme_status, StatusCode::BAD_REQUEST);

    // Reject invalid mode / CLI flag injection attempts (Axum Json rejection returns 422 text)
    let bad_mode_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/media/youtube/download")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ", "mode": "--exec=calc" })
                        .to_string(),
                ))
                .expect("bad mode req"),
        )
        .await
        .expect("bad mode resp");
    assert!(bad_mode_resp.status().is_client_error());

    // Valid URL & allowlisted mode behavior matches local binary availability
    let (dl_status, dl_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/media/youtube/download",
        Some(json!({
            "url": "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "mode": "mp4_720"
        })),
    )
    .await;
    let yt_installed = caps["yt_dlp_available"].as_bool().unwrap_or(false)
        && caps["ffmpeg_available"].as_bool().unwrap_or(false);
    if !yt_installed {
        assert_eq!(dl_status, StatusCode::BAD_GATEWAY);
    } else {
        assert_eq!(dl_status, StatusCode::OK);
        if let Some(id) = dl_body["id"].as_str() {
            let _ = send_json(&app, Method::POST, &format!("/api/jobs/{id}/cancel"), None).await;
        }
    }
}

#[tokio::test]
async fn media_ffmpeg_validation_and_guardrails_work() {
    use std::io::Write;
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    let (app, _tmp) = setup_test_app().await;
    let (_, caps) = send_json(&app, Method::GET, "/api/tools/media/capabilities", None).await;
    let ffmpeg_installed = caps["ffmpeg_available"].as_bool().unwrap_or(false);

    // 1. Reject spoofed text upload on /trim via magic-byte check
    let b_spoof = "----DevBoxFfmpegSpoof";
    let spoof_body = build_multipart_images_body(
        b_spoof,
        &[("start", "0"), ("end", "5")],
        &[("fake.mp4", b"plain text masquerading as mp4")],
    );
    let spoof_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/media/trim")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_spoof}"),
                )
                .body(Body::from(spoof_body))
                .expect("spoof trim req"),
        )
        .await
        .expect("spoof trim resp");
    assert_eq!(spoof_resp.status(), StatusCode::BAD_REQUEST);

    // 2. Reject invalid ZIP upload on /sequence-to-mp4
    let b_nonzip = "----DevBoxFfmpegNonZip";
    let nonzip_body = build_multipart_images_body(
        b_nonzip,
        &[("fps", "24"), ("crf", "18")],
        &[("frames.zip", b"not a zip archive")],
    );
    let nonzip_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/media/sequence-to-mp4")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_nonzip}"),
                )
                .body(Body::from(nonzip_body))
                .expect("nonzip req"),
        )
        .await
        .expect("nonzip resp");
    assert_eq!(nonzip_resp.status(), StatusCode::BAD_REQUEST);

    // 3. Reject impossible compression target or bad magic bytes
    let b_bad_target = "----DevBoxFfmpegTarget";
    let bad_target_body = build_multipart_images_body(
        b_bad_target,
        &[("target_mb", "0")],
        &[("clip.mp4", b"not a valid video")],
    );
    let bad_target_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/media/compress")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad_target}"),
                )
                .body(Body::from(bad_target_body))
                .expect("bad target req"),
        )
        .await
        .expect("bad target resp");
    assert_eq!(bad_target_resp.status(), StatusCode::BAD_REQUEST);

    // 4. Valid 2-frame PNG ZIP hits missing-binary 502 guard when ffmpeg is absent
    let mut cursor = std::io::Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default();
        let png_bytes = build_test_png(32, 32);
        zw.start_file("frame_001.png", opts).expect("f1");
        zw.write_all(&png_bytes).expect("w1");
        zw.start_file("frame_002.png", opts).expect("f2");
        zw.write_all(&png_bytes).expect("w2");
        zw.finish().expect("finish");
    }
    let b_seq = "----DevBoxFfmpegSeq";
    let seq_body = build_multipart_images_body(
        b_seq,
        &[("fps", "24"), ("crf", "18")],
        &[("frames.zip", &cursor.into_inner())],
    );
    let seq_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/media/sequence-to-mp4")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_seq}"),
                )
                .body(Body::from(seq_body))
                .expect("seq req"),
        )
        .await
        .expect("seq resp");

    if !ffmpeg_installed {
        assert_eq!(seq_resp.status(), StatusCode::BAD_GATEWAY);
    } else {
        assert_eq!(seq_resp.status(), StatusCode::OK);
    }
}

fn build_minimal_test_pdf(text: &str) -> Vec<u8> {
    use lopdf::content::{Content, Operation};
    use lopdf::{dictionary, Document, Object, Stream};

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! { "F1" => font_id },
    });
    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 12.into()]),
            Operation::new("Td", vec![72.into(), 720.into()]),
            Operation::new("Tj", vec![Object::string_literal(text)]),
            Operation::new("ET", vec![]),
        ],
    };
    let content_id = doc.add_object(Stream::new(
        dictionary! {},
        content.encode().expect("encode content"),
    ));
    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Contents" => content_id,
        "Resources" => resources_id,
    });
    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut out = Vec::new();
    doc.save_to(&mut out).expect("save pdf");
    out
}

#[tokio::test]
async fn docs_pdf_docx_validation_and_ai_structure_pipeline_work() {
    use axum::routing::post;
    use tokio::net::TcpListener;

    let (app, _tmp) = setup_test_app().await;

    // 1. Capabilities check
    let (cap_status, caps) =
        send_json(&app, Method::GET, "/api/tools/docs/capabilities", None).await;
    assert_eq!(cap_status, StatusCode::OK);
    assert!(caps["install_hint"]
        .as_str()
        .unwrap_or("")
        .contains("LibreOffice"));

    // 2. Reject spoofed PDF and non-DOCX ZIP
    let b_spoof = "----DevBoxDocsSpoofPdf";
    let spoof_body = build_multipart_images_body(
        b_spoof,
        &[("mode", "layout")],
        &[("bad.pdf", b"not a pdf signature")],
    );
    let spoof_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/pdf-to-docx")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_spoof}"),
                )
                .body(Body::from(spoof_body))
                .expect("spoof pdf req"),
        )
        .await
        .expect("spoof pdf resp");
    assert_eq!(spoof_resp.status(), StatusCode::BAD_REQUEST);

    let mut plain_zip = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut zw = zip::ZipWriter::new(&mut plain_zip);
        zw.start_file("readme.txt", zip::write::SimpleFileOptions::default())
            .expect("zip file");
        zw.write_all(b"plain zip").expect("zip write");
        zw.finish().expect("zip finish");
    }
    let b_bad_docx = "----DevBoxDocsBadDocx";
    let bad_docx_body = build_multipart_images_body(
        b_bad_docx,
        &[],
        &[("not-docx.docx", &plain_zip.into_inner())],
    );
    let bad_docx_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/docx-to-pdf")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad_docx}"),
                )
                .body(Body::from(bad_docx_body))
                .expect("bad docx req"),
        )
        .await
        .expect("bad docx resp");
    assert_eq!(bad_docx_resp.status(), StatusCode::BAD_REQUEST);

    // 3. Real 1-page PDF with AI disabled rejects ai_structure (opt-in guard)
    let pdf_bytes = build_minimal_test_pdf("DevBox Annual Revenue Report 2026");
    let b_disabled = "----DevBoxDocsAiOff";
    let disabled_body = build_multipart_images_body(
        b_disabled,
        &[("mode", "ai_structure"), ("output_format", "markdown")],
        &[("report.pdf", &pdf_bytes)],
    );
    let disabled_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/pdf-to-docx")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_disabled}"),
                )
                .body(Body::from(disabled_body))
                .expect("ai off req"),
        )
        .await
        .expect("ai off resp");
    assert_eq!(disabled_resp.status(), StatusCode::BAD_REQUEST);

    // 4. Configure mock OpenAI provider and run AI Structure -> Validated Markdown + Report
    async fn mock_ai_doc_handler() -> axum::Json<Value> {
        axum::Json(json!({
            "model": "mock-doc-model",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "# DevBox Annual Revenue Report 2026\n\nStructured summary."
                }
            }]
        }))
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock ai doc server");
    let port = listener.local_addr().expect("addr").port();
    let mock_task = tokio::spawn(async move {
        let router = axum::Router::new().route("/v1/chat/completions", post(mock_ai_doc_handler));
        let _ = axum::serve(listener, router).await;
    });

    let (cfg_status, _) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "model": "mock-doc-model"
        })),
    )
    .await;
    assert_eq!(cfg_status, StatusCode::OK);

    let b_ai = "----DevBoxDocsAiOk";
    let ai_body = build_multipart_images_body(
        b_ai,
        &[("mode", "ai_structure"), ("output_format", "markdown")],
        &[("revenue.pdf", &pdf_bytes)],
    );
    let ai_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/pdf-to-docx")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_ai}"),
                )
                .body(Body::from(ai_body))
                .expect("ai ok req"),
        )
        .await
        .expect("ai ok resp");
    assert_eq!(ai_resp.status(), StatusCode::OK);
    let ai_job_raw = ai_resp
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let ai_job: Value = serde_json::from_slice(&ai_job_raw).expect("job json");
    let job_id = ai_job["id"].as_str().expect("job id").to_string();

    // Wait via SSE stream until completed
    let sse_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/jobs/{job_id}/events"))
                .body(Body::empty())
                .expect("sse req"),
        )
        .await
        .expect("sse resp");
    let mut sse_body = sse_resp.into_body();
    let mut acc = String::new();
    while let Some(frame_res) = tokio::time::timeout(Duration::from_secs(5), sse_body.frame())
        .await
        .expect("sse timeout")
    {
        if let Ok(data) = frame_res.expect("frame").into_data() {
            acc.push_str(&String::from_utf8_lossy(&data));
            if acc.contains("\"status\":\"completed\"") {
                break;
            }
        }
    }
    assert!(acc.contains("\"status\":\"completed\""));

    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(format!("/api/jobs/{job_id}/download"))
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let dl_bytes = dl_resp
        .into_body()
        .collect()
        .await
        .expect("bytes")
        .to_bytes();
    assert!(String::from_utf8_lossy(&dl_bytes).contains("# DevBox Annual Revenue Report 2026"));

    let (rep_status, rep_body) = send_json(
        &app,
        Method::GET,
        &format!("/api/tools/docs/jobs/{job_id}/report"),
        None,
    )
    .await;
    assert_eq!(rep_status, StatusCode::OK);
    assert_eq!(rep_body["total_pages"], 1);
    assert_eq!(rep_body["flagged_pages"], 0);
    assert!(rep_body["avg_recall_pct"].as_f64().unwrap_or(0.0) >= 99.0);

    mock_task.abort();
}

#[tokio::test]
async fn docs_md_to_pdf_preview_validation_and_guardrails_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog lists md-to-pdf as active
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let md_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "md-to-pdf")
        .expect("md-to-pdf in catalog");
    assert_eq!(md_tool["status"], "active");
    assert_eq!(md_tool["route"], "/docs");

    // 2. Preview endpoint compiles Markdown to safe Typst source without requiring typst binary
    let (prev_status, prev_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/docs/md-to-pdf/preview",
        Some(json!({
            "markdown": "# Annual Review\n\nTry #include \"secret.typ\" and [bad](javascript:alert(1)).\n\n| Metric | Value |\n| --- | --- |\n| Latency | 12 ms |",
            "title": "DevBox Benchmark Study",
            "author": "DevBox User",
            "template": "academic",
            "engine": "typst"
        })),
    )
    .await;
    assert_eq!(prev_status, StatusCode::OK);
    assert_eq!(
        prev_body["suggested_filename"],
        "DevBox_Benchmark_Study.pdf"
    );
    let typst_src = prev_body["typst_source"].as_str().expect("typst_source");
    assert!(typst_src.contains("= Annual Review"));
    assert!(typst_src.contains("#table("));
    assert!(typst_src.contains("\\#include"));
    assert!(!typst_src.contains("javascript:"));

    // 3. Reject empty markdown & invalid template allowlist
    let (empty_prev_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/docs/md-to-pdf/preview",
        Some(json!({
            "markdown": "   \n ",
            "template": "clean-report",
            "engine": "typst"
        })),
    )
    .await;
    assert_eq!(empty_prev_status, StatusCode::BAD_REQUEST);

    let (empty_job_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/docs/md-to-pdf",
        Some(json!({
            "markdown": "",
            "template": "clean-report",
            "engine": "typst"
        })),
    )
    .await;
    assert_eq!(empty_job_status, StatusCode::BAD_REQUEST);

    let bad_tpl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/md-to-pdf")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "markdown": "# Valid",
                        "template": "../../etc/passwd",
                        "engine": "typst"
                    })
                    .to_string(),
                ))
                .expect("bad tpl req"),
        )
        .await
        .expect("bad tpl resp");
    assert_eq!(bad_tpl_resp.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Engine capability guardrail (502 when missing, 200 JobRecord if installed)
    let (cap_status, caps) =
        send_json(&app, Method::GET, "/api/tools/docs/capabilities", None).await;
    assert_eq!(cap_status, StatusCode::OK);

    let (typ_status, typ_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/docs/md-to-pdf",
        Some(json!({
            "markdown": "# Quick Note\n\nCompile me.",
            "template": "minimal-cv",
            "engine": "typst"
        })),
    )
    .await;
    if caps["typst_available"].as_bool().unwrap_or(false) {
        assert_eq!(typ_status, StatusCode::OK);
        assert_eq!(typ_body["kind"], "md_to_pdf");
    } else {
        assert_eq!(typ_status, StatusCode::BAD_GATEWAY);
    }

    let (pan_status, pan_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/docs/md-to-pdf",
        Some(json!({
            "markdown": "# Quick Note\n\nCompile via pandoc.",
            "template": "clean-report",
            "engine": "pandoc"
        })),
    )
    .await;
    if caps["pandoc_available"].as_bool().unwrap_or(false) {
        assert_eq!(pan_status, StatusCode::OK);
        assert_eq!(pan_body["kind"], "md_to_pdf");
    } else {
        assert_eq!(pan_status, StatusCode::BAD_GATEWAY);
    }
}

#[tokio::test]
async fn inbox_media_extraction_ai_mock_and_url_update_work() {
    use axum::routing::post;
    use tokio::net::TcpListener;

    let (app, _tmp) = setup_test_app().await;

    // 1. Capabilities check
    let (cap_status, caps) = send_json(
        &app,
        Method::GET,
        "/api/tools/inbox/media-capabilities",
        None,
    )
    .await;
    assert_eq!(cap_status, StatusCode::OK);
    assert!(caps["install_hint"]
        .as_str()
        .unwrap_or("")
        .contains("yt-dlp"));

    // 2. Reject empty request and non-IG/TikTok hosts
    let (empty_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox/extract-media",
        Some(json!({})),
    )
    .await;
    assert_eq!(empty_status, StatusCode::BAD_REQUEST);

    let (bad_host_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox/extract-media",
        Some(json!({ "url": "https://example.com/reel/123" })),
    )
    .await;
    assert_eq!(bad_host_status, StatusCode::BAD_REQUEST);

    // 3. Deterministic extraction works with manual caption while AI Layer is disabled
    let (det_status, det_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox/extract-media",
        Some(json!({
            "url": "https://www.instagram.com/reel/CxExample123/",
            "manual_caption": "Build fast APIs in Rust with https://github.com/tokio-rs/axum!",
            "use_ai": true
        })),
    )
    .await;
    assert_eq!(det_status, StatusCode::OK);
    assert_eq!(det_body["platform"], "instagram");
    assert_eq!(det_body["ai_used"], false);
    assert!(det_body["ai_warning"].is_string());
    let det_cands = det_body["candidates"].as_array().expect("candidates");
    assert_eq!(det_cands.len(), 1);
    assert_eq!(det_cands[0]["name"], "tokio-rs/axum");
    assert_eq!(
        det_cands[0]["suggested_url"],
        "https://github.com/tokio-rs/axum"
    );

    // 4. Mock OpenAI-compatible AI Layer extracts additional candidates & sanitizes unsafe URLs
    async fn mock_ai_extract_handler() -> axum::Json<Value> {
        let content = json!({
            "candidates": [
                {
                    "name": "astral-sh/uv",
                    "category": "tool",
                    "suggested_url": "https://github.com/astral-sh/uv",
                    "tags": ["python", "cli"],
                    "reason": "Ultra-fast Python package manager from reel caption."
                },
                {
                    "name": "Unsafe Link",
                    "category": "tool",
                    "suggested_url": "javascript:alert(1)",
                    "tags": [],
                    "reason": "Should strip unsafe scheme."
                }
            ]
        })
        .to_string();

        axum::Json(json!({
            "model": "mock-extract-model",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": content
                }
            }]
        }))
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock ai extract server");
    let port = listener.local_addr().expect("addr").port();
    let mock_task = tokio::spawn(async move {
        let router =
            axum::Router::new().route("/v1/chat/completions", post(mock_ai_extract_handler));
        let _ = axum::serve(listener, router).await;
    });

    let (cfg_status, _) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "model": "mock-extract-model"
        })),
    )
    .await;
    assert_eq!(cfg_status, StatusCode::OK);

    let (ai_status, ai_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox/extract-media",
        Some(json!({
            "url": "https://vm.tiktok.com/ZM8example/",
            "manual_caption": "Using uv for python tooling & check github.com/tokio-rs/axum",
            "use_ai": true
        })),
    )
    .await;
    assert_eq!(ai_status, StatusCode::OK);
    assert_eq!(ai_body["platform"], "tiktok");
    assert_eq!(ai_body["ai_used"], true);
    let ai_cands = ai_body["candidates"].as_array().expect("ai candidates");
    assert!(ai_cands.iter().any(|c| c["name"] == "tokio-rs/axum"));
    let uv = ai_cands
        .iter()
        .find(|c| c["name"] == "astral-sh/uv")
        .expect("uv candidate");
    assert_eq!(uv["source"], "ai");
    assert_eq!(uv["suggested_url"], "https://github.com/astral-sh/uv");
    let unsafe_cand = ai_cands
        .iter()
        .find(|c| c["name"] == "Unsafe Link")
        .expect("unsafe candidate sanitized");
    assert!(unsafe_cand["suggested_url"].is_null());

    // 5. Create IG item then update URL, title, category, tags via PATCH and verify FTS5 search
    let (create_status, created) = send_json(
        &app,
        Method::POST,
        "/api/tools/inbox",
        Some(json!({
            "url": "https://www.instagram.com/reel/CxExample123/",
            "auto_enrich": false
        })),
    )
    .await;
    assert_eq!(create_status, StatusCode::CREATED);
    assert_eq!(created["category"], "video");
    let item_id = created["id"].as_str().expect("item id");

    let (patch_status, patched) = send_json(
        &app,
        Method::PATCH,
        &format!("/api/tools/inbox/{item_id}"),
        Some(json!({
            "url": "https://github.com/astral-sh/uv",
            "title": "astral-sh/uv",
            "category": "tool",
            "tags": ["python", "cli"],
            "notes": "Extracted from https://www.instagram.com/reel/CxExample123/"
        })),
    )
    .await;
    assert_eq!(patch_status, StatusCode::OK);
    assert_eq!(patched["url"], "https://github.com/astral-sh/uv");
    assert_eq!(patched["source_host"], "github.com");
    assert_eq!(patched["github_owner"], "astral-sh");
    assert_eq!(patched["github_repo"], "uv");

    let (search_status, search_body) =
        send_json(&app, Method::GET, "/api/tools/inbox?q=astral", None).await;
    assert_eq!(search_status, StatusCode::OK);
    let found_items = search_body["items"].as_array().expect("search items");
    assert_eq!(found_items.len(), 1);
    assert_eq!(found_items[0]["id"], item_id);

    mock_task.abort();
}

#[tokio::test]
async fn docs_markitdown_single_batch_zip_and_guardrails_work() {
    use markitdown_rs::fixtures::{
        sample_docx_bytes, sample_html_bytes, sample_pdf_bytes, sample_xlsx_bytes,
    };
    use std::io::{Cursor, Write};
    use zip::write::SimpleFileOptions;
    use zip::ZipWriter;

    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog lists markitdown-rs as active
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let md_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "markitdown-rs")
        .expect("markitdown-rs in catalog");
    assert_eq!(md_tool["status"], "active");
    assert_eq!(md_tool["route"], "/docs");

    // 2. Single HTML file upload -> direct .md download
    let b_single = "----DevBoxMarkitdownSingle";
    let html_bytes = sample_html_bytes(10);
    let single_body =
        build_multipart_images_body(b_single, &[], &[("quarterly.html", &html_bytes)]);
    let single_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/markitdown")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_single}"),
                )
                .body(Body::from(single_body))
                .expect("single req"),
        )
        .await
        .expect("single resp");
    assert_eq!(single_resp.status(), StatusCode::OK);
    let single_raw = single_resp
        .into_body()
        .collect()
        .await
        .expect("body")
        .to_bytes();
    let single_json: Value = serde_json::from_slice(&single_raw).expect("single json");
    assert_eq!(single_json["succeeded"], 1);
    assert_eq!(single_json["is_zip"], false);
    assert_eq!(single_json["download_filename"], "quarterly.md");
    assert!(single_json["items"][0]["markdown_preview"]
        .as_str()
        .unwrap_or("")
        .contains("DevBox Quarterly Report 10"));

    let dl_url = single_json["download_url"].as_str().expect("download_url");
    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(dl_url)
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    let dl_bytes = dl_resp
        .into_body()
        .collect()
        .await
        .expect("dl bytes")
        .to_bytes();
    assert!(String::from_utf8_lossy(&dl_bytes).contains("DevBox Quarterly Report 10"));

    // 3. Multi-file batch (HTML + DOCX + XLSX + PDF) -> ZIP download
    let b_batch = "----DevBoxMarkitdownBatch";
    let docx_bytes = sample_docx_bytes(20);
    let xlsx_bytes = sample_xlsx_bytes(30);
    let pdf_bytes = sample_pdf_bytes("DevBox Integration PDF Batch Document");
    let batch_body = build_multipart_images_body(
        b_batch,
        &[],
        &[
            ("report.html", &html_bytes),
            ("spec.docx", &docx_bytes),
            ("metrics.xlsx", &xlsx_bytes),
            ("brief.pdf", &pdf_bytes),
        ],
    );
    let batch_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/markitdown")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_batch}"),
                )
                .body(Body::from(batch_body))
                .expect("batch req"),
        )
        .await
        .expect("batch resp");
    assert_eq!(batch_resp.status(), StatusCode::OK);
    let batch_raw = batch_resp
        .into_body()
        .collect()
        .await
        .expect("batch body")
        .to_bytes();
    let batch_json: Value = serde_json::from_slice(&batch_raw).expect("batch json");
    assert_eq!(batch_json["total"], 4);
    assert_eq!(batch_json["succeeded"], 4);
    assert_eq!(batch_json["is_zip"], true);
    assert_eq!(batch_json["download_filename"], "devbox-markdown-batch.zip");

    let zip_dl_url = batch_json["download_url"].as_str().expect("zip url");
    let zip_dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(zip_dl_url)
                .body(Body::empty())
                .expect("zip dl req"),
        )
        .await
        .expect("zip dl resp");
    assert_eq!(zip_dl_resp.status(), StatusCode::OK);
    let zip_dl_bytes = zip_dl_resp
        .into_body()
        .collect()
        .await
        .expect("zip bytes")
        .to_bytes();
    assert_eq!(&zip_dl_bytes[..2], b"PK");

    // 4. ZIP batch archive upload unpacking + invalid batch_id traversal guard
    let mut bundle_cur = Cursor::new(Vec::new());
    {
        let mut zw = ZipWriter::new(&mut bundle_cur);
        zw.start_file("nested/doc.docx", SimpleFileOptions::default())
            .expect("start docx");
        zw.write_all(&docx_bytes).expect("write docx");
        zw.start_file("nested/sheet.xlsx", SimpleFileOptions::default())
            .expect("start xlsx");
        zw.write_all(&xlsx_bytes).expect("write xlsx");
        zw.finish().expect("finish zip");
    }
    let bundle_bytes = bundle_cur.into_inner();
    let b_zip = "----DevBoxMarkitdownZip";
    let zip_up_body = build_multipart_images_body(b_zip, &[], &[("bundle.zip", &bundle_bytes)]);
    let zip_up_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/docs/markitdown")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_zip}"),
                )
                .body(Body::from(zip_up_body))
                .expect("zip up req"),
        )
        .await
        .expect("zip up resp");
    assert_eq!(zip_up_resp.status(), StatusCode::OK);
    let zip_up_raw = zip_up_resp
        .into_body()
        .collect()
        .await
        .expect("zip up body")
        .to_bytes();
    let zip_up_json: Value = serde_json::from_slice(&zip_up_raw).expect("zip up json");
    assert_eq!(zip_up_json["total"], 2);
    assert_eq!(zip_up_json["succeeded"], 2);

    let traversal_resp = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/tools/docs/markitdown/download/not-a-uuid")
                .body(Body::empty())
                .expect("bad id req"),
        )
        .await
        .expect("bad id resp");
    assert_eq!(traversal_resp.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn pdf_utils_merge_split_rotate_watermark_compress_and_guards_work() {
    use markitdown_rs::fixtures::sample_pdf_bytes;

    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog lists pdf-utils as active
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let pdf_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "pdf-utils")
        .expect("pdf-utils in catalog");
    assert_eq!(pdf_tool["status"], "active");

    let pdf_one = sample_pdf_bytes("DevBox PDF Page One");
    let pdf_two = sample_pdf_bytes("DevBox PDF Page Two");

    // 2. Inspect PDF
    let b_ins = "----DevBoxPdfInspect";
    let ins_body = build_multipart_images_body(b_ins, &[], &[("one.pdf", &pdf_one)]);
    let ins_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/inspect")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_ins}"),
                )
                .body(Body::from(ins_body))
                .expect("inspect req"),
        )
        .await
        .expect("inspect resp");
    assert_eq!(ins_resp.status(), StatusCode::OK);
    let ins_json: Value = serde_json::from_slice(
        &ins_resp
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes(),
    )
    .expect("json");
    assert_eq!(ins_json["page_count"], 1);

    // 3. Merge two PDFs -> download & verify 2 pages
    let b_mrg = "----DevBoxPdfMerge";
    let mrg_body =
        build_multipart_images_body(b_mrg, &[], &[("a.pdf", &pdf_one), ("b.pdf", &pdf_two)]);
    let mrg_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/merge")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_mrg}"),
                )
                .body(Body::from(mrg_body))
                .expect("merge req"),
        )
        .await
        .expect("merge resp");
    assert_eq!(mrg_resp.status(), StatusCode::OK);
    let mrg_json: Value = serde_json::from_slice(
        &mrg_resp
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes(),
    )
    .expect("json");
    assert_eq!(mrg_json["page_count"], 2);

    let dl_url = mrg_json["download_url"].as_str().expect("download_url");
    let merged_dl = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(dl_url)
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    assert_eq!(merged_dl.status(), StatusCode::OK);
    let merged_bytes = merged_dl
        .into_body()
        .collect()
        .await
        .expect("merged bytes")
        .to_bytes();
    assert!(merged_bytes.starts_with(b"%PDF-"));

    // 4. Split page 2 from merged PDF
    let b_spl = "----DevBoxPdfSplit";
    let spl_body =
        build_multipart_images_body(b_spl, &[("ranges", "2")], &[("m.pdf", &merged_bytes)]);
    let spl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/split")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_spl}"),
                )
                .body(Body::from(spl_body))
                .expect("split req"),
        )
        .await
        .expect("split resp");
    assert_eq!(spl_resp.status(), StatusCode::OK);
    let spl_json: Value = serde_json::from_slice(
        &spl_resp
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes(),
    )
    .expect("json");
    assert_eq!(spl_json["page_count"], 1);

    // 5. Rotate & Watermark & Compress
    let b_rot = "----DevBoxPdfRotate";
    let rot_body = build_multipart_images_body(
        b_rot,
        &[("angle", "90"), ("pages", "1")],
        &[("m.pdf", &merged_bytes)],
    );
    let rot_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/rotate")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_rot}"),
                )
                .body(Body::from(rot_body))
                .expect("rot req"),
        )
        .await
        .expect("rot resp");
    assert_eq!(rot_resp.status(), StatusCode::OK);

    let b_wm = "----DevBoxPdfWatermark";
    let wm_body = build_multipart_images_body(
        b_wm,
        &[
            ("text", "DRAFT"),
            ("font_size", "40"),
            ("position", "center"),
        ],
        &[("m.pdf", &merged_bytes)],
    );
    let wm_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/watermark")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_wm}"),
                )
                .body(Body::from(wm_body))
                .expect("wm req"),
        )
        .await
        .expect("wm resp");
    assert_eq!(wm_resp.status(), StatusCode::OK);

    let b_cmp = "----DevBoxPdfCompress";
    let cmp_body = build_multipart_images_body(b_cmp, &[], &[("m.pdf", &merged_bytes)]);
    let cmp_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/compress")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_cmp}"),
                )
                .body(Body::from(cmp_body))
                .expect("cmp req"),
        )
        .await
        .expect("cmp resp");
    assert_eq!(cmp_resp.status(), StatusCode::OK);

    // 6. Guardrails: reject spoofed PDF, invalid rotation angle, and non-UUID download
    let b_spoof = "----DevBoxPdfSpoof";
    let spoof_body = build_multipart_images_body(b_spoof, &[], &[("bad.pdf", b"not a pdf")]);
    let spoof_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/inspect")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_spoof}"),
                )
                .body(Body::from(spoof_body))
                .expect("spoof req"),
        )
        .await
        .expect("spoof resp");
    assert_eq!(spoof_resp.status(), StatusCode::BAD_REQUEST);

    let b_bad_ang = "----DevBoxPdfBadAngle";
    let bad_ang_body =
        build_multipart_images_body(b_bad_ang, &[("angle", "45")], &[("one.pdf", &pdf_one)]);
    let bad_ang_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/rotate")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad_ang}"),
                )
                .body(Body::from(bad_ang_body))
                .expect("bad angle req"),
        )
        .await
        .expect("bad angle resp");
    assert_eq!(bad_ang_resp.status(), StatusCode::BAD_REQUEST);

    let bad_dl = app
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/tools/pdf/download/not-a-uuid")
                .body(Body::empty())
                .expect("bad dl req"),
        )
        .await
        .expect("bad dl resp");
    assert_eq!(bad_dl.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn file_utils_guardrails_duplicates_rename_undo_and_disk_usage_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog lists file-utils as active
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let file_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "file-utils")
        .expect("file-utils in catalog");
    assert_eq!(file_tool["status"], "active");

    // 2. Protected system paths & drive roots are blocked
    let (root_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/disk-usage",
        Some(json!({ "root_dir": "C:\\" })),
    )
    .await;
    assert_eq!(root_status, StatusCode::BAD_REQUEST);

    let (win_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/duplicates/scan",
        Some(json!({ "root_dir": "C:\\Windows" })),
    )
    .await;
    assert_eq!(win_status, StatusCode::BAD_REQUEST);

    // 3. Create isolated test folder with duplicates + node_modules cache
    let work = tempfile::tempdir().expect("work tempdir");
    let work_str = work.path().to_string_lossy().into_owned();
    let payload = vec![b'Z'; 6000];
    std::fs::write(work.path().join("alpha_01.txt"), &payload).expect("w1");
    std::fs::write(work.path().join("alpha_02.txt"), &payload).expect("w2");
    let nm = work.path().join("node_modules");
    std::fs::create_dir_all(&nm).expect("mkdir nm");
    std::fs::write(nm.join("pkg.js"), vec![b'J'; 2048]).expect("w3");

    // 4. Duplicate scan
    let (dup_status, dup_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/duplicates/scan",
        Some(json!({ "root_dir": work_str })),
    )
    .await;
    assert_eq!(dup_status, StatusCode::OK);
    assert_eq!(dup_body["duplicate_groups"], 1);
    assert_eq!(dup_body["total_reclaimable_bytes"], 6000);

    // 5. Batch Rename preview -> apply -> history -> undo
    let (prev_status, prev_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/rename/preview",
        Some(json!({
            "root_dir": work_str,
            "include_subdirs": false,
            "find_pattern": "alpha_",
            "replace_with": "beta_",
            "prefix": "doc_"
        })),
    )
    .await;
    assert_eq!(prev_status, StatusCode::OK);
    assert_eq!(prev_body["changed_count"], 2);
    assert_eq!(prev_body["collision_count"], 0);

    let ops: Vec<Value> = prev_body["items"]
        .as_array()
        .expect("items")
        .iter()
        .filter(|i| i["changed"].as_bool().unwrap_or(false))
        .map(|i| json!({ "from": i["from"], "to": i["to"] }))
        .collect();

    let (apply_status, apply_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/rename/apply",
        Some(json!({ "root_dir": work_str, "operations": ops })),
    )
    .await;
    assert_eq!(apply_status, StatusCode::OK);
    assert_eq!(apply_body["renamed_count"], 2);
    let undo_id = apply_body["undo_id"].as_str().expect("undo_id").to_string();
    assert!(work.path().join("doc_beta_01.txt").is_file());

    let (hist_status, hist_body) =
        send_json(&app, Method::GET, "/api/tools/files/rename/history", None).await;
    assert_eq!(hist_status, StatusCode::OK);
    assert!(hist_body
        .as_array()
        .expect("hist")
        .iter()
        .any(|b| b["undo_id"] == undo_id));

    let (undo_status, undo_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/rename/undo",
        Some(json!({ "undo_id": undo_id })),
    )
    .await;
    assert_eq!(undo_status, StatusCode::OK);
    assert_eq!(undo_body["restored_count"], 2);
    assert!(work.path().join("alpha_01.txt").is_file());

    // 6. Disk Usage Analyzer highlights node_modules
    let (disk_status, disk_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/files/disk-usage",
        Some(json!({ "root_dir": work_str })),
    )
    .await;
    assert_eq!(disk_status, StatusCode::OK);
    assert_eq!(disk_body["total_bytes"], 14048);
    assert_eq!(disk_body["heavy_caches"][0]["name"], "node_modules");
}

#[tokio::test]
async fn cert_crypto_inspect_self_signed_and_keypairs_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog lists cert-crypto as active
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let cert_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "cert-crypto")
        .expect("cert-crypto in catalog");
    assert_eq!(cert_tool["status"], "active");

    // 2. Generate self-signed cert (ECDSA P-256) with SANs
    let (gen_status, gen_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/certs/self-signed",
        Some(json!({
            "common_name": "devbox.local",
            "organization": "DevBox Local",
            "san_entries": ["devbox.local", "127.0.0.1"],
            "validity_days": 180,
            "is_ca": true,
            "key_type": "ecdsa_p256"
        })),
    )
    .await;
    assert_eq!(gen_status, StatusCode::OK);
    let cert_pem = gen_body["certificate_pem"].as_str().expect("cert pem");
    let key_pem = gen_body["private_key_pem"].as_str().expect("key pem");
    assert!(cert_pem.contains("BEGIN CERTIFICATE"));
    assert!(key_pem.contains("BEGIN PRIVATE KEY"));
    assert_eq!(gen_body["inspected"]["is_ca"], true);

    // 3. Inspect generated PEM certificate
    let (ins_status, ins_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/certs/inspect",
        Some(json!({ "pem": cert_pem })),
    )
    .await;
    assert_eq!(ins_status, StatusCode::OK);
    assert_eq!(ins_body["count"], 1);
    assert!(ins_body["certificates"][0]["subject"]
        .as_str()
        .unwrap_or("")
        .contains("devbox.local"));
    assert_eq!(ins_body["certificates"][0]["is_expired"], false);

    // 4. Reject invalid PEM & out-of-range validity
    let (bad_pem_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/certs/inspect",
        Some(json!({ "pem": "not a valid pem" })),
    )
    .await;
    assert_eq!(bad_pem_status, StatusCode::BAD_REQUEST);

    let (bad_days_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/certs/self-signed",
        Some(json!({ "common_name": "localhost", "validity_days": 5000 })),
    )
    .await;
    assert_eq!(bad_days_status, StatusCode::BAD_REQUEST);

    // 5. Generate ephemeral keypairs (Ed25519, X25519, RSA-2048)
    for alg in ["ed25519", "x25519", "ecdsa_p256", "rsa_2048"] {
        let (kp_status, kp_body) = send_json(
            &app,
            Method::POST,
            "/api/tools/certs/keypair",
            Some(json!({ "algorithm": alg })),
        )
        .await;
        assert_eq!(kp_status, StatusCode::OK);
        assert_eq!(kp_body["algorithm"], alg);
        assert!(kp_body["public_key_pem"]
            .as_str()
            .unwrap_or("")
            .contains("BEGIN PUBLIC KEY"));
        assert!(kp_body["private_key_pem"]
            .as_str()
            .unwrap_or("")
            .contains("BEGIN PRIVATE KEY"));
        assert!(kp_body["public_jwk"]["kty"].is_string());
    }
}

fn build_minimal_test_glb() -> Vec<u8> {
    let json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "DevBox-Integration-Test" },
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "mesh": 0 }],
        "meshes": [{
            "name": "DemoTri",
            "primitives": [{ "attributes": { "POSITION": 0 }, "mode": 4 }]
        }],
        "accessors": [{
            "componentType": 5126,
            "count": 3,
            "type": "VEC3",
            "min": [0.0, 0.0, 0.0],
            "max": [1.0, 1.0, 0.0]
        }],
        "materials": [{ "name": "WorkbenchSlate" }]
    });
    let mut json_bytes = serde_json::to_vec(&json).expect("glb json");
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }
    let total_len = 12 + 8 + json_bytes.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534Au32.to_le_bytes());
    out.extend_from_slice(&json_bytes);
    out
}

#[tokio::test]
async fn specialist_evm_glb_ocr_and_markdown_qa_work() {
    use axum::routing::post;
    use tokio::net::TcpListener;

    let (app, _tmp) = setup_test_app().await;

    // 1. Tool catalog & capabilities
    let (tools_status, tools_body) = send_json(&app, Method::GET, "/api/tools", None).await;
    assert_eq!(tools_status, StatusCode::OK);
    let spec_tool = tools_body
        .as_array()
        .expect("tools array")
        .iter()
        .find(|item| item["id"] == "specialist")
        .expect("specialist in catalog");
    assert_eq!(spec_tool["status"], "active");

    let (cap_status, caps) = send_json(
        &app,
        Method::GET,
        "/api/tools/specialist/capabilities",
        None,
    )
    .await;
    assert_eq!(cap_status, StatusCode::OK);
    assert!(caps["tesseract_install_hint"]
        .as_str()
        .unwrap_or("")
        .contains("TesseractOCR"));

    // 2. EVM Toolkit: units, EIP-55 checksum, Keccak-256, ABI calldata
    let (units_status, units) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/evm/units",
        Some(json!({ "amount": "1.5", "unit": "ether" })),
    )
    .await;
    assert_eq!(units_status, StatusCode::OK);
    assert_eq!(units["wei"], "1500000000000000000");
    assert_eq!(units["gwei"], "1500000000");

    let (addr_status, addr) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/evm/address",
        Some(json!({ "address": "0x5aaeb6053f3e94c9b9a09f33669435e7ef1beaed" })),
    )
    .await;
    assert_eq!(addr_status, StatusCode::OK);
    assert_eq!(
        addr["checksummed"],
        "0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed"
    );

    let (kec_status, kec) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/evm/keccak",
        Some(json!({ "input": "transfer(address,uint256)", "is_hex": false })),
    )
    .await;
    assert_eq!(kec_status, StatusCode::OK);
    assert_eq!(kec["selector_4byte"], "0xa9059cbb");

    let calldata_hex = concat!(
        "0xa9059cbb",
        "0000000000000000000000005aaeb6053f3e94c9b9a09f33669435e7ef1beaed",
        "0000000000000000000000000000000000000000000000000de0b6b3a7640000"
    );
    let (cd_status, cd) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/evm/calldata",
        Some(json!({
            "calldata": calldata_hex,
            "signature": "transfer(address,uint256)"
        })),
    )
    .await;
    assert_eq!(cd_status, StatusCode::OK);
    assert_eq!(cd["selector"], "0xa9059cbb");
    assert_eq!(cd["signature_matches"], true);
    assert_eq!(cd["word_count"], 2);
    assert_eq!(cd["words"][1]["as_uint_dec"], "1000000000000000000");

    // 3. GLB 3D Asset Inspector: valid binary GLB & spoof rejection
    let glb_bytes = build_minimal_test_glb();
    let b_glb = "----DevBoxGlbValid";
    let glb_body = build_multipart_images_body(b_glb, &[], &[("triangle.glb", &glb_bytes)]);
    let glb_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/specialist/glb/inspect")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_glb}"),
                )
                .body(Body::from(glb_body))
                .expect("glb req"),
        )
        .await
        .expect("glb resp");
    assert_eq!(glb_resp.status(), StatusCode::OK);
    let glb_json: Value = serde_json::from_slice(
        &glb_resp
            .into_body()
            .collect()
            .await
            .expect("glb bytes")
            .to_bytes(),
    )
    .expect("glb json");
    assert_eq!(glb_json["mesh_count"], 1);
    assert_eq!(glb_json["total_vertices"], 3);
    assert_eq!(glb_json["total_triangles"], 1);

    let b_bad_glb = "----DevBoxGlbSpoof";
    let bad_glb_body =
        build_multipart_images_body(b_bad_glb, &[], &[("fake.glb", b"plain text not glb")]);
    let bad_glb_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/specialist/glb/inspect")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad_glb}"),
                )
                .body(Body::from(bad_glb_body))
                .expect("bad glb req"),
        )
        .await
        .expect("bad glb resp");
    assert_eq!(bad_glb_resp.status(), StatusCode::BAD_REQUEST);

    // 4. Local OCR: rejects spoofed image & CLI injection lang
    let b_spoof_ocr = "----DevBoxOcrSpoof";
    let spoof_ocr_body = build_multipart_images_body(
        b_spoof_ocr,
        &[("lang", "eng")],
        &[("fake.png", b"not an image")],
    );
    let spoof_ocr_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/specialist/ocr")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_spoof_ocr}"),
                )
                .body(Body::from(spoof_ocr_body))
                .expect("spoof ocr req"),
        )
        .await
        .expect("spoof ocr resp");
    assert_eq!(spoof_ocr_resp.status(), StatusCode::BAD_REQUEST);

    let png_bytes = build_test_png(32, 32);
    let b_bad_lang = "----DevBoxOcrBadLang";
    let bad_lang_body = build_multipart_images_body(
        b_bad_lang,
        &[("lang", "eng;rm")],
        &[("scan.png", &png_bytes)],
    );
    let bad_lang_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/specialist/ocr")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad_lang}"),
                )
                .body(Body::from(bad_lang_body))
                .expect("bad lang req"),
        )
        .await
        .expect("bad lang resp");
    assert_eq!(bad_lang_resp.status(), StatusCode::BAD_REQUEST);

    // 5. Markdown Q&A: opt-in AI disabled guard + mock OpenAI-compatible completion
    let (disabled_qa_status, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/markdown-qa",
        Some(json!({
            "markdown": "# DevBox Notes\n\n## Tasks\n- Ship Slice 5.4",
            "mode": "summarize"
        })),
    )
    .await;
    assert_eq!(disabled_qa_status, StatusCode::BAD_REQUEST);

    async fn mock_qa_handler() -> axum::Json<Value> {
        axum::Json(json!({
            "model": "mock-qa-model",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "- Summary: Slice 5.4 ships EVM, GLB, OCR, and Markdown Q&A."
                }
            }]
        }))
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock qa server");
    let port = listener.local_addr().expect("addr").port();
    let mock_task = tokio::spawn(async move {
        let router = axum::Router::new().route("/v1/chat/completions", post(mock_qa_handler));
        let _ = axum::serve(listener, router).await;
    });

    let (cfg_status, _) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "model": "mock-qa-model"
        })),
    )
    .await;
    assert_eq!(cfg_status, StatusCode::OK);

    let (qa_status, qa_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/specialist/markdown-qa",
        Some(json!({
            "markdown": "# DevBox Notes\n\n## Tasks\n- Ship Slice 5.4\n\n```rust\nfn main() {}\n```",
            "mode": "summarize"
        })),
    )
    .await;
    assert_eq!(qa_status, StatusCode::OK);
    assert_eq!(qa_body["stats"]["heading_count"], 2);
    assert_eq!(qa_body["stats"]["code_block_count"], 1);
    assert!(qa_body["answer"]
        .as_str()
        .unwrap_or("")
        .contains("Slice 5.4"));

    mock_task.abort();
}

#[tokio::test]
async fn embedded_ui_serves_index_html_and_preserves_api_404() {
    let (app, _tmp) = setup_test_app().await;

    let root_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/")
                .body(Body::empty())
                .expect("root req"),
        )
        .await
        .expect("root resp");
    assert_eq!(root_resp.status(), StatusCode::OK);
    assert_eq!(
        root_resp
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-cache")
    );
    let html_bytes = root_resp
        .into_body()
        .collect()
        .await
        .expect("html bytes")
        .to_bytes();
    let html = String::from_utf8_lossy(&html_bytes);
    assert!(html.contains("DevBox"));

    let missing_api_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/does-not-exist")
                .body(Body::empty())
                .expect("missing api req"),
        )
        .await
        .expect("missing api resp");
    assert_eq!(missing_api_resp.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn system_cli_path_overrides_validate_persist_and_reset() {
    let (app, tmp) = setup_test_app().await;

    // Reject unknown tool key and missing path
    let (bad_key, _) = send_json(
        &app,
        Method::PUT,
        "/api/system/cli-paths",
        Some(json!({ "tool_key": "unknown-bin", "custom_path": "C:\\Windows" })),
    )
    .await;
    assert_eq!(bad_key, StatusCode::BAD_REQUEST);

    let (bad_path, _) = send_json(
        &app,
        Method::PUT,
        "/api/system/cli-paths",
        Some(json!({ "tool_key": "yt-dlp", "custom_path": "Z:\\no\\such\\dir" })),
    )
    .await;
    assert_eq!(bad_path, StatusCode::BAD_REQUEST);

    // Save a valid simulated yt-dlp repo directory
    let yt_dir = tmp.path().join("yt-dlp-repo");
    std::fs::create_dir_all(yt_dir.join("yt_dlp")).expect("mkdir yt_dlp");
    std::fs::write(yt_dir.join("yt_dlp").join("__main__.py"), "print('test')").expect("write");

    let (save_status, cli_list) = send_json(
        &app,
        Method::PUT,
        "/api/system/cli-paths",
        Some(json!({
            "tool_key": "yt-dlp",
            "custom_path": yt_dir.to_string_lossy()
        })),
    )
    .await;
    assert_eq!(save_status, StatusCode::OK);
    let yt_entry = cli_list
        .as_array()
        .expect("cli array")
        .iter()
        .find(|item| item["binary"] == "yt-dlp")
        .expect("yt-dlp entry");
    assert_eq!(yt_entry["source"], "override");
    assert_eq!(yt_entry["custom_path"], yt_dir.to_string_lossy().as_ref());

    // Reset override with empty custom_path
    let (reset_status, after_reset) = send_json(
        &app,
        Method::PUT,
        "/api/system/cli-paths",
        Some(json!({ "tool_key": "yt-dlp", "custom_path": "" })),
    )
    .await;
    assert_eq!(reset_status, StatusCode::OK);
    let yt_reset = after_reset
        .as_array()
        .expect("cli array")
        .iter()
        .find(|item| item["binary"] == "yt-dlp")
        .expect("yt-dlp entry");
    assert!(yt_reset["custom_path"].is_null());
}

#[tokio::test]
async fn system_preferences_and_pdf_organize_endpoint_work() {
    let (app, _tmp) = setup_test_app().await;

    // 1. Fetch & update preferences
    let (get_status, prefs) = send_json(&app, Method::GET, "/api/system/preferences", None).await;
    assert_eq!(get_status, StatusCode::OK);
    assert_eq!(prefs["max_pdf_upload_mb"], 250);
    assert_eq!(prefs["max_image_upload_mb"], 250);

    let (put_status, updated) = send_json(
        &app,
        Method::PUT,
        "/api/system/preferences",
        Some(json!({
            "max_pdf_upload_mb": 512,
            "max_pdf_merge_files": 30,
            "max_image_upload_mb": 400,
            "max_image_batch_files": 75,
            "image_parallel_chunk": 6
        })),
    )
    .await;
    assert_eq!(put_status, StatusCode::OK);
    assert_eq!(updated["max_pdf_upload_mb"], 512);
    assert_eq!(updated["image_parallel_chunk"], 6);

    let (bad_pref, _) = send_json(
        &app,
        Method::PUT,
        "/api/system/preferences",
        Some(json!({ "max_pdf_upload_mb": 5000 })),
    )
    .await;
    assert_eq!(bad_pref, StatusCode::BAD_REQUEST);

    // 2. Build a 2-page PDF via merge, then organize (reverse + rotate + duplicate)
    let p1 = build_minimal_test_pdf("First Organize Page");
    let p2 = build_minimal_test_pdf("Second Organize Page");
    let b_merge = "----DevBoxOrgMerge";
    let merge_body = build_multipart_images_body(b_merge, &[], &[("a.pdf", &p1), ("b.pdf", &p2)]);
    let merge_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/merge")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_merge}"),
                )
                .body(Body::from(merge_body))
                .expect("merge req"),
        )
        .await
        .expect("merge resp");
    assert_eq!(merge_resp.status(), StatusCode::OK);
    let merge_json: Value = serde_json::from_slice(
        &merge_resp
            .into_body()
            .collect()
            .await
            .expect("merge bytes")
            .to_bytes(),
    )
    .expect("merge json");
    let merged_url = merge_json["download_url"].as_str().expect("download_url");
    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(merged_url)
                .body(Body::empty())
                .expect("dl req"),
        )
        .await
        .expect("dl resp");
    let merged_pdf = dl_resp
        .into_body()
        .collect()
        .await
        .expect("merged pdf bytes")
        .to_bytes();

    let b_org = "----DevBoxPdfOrg";
    let plan_json = r#"[{"page":2,"rotate":90},{"page":1,"rotate":0},{"page":2,"rotate":180}]"#;
    let org_body =
        build_multipart_images_body(b_org, &[("plan", plan_json)], &[("deck.pdf", &merged_pdf)]);
    let org_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/pdf/organize")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_org}"),
                )
                .body(Body::from(org_body))
                .expect("org req"),
        )
        .await
        .expect("org resp");
    assert_eq!(org_resp.status(), StatusCode::OK);
    let org_json: Value = serde_json::from_slice(
        &org_resp
            .into_body()
            .collect()
            .await
            .expect("org bytes")
            .to_bytes(),
    )
    .expect("org json");
    assert_eq!(org_json["operation"], "organize");
    assert_eq!(org_json["page_count"], 3);
}

#[tokio::test]
async fn images_vectorize_pixel_code_and_ai_svg_refine_work() {
    use axum::routing::post;
    use tokio::net::TcpListener;

    let (app, _tmp) = setup_test_app().await;

    // 1. Capabilities check
    let (cap_status, caps) =
        send_json(&app, Method::GET, "/api/tools/images/capabilities", None).await;
    assert_eq!(cap_status, StatusCode::OK);
    assert_eq!(caps["vtracer_available"], true);

    // 2. Vectorize real PNG -> SVG + download .svg + spoof rejection
    let png_bytes = build_test_png(48, 48);
    let b_vec = "----DevBoxVecValid";
    let vec_body = build_multipart_images_body(
        b_vec,
        &[("preset", "logo"), ("color_precision", "6")],
        &[("logo.png", &png_bytes)],
    );
    let vec_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/vectorize")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_vec}"),
                )
                .body(Body::from(vec_body))
                .expect("vec req"),
        )
        .await
        .expect("vec resp");
    assert_eq!(vec_resp.status(), StatusCode::OK);
    let vec_json: Value = serde_json::from_slice(
        &vec_resp
            .into_body()
            .collect()
            .await
            .expect("vec bytes")
            .to_bytes(),
    )
    .expect("vec json");
    let svg_str = vec_json["svg"].as_str().expect("svg str");
    assert!(svg_str.contains("<svg"));
    assert!(vec_json["path_count"].as_u64().unwrap_or(0) >= 1);

    let dl_url = vec_json["download_url"].as_str().expect("dl url");
    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(dl_url)
                .body(Body::empty())
                .expect("dl svg req"),
        )
        .await
        .expect("dl svg resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);

    let b_bad = "----DevBoxVecSpoof";
    let bad_body = build_multipart_images_body(b_bad, &[], &[("fake.png", b"not an image")]);
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/vectorize")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad}"),
                )
                .body(Body::from(bad_body))
                .expect("bad vec req"),
        )
        .await
        .expect("bad vec resp");
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    // 3. Pixel-to-Code endpoint
    let b_px = "----DevBoxPixelCode";
    let px_body = build_multipart_images_body(
        b_px,
        &[("format", "svg_rect_rle"), ("target_width", "16")],
        &[("sprite.png", &png_bytes)],
    );
    let px_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/pixel-code")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_px}"),
                )
                .body(Body::from(px_body))
                .expect("px req"),
        )
        .await
        .expect("px resp");
    assert_eq!(px_resp.status(), StatusCode::OK);
    let px_json: Value = serde_json::from_slice(
        &px_resp
            .into_body()
            .collect()
            .await
            .expect("px bytes")
            .to_bytes(),
    )
    .expect("px json");
    assert_eq!(px_json["format"], "svg_rect_rle");
    assert!(px_json["code"].as_str().unwrap_or("").contains("<rect "));

    // 4. AI SVG Refine: disabled-AI guard + mock OpenAI completion
    let (disabled_ai, _) = send_json(
        &app,
        Method::POST,
        "/api/tools/images/vectorize/refine-ai",
        Some(json!({ "svg": svg_str, "mode": "cleanup" })),
    )
    .await;
    assert_eq!(disabled_ai, StatusCode::BAD_REQUEST);

    async fn mock_svg_ai() -> axum::Json<Value> {
        axum::Json(json!({
            "model": "mock-svg-model",
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "```svg\n<svg viewBox=\"0 0 48 48\"><rect width=\"48\" height=\"48\" fill=\"#c2410c\"/></svg>\n```"
                }
            }]
        }))
    }
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind mock svg ai");
    let port = listener.local_addr().expect("addr").port();
    let mock_task = tokio::spawn(async move {
        let router = axum::Router::new().route("/v1/chat/completions", post(mock_svg_ai));
        let _ = axum::serve(listener, router).await;
    });

    let (cfg_status, _) = send_json(
        &app,
        Method::PUT,
        "/api/settings/ai",
        Some(json!({
            "active_backend": "openai_compat",
            "provider_preset": "custom",
            "base_url": format!("http://127.0.0.1:{port}/v1"),
            "model": "mock-svg-model"
        })),
    )
    .await;
    assert_eq!(cfg_status, StatusCode::OK);

    let (ai_status, ai_body) = send_json(
        &app,
        Method::POST,
        "/api/tools/images/vectorize/refine-ai",
        Some(json!({ "svg": svg_str, "mode": "cleanup" })),
    )
    .await;
    assert_eq!(ai_status, StatusCode::OK);
    assert!(ai_body["output"].as_str().unwrap_or("").starts_with("<svg"));

    // 5. Real-ESRGAN Upscale validation & missing-binary guardrail
    let b_up_bad_scale = "----DevBoxUpScaleBad";
    let up_bad_body = build_multipart_images_body(
        b_up_bad_scale,
        &[("model", "realesrgan-x4plus"), ("scale", "2")],
        &[("logo.png", &png_bytes)],
    );
    let up_bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/upscale")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_up_bad_scale}"),
                )
                .body(Body::from(up_bad_body))
                .expect("up bad req"),
        )
        .await
        .expect("up bad resp");
    assert_eq!(up_bad_resp.status(), StatusCode::BAD_REQUEST);

    let b_up_valid = "----DevBoxUpValid";
    let up_valid_body = build_multipart_images_body(
        b_up_valid,
        &[("model", "realesrgan-x4plus-anime"), ("scale", "4")],
        &[("logo.png", &png_bytes)],
    );
    let up_valid_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/upscale")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_up_valid}"),
                )
                .body(Body::from(up_valid_body))
                .expect("up valid req"),
        )
        .await
        .expect("up valid resp");
    if caps["realesrgan_available"].as_bool().unwrap_or(false) {
        assert_eq!(up_valid_resp.status(), StatusCode::OK);
    } else {
        assert_eq!(up_valid_resp.status(), StatusCode::BAD_GATEWAY);
    }

    mock_task.abort();
}

#[tokio::test]
async fn system_logs_list_filter_and_clear_work() {
    let tmp = tempfile::tempdir().expect("create tempdir");
    let db = init_memory_pool().await.expect("init memory db");
    let temp = Arc::new(TempManager::new(
        tmp.path().join("tmp"),
        Duration::from_secs(3600),
    ));
    temp.ensure_dir().await.expect("ensure temp dir");
    let config = Arc::new(AppConfig {
        host: "127.0.0.1".to_string(),
        port: 3000,
        data_dir: tmp.path().to_path_buf(),
        db_path: tmp.path().join("devbox.db"),
        temp_dir: tmp.path().join("tmp"),
        temp_ttl_secs: 3600,
        static_dir: None,
        open_browser: false,
    });
    let logs = Arc::new(LogStore::new(DEFAULT_LOG_CAPACITY));
    logs.record(LogLevel::Info, "devbox::test", "server started", None);
    logs.record(
        LogLevel::Error,
        "devbox::tools::images",
        "Real-ESRGAN failed",
        Some("detail=missing".to_string()),
    );

    let state = AppState {
        db: db.clone(),
        http: reqwest::Client::new(),
        temp: Arc::clone(&temp),
        lan_drop: Arc::new(LanDropManager::new(Arc::clone(&temp))),
        jobs: Arc::new(JobRunner::new(db, Arc::clone(&temp))),
        logs,
        file_undo: Arc::new(FileUndoStore::new()),
        secrets: SecretStore::in_memory(),
        config,
    };
    let app = build_router(state);

    let (bad_lvl_status, _) =
        send_json(&app, Method::GET, "/api/system/logs?level=bogus", None).await;
    assert_eq!(bad_lvl_status, StatusCode::BAD_REQUEST);

    let (list_status, list_body) = send_json(
        &app,
        Method::GET,
        "/api/system/logs?level=error&q=Real-ESRGAN",
        None,
    )
    .await;
    assert_eq!(list_status, StatusCode::OK);
    assert_eq!(list_body["counts"]["total"], 2);
    assert_eq!(list_body["counts"]["error"], 1);
    assert_eq!(list_body["entries"].as_array().map(Vec::len), Some(1));

    let (clr_status, clr_body) = send_json(&app, Method::DELETE, "/api/system/logs", None).await;
    assert_eq!(clr_status, StatusCode::OK);
    assert_eq!(clr_body["cleared"], 2);

    let (after_status, after_body) = send_json(&app, Method::GET, "/api/system/logs", None).await;
    assert_eq!(after_status, StatusCode::OK);
    assert_eq!(after_body["counts"]["total"], 0);
}

#[tokio::test]
async fn images_preprocess_crop_quantize_and_vectorize_chaining_work() {
    let (app, _tmp) = setup_test_app().await;

    let (cap_status, caps) =
        send_json(&app, Method::GET, "/api/tools/images/capabilities", None).await;
    assert_eq!(cap_status, StatusCode::OK);
    assert_eq!(caps["preprocess_available"], true);

    let png_bytes = build_test_png(64, 64);

    // Reject partial crop coordinates.
    let b_bad = "----DevBoxPrepBadCrop";
    let bad_body = build_multipart_images_body(
        b_bad,
        &[("crop_x", "4"), ("crop_y", "4")],
        &[("jersey.png", &png_bytes)],
    );
    let bad_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/preprocess")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_bad}"),
                )
                .body(Body::from(bad_body))
                .expect("bad crop req"),
        )
        .await
        .expect("bad crop resp");
    assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);

    // Valid preprocess: crop 48x40, auto_corners knockout, smooth=1, quantize=4.
    let b_ok = "----DevBoxPrepOk";
    let ok_body = build_multipart_images_body(
        b_ok,
        &[
            ("crop_x", "8"),
            ("crop_y", "10"),
            ("crop_w", "48"),
            ("crop_h", "40"),
            ("knockout_mode", "auto_corners"),
            ("knockout_tolerance", "12"),
            ("knockout_edge_only", "true"),
            ("smooth_radius", "1"),
            ("quantize_colors", "4"),
        ],
        &[("jersey.png", &png_bytes)],
    );
    let ok_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/preprocess")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_ok}"),
                )
                .body(Body::from(ok_body))
                .expect("ok prep req"),
        )
        .await
        .expect("ok prep resp");
    assert_eq!(ok_resp.status(), StatusCode::OK);
    let prep_json: Value = serde_json::from_slice(
        &ok_resp
            .into_body()
            .collect()
            .await
            .expect("collect prep body")
            .to_bytes(),
    )
    .expect("parse prep json");

    let prep_id = prep_json["id"].as_str().expect("prep id");
    assert_eq!(prep_json["source_width"], 64);
    assert_eq!(prep_json["output_width"], 48);
    assert_eq!(prep_json["output_height"], 40);
    assert!(prep_json["palette"].as_array().is_some());

    // Inline preview download serves PNG with inline disposition.
    let preview_url = prep_json["preview_url"].as_str().expect("preview_url");
    let dl_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(preview_url)
                .body(Body::empty())
                .expect("dl prep req"),
        )
        .await
        .expect("dl prep resp");
    assert_eq!(dl_resp.status(), StatusCode::OK);
    assert_eq!(
        dl_resp
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("image/png")
    );
    assert!(dl_resp
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .starts_with("inline;"));
    let dl_bytes = dl_resp
        .into_body()
        .collect()
        .await
        .expect("collect png")
        .to_bytes();
    assert!(dl_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    // Chain source_preprocess_id directly into /api/tools/images/vectorize without re-uploading file.
    let b_vec = "----DevBoxVecFromPrep";
    let vec_body = build_multipart_images_body(
        b_vec,
        &[("preset", "logo"), ("source_preprocess_id", prep_id)],
        &[],
    );
    let vec_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/vectorize")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_vec}"),
                )
                .body(Body::from(vec_body))
                .expect("vec from prep req"),
        )
        .await
        .expect("vec from prep resp");
    assert_eq!(vec_resp.status(), StatusCode::OK);
    let vec_json: Value = serde_json::from_slice(
        &vec_resp
            .into_body()
            .collect()
            .await
            .expect("collect vec body")
            .to_bytes(),
    )
    .expect("parse vec json");
    assert_eq!(vec_json["source_width"], 48);
    assert_eq!(vec_json["source_height"], 40);
    assert!(vec_json["svg"].as_str().unwrap_or("").contains("<svg"));

    // Soft Fade Alpha (Color-to-Alpha) preserves smooth semi-transparent gradient pixels.
    let mut fade_img = image::RgbImage::new(32, 16);
    for y in 0..16 {
        for x in 0..32 {
            let t = 1.0 - (f64::from(x) / 31.0);
            let r = (18.0 * t + 200.0 * (1.0 - t)).round() as u8;
            let g = (18.0 * t + 30.0 * (1.0 - t)).round() as u8;
            let b = (18.0 * t + 30.0 * (1.0 - t)).round() as u8;
            fade_img.put_pixel(x, y, image::Rgb([r, g, b]));
        }
    }
    let mut fade_cursor = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(fade_img)
        .write_to(&mut fade_cursor, image::ImageFormat::Png)
        .expect("encode fade png");
    let fade_bytes = fade_cursor.into_inner();

    let b_fade = "----DevBoxSoftAlphaFade";
    let fade_body = build_multipart_images_body(
        b_fade,
        &[
            ("knockout_mode", "soft_alpha"),
            ("knockout_color", "#c81e1e"),
            ("fade_ink_color", "#121212"),
            ("knockout_tolerance", "10"),
            ("smooth_radius", "0"),
        ],
        &[("fade_panel.png", &fade_bytes)],
    );
    let fade_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/tools/images/preprocess")
                .header(
                    header::CONTENT_TYPE,
                    format!("multipart/form-data; boundary={b_fade}"),
                )
                .body(Body::from(fade_body))
                .expect("fade req"),
        )
        .await
        .expect("fade resp");
    assert_eq!(fade_resp.status(), StatusCode::OK);
    let fade_json: Value = serde_json::from_slice(
        &fade_resp
            .into_body()
            .collect()
            .await
            .expect("collect fade body")
            .to_bytes(),
    )
    .expect("parse fade json");
    assert_eq!(fade_json["knockout_mode"], "soft_alpha");
    assert_eq!(fade_json["detected_bg_hex"], "#c81e1e");
    assert_eq!(fade_json["fade_ink_hex"], "#121212");
    assert!(fade_json["soft_alpha_pixels"].as_u64().unwrap_or(0) > 100);
    assert!(fade_json["quantize_colors"].is_null());
}
