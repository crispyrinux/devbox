use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::Duration;

use axum::extract::{DefaultBodyLimit, Multipart, Path as AxumPath, Query, State};
use axum::http::header::{ACCEPT, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE, LOCATION};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use tokio::net::TcpListener;
use tokio::sync::{oneshot, Mutex, RwLock};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::error::AppError;
use crate::temp_manager::TempManager;
use crate::tools::qr::generate::{generate_qr, QrEccLevel, QrFormat, QrGenerateRequest};

const DEFAULT_TTL_MINUTES: u64 = 15;
const MIN_TTL_MINUTES: u64 = 5;
const MAX_TTL_MINUTES: u64 = 60;
const MAX_DROP_FILE_BYTES: usize = 100 * 1024 * 1024;
const MAX_SESSION_FILES: usize = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum BindMode {
    #[default]
    Lan,
    Loopback,
}

#[derive(Debug, Deserialize)]
pub struct StartLanDropRequest {
    pub ttl_minutes: Option<u64>,
    pub bind_mode: Option<BindMode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DropFileOrigin {
    Pc,
    Phone,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharedDropFile {
    pub id: String,
    pub filename: String,
    pub size_bytes: usize,
    pub content_type: String,
    pub origin: DropFileOrigin,
    pub uploaded_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanDropSessionInfo {
    pub session_id: String,
    pub url: String,
    pub host_ip: String,
    pub port: u16,
    pub bind_mode: BindMode,
    pub expires_at: String,
    pub ttl_minutes: u64,
    pub qr_svg: String,
    pub files: Vec<SharedDropFile>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LanDropStatus {
    pub active: bool,
    pub detected_lan_ip: Option<String>,
    pub session: Option<LanDropSessionInfo>,
}

#[derive(Debug, Clone)]
struct StoredDropFile {
    meta: SharedDropFile,
    disk_path: PathBuf,
}

struct ActiveSession {
    session_id: String,
    url: String,
    host_ip: String,
    port: u16,
    bind_mode: BindMode,
    expires_at: DateTime<Utc>,
    ttl_minutes: u64,
    qr_svg: String,
    session_dir: PathBuf,
    files: Arc<RwLock<Vec<StoredDropFile>>>,
    shutdown_tx: Option<oneshot::Sender<()>>,
    expiry_task: JoinHandle<()>,
}

#[derive(Clone)]
pub struct LanDropManager {
    temp: Arc<TempManager>,
    inner: Arc<Mutex<Option<ActiveSession>>>,
}

impl LanDropManager {
    pub fn new(temp: Arc<TempManager>) -> Self {
        Self {
            temp,
            inner: Arc::new(Mutex::new(None)),
        }
    }

    pub async fn status(&self) -> LanDropStatus {
        let detected_lan_ip = detect_lan_ipv4();
        let guard = self.inner.lock().await;
        match guard.as_ref() {
            Some(session) => {
                let files_guard = session.files.read().await;
                let files = files_guard.iter().map(|f| f.meta.clone()).collect();
                LanDropStatus {
                    active: true,
                    detected_lan_ip,
                    session: Some(session_snapshot(session, files)),
                }
            }
            None => LanDropStatus {
                active: false,
                detected_lan_ip,
                session: None,
            },
        }
    }

    pub async fn start(&self, req: StartLanDropRequest) -> Result<LanDropStatus, AppError> {
        let ttl_minutes = req.ttl_minutes.unwrap_or(DEFAULT_TTL_MINUTES);
        if !(MIN_TTL_MINUTES..=MAX_TTL_MINUTES).contains(&ttl_minutes) {
            return Err(AppError::Validation(format!(
                "ttl_minutes must be between {MIN_TTL_MINUTES} and {MAX_TTL_MINUTES}"
            )));
        }

        let bind_mode = req.bind_mode.unwrap_or_default();
        let host_ip = match bind_mode {
            BindMode::Loopback => "127.0.0.1".to_string(),
            BindMode::Lan => detect_lan_ipv4().ok_or_else(|| {
                AppError::Validation(
                    "No active LAN IPv4 address detected. Connect to Wi-Fi/LAN or choose Loopback mode for local testing."
                        .to_string(),
                )
            })?,
        };

        // Stop any existing session before binding a new ephemeral listener.
        let _ = self.stop().await?;

        let bind_target = format!("{host_ip}:0");
        let listener = TcpListener::bind(&bind_target).await.map_err(|err| {
            AppError::External(format!(
                "failed to bind LAN Drop listener on {bind_target}: {err}"
            ))
        })?;
        let port = listener.local_addr()?.port();

        let session_dir = self.temp.create_scoped_dir().await?;
        let session_id = Uuid::new_v4().to_string();
        let token = generate_session_token();
        let url = format!("http://{host_ip}:{port}/?token={token}");

        let qr_generated = generate_qr(&QrGenerateRequest {
            text: url.clone(),
            format: Some(QrFormat::Svg),
            size_px: Some(280),
            ecc: Some(QrEccLevel::M),
            fg_hex: Some("#1C1917".to_string()),
            bg_hex: Some("#FFFFFF".to_string()),
            margin: Some(2),
        })?;
        let qr_svg = String::from_utf8(qr_generated.bytes)
            .map_err(|err| AppError::Internal(format!("invalid UTF-8 QR SVG: {err}")))?;

        let files: Arc<RwLock<Vec<StoredDropFile>>> = Arc::new(RwLock::new(Vec::new()));
        let phone_state = PhoneRouterState {
            token,
            session_dir: session_dir.clone(),
            files: Arc::clone(&files),
        };
        let phone_router = build_phone_router(phone_state);

        let (shutdown_tx, shutdown_rx) = oneshot::channel::<()>();
        tokio::spawn(async move {
            if let Err(err) = axum::serve(listener, phone_router)
                .with_graceful_shutdown(async move {
                    let _ = shutdown_rx.await;
                })
                .await
            {
                tracing::warn!(error = %err, "LAN Drop ephemeral server exited with error");
            }
        });

        let expires_at = Utc::now() + chrono::Duration::minutes(ttl_minutes as i64);
        let weak_inner: Weak<Mutex<Option<ActiveSession>>> = Arc::downgrade(&self.inner);
        let expiry_session_id = session_id.clone();
        let expiry_task = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(ttl_minutes * 60)).await;
            if let Some(arc_inner) = weak_inner.upgrade() {
                stop_matching_session(&arc_inner, &expiry_session_id).await;
            }
        });

        let active = ActiveSession {
            session_id,
            url,
            host_ip,
            port,
            bind_mode,
            expires_at,
            ttl_minutes,
            qr_svg,
            session_dir,
            files,
            shutdown_tx: Some(shutdown_tx),
            expiry_task,
        };

        let snapshot = session_snapshot(&active, Vec::new());
        {
            let mut guard = self.inner.lock().await;
            *guard = Some(active);
        }

        Ok(LanDropStatus {
            active: true,
            detected_lan_ip: detect_lan_ipv4(),
            session: Some(snapshot),
        })
    }

    pub async fn stop(&self) -> Result<LanDropStatus, AppError> {
        let taken = {
            let mut guard = self.inner.lock().await;
            guard.take()
        };

        if let Some(session) = taken {
            cleanup_session(session).await;
        }

        Ok(LanDropStatus {
            active: false,
            detected_lan_ip: detect_lan_ipv4(),
            session: None,
        })
    }

    pub async fn add_pc_file(
        &self,
        filename: String,
        content_type: String,
        bytes: Vec<u8>,
    ) -> Result<SharedDropFile, AppError> {
        let (session_dir, files_lock) = {
            let guard = self.inner.lock().await;
            let session = guard.as_ref().ok_or_else(|| {
                AppError::Validation("Start a LAN Drop session before adding files.".to_string())
            })?;
            (session.session_dir.clone(), Arc::clone(&session.files))
        };

        store_drop_file(
            &session_dir,
            &files_lock,
            filename,
            content_type,
            bytes,
            DropFileOrigin::Pc,
        )
        .await
    }

    pub async fn read_file(&self, file_id: &str) -> Result<(SharedDropFile, Vec<u8>), AppError> {
        let parsed = Uuid::parse_str(file_id.trim())
            .map_err(|_| AppError::Validation("invalid LAN Drop file_id UUID".to_string()))?;

        let files_lock = {
            let guard = self.inner.lock().await;
            let session = guard
                .as_ref()
                .ok_or_else(|| AppError::NotFound("no active LAN Drop session".to_string()))?;
            Arc::clone(&session.files)
        };

        let target = {
            let guard = files_lock.read().await;
            guard
                .iter()
                .find(|entry| entry.meta.id == parsed.to_string())
                .cloned()
        }
        .ok_or_else(|| {
            AppError::NotFound("file not found in active LAN Drop session".to_string())
        })?;

        let bytes = tokio::fs::read(&target.disk_path).await.map_err(|err| {
            if err.kind() == ErrorKind::NotFound {
                AppError::NotFound("LAN Drop file is no longer available".to_string())
            } else {
                AppError::Io(err)
            }
        })?;

        Ok((target.meta, bytes))
    }

    pub async fn delete_file(&self, file_id: &str) -> Result<(), AppError> {
        let parsed = Uuid::parse_str(file_id.trim())
            .map_err(|_| AppError::Validation("invalid LAN Drop file_id UUID".to_string()))?;

        let files_lock = {
            let guard = self.inner.lock().await;
            let session = guard
                .as_ref()
                .ok_or_else(|| AppError::NotFound("no active LAN Drop session".to_string()))?;
            Arc::clone(&session.files)
        };

        let removed = {
            let mut guard = files_lock.write().await;
            let pos = guard
                .iter()
                .position(|entry| entry.meta.id == parsed.to_string())
                .ok_or_else(|| {
                    AppError::NotFound("file not found in active session".to_string())
                })?;
            guard.remove(pos)
        };

        if let Err(err) = tokio::fs::remove_file(&removed.disk_path).await {
            if err.kind() != ErrorKind::NotFound {
                return Err(AppError::Io(err));
            }
        }
        Ok(())
    }
}

async fn stop_matching_session(inner: &Mutex<Option<ActiveSession>>, expected_id: &str) {
    let taken = {
        let mut guard = inner.lock().await;
        match guard.as_ref() {
            Some(session) if session.session_id == expected_id => guard.take(),
            _ => None,
        }
    };
    if let Some(session) = taken {
        cleanup_session(session).await;
    }
}

async fn cleanup_session(mut session: ActiveSession) {
    session.expiry_task.abort();
    if let Some(tx) = session.shutdown_tx.take() {
        let _ = tx.send(());
    }
    if let Err(err) = tokio::fs::remove_dir_all(&session.session_dir).await {
        if err.kind() != ErrorKind::NotFound {
            tracing::warn!(
                error = %err,
                dir = %session.session_dir.display(),
                "failed to remove LAN Drop temp directory"
            );
        }
    }
}

fn session_snapshot(session: &ActiveSession, files: Vec<SharedDropFile>) -> LanDropSessionInfo {
    LanDropSessionInfo {
        session_id: session.session_id.clone(),
        url: session.url.clone(),
        host_ip: session.host_ip.clone(),
        port: session.port,
        bind_mode: session.bind_mode,
        expires_at: session.expires_at.to_rfc3339(),
        ttl_minutes: session.ttl_minutes,
        qr_svg: session.qr_svg.clone(),
        files,
    }
}

pub fn detect_lan_ipv4() -> Option<String> {
    let ip = local_ip_address::local_ip().ok()?;
    if ip.is_ipv4() && !ip.is_loopback() {
        Some(ip.to_string())
    } else {
        None
    }
}

fn generate_session_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for (&lhs, &rhs) in a.iter().zip(b.iter()) {
        diff |= usize::from(lhs ^ rhs);
    }
    diff == 0
}

pub fn sanitize_display_filename(raw: &str) -> String {
    let base = Path::new(raw)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("file.bin");

    let mut clean = String::with_capacity(base.len().min(96));
    for ch in base.chars() {
        if clean.len() >= 96 {
            break;
        }
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ' ') {
            clean.push(ch);
        } else {
            clean.push('_');
        }
    }
    let trimmed = clean.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        "file.bin".to_string()
    } else {
        trimmed.to_string()
    }
}

async fn store_drop_file(
    session_dir: &Path,
    files_lock: &RwLock<Vec<StoredDropFile>>,
    filename: String,
    content_type: String,
    bytes: Vec<u8>,
    origin: DropFileOrigin,
) -> Result<SharedDropFile, AppError> {
    if bytes.is_empty() {
        return Err(AppError::Validation("uploaded file is empty".to_string()));
    }
    if bytes.len() > MAX_DROP_FILE_BYTES {
        return Err(AppError::Validation(format!(
            "file exceeds maximum size of {} MiB",
            MAX_DROP_FILE_BYTES / (1024 * 1024)
        )));
    }

    {
        let guard = files_lock.read().await;
        if guard.len() >= MAX_SESSION_FILES {
            return Err(AppError::Validation(format!(
                "session limit of {MAX_SESSION_FILES} files reached; remove old files or restart session"
            )));
        }
    }

    let id = Uuid::new_v4().to_string();
    let safe_name = sanitize_display_filename(&filename);
    let safe_content_type = if content_type.trim().is_empty() {
        "application/octet-stream".to_string()
    } else {
        content_type
    };
    let disk_path = session_dir.join(format!("{id}.bin"));
    tokio::fs::write(&disk_path, &bytes).await?;

    let meta = SharedDropFile {
        id,
        filename: safe_name,
        size_bytes: bytes.len(),
        content_type: safe_content_type,
        origin,
        uploaded_at: Utc::now().to_rfc3339(),
    };

    let mut guard = files_lock.write().await;
    guard.push(StoredDropFile {
        meta: meta.clone(),
        disk_path,
    });

    Ok(meta)
}

#[derive(Clone)]
struct PhoneRouterState {
    token: String,
    session_dir: PathBuf,
    files: Arc<RwLock<Vec<StoredDropFile>>>,
}

#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
    uploaded: Option<String>,
}

fn build_phone_router(state: PhoneRouterState) -> Router {
    Router::new()
        .route("/", get(phone_index_handler))
        .route("/upload", post(phone_upload_handler))
        .route("/download/{file_id}", get(phone_download_handler))
        .layer(DefaultBodyLimit::max(MAX_DROP_FILE_BYTES))
        .with_state(state)
}

fn verify_phone_token(expected: &str, provided: Option<&str>) -> Result<(), (StatusCode, String)> {
    match provided {
        Some(candidate) if constant_time_eq(expected.as_bytes(), candidate.trim().as_bytes()) => {
            Ok(())
        }
        _ => Err((
            StatusCode::UNAUTHORIZED,
            "Unauthorized: missing or invalid LAN Drop session token.".to_string(),
        )),
    }
}

async fn phone_index_handler(
    State(state): State<PhoneRouterState>,
    Query(query): Query<TokenQuery>,
) -> Result<Html<String>, (StatusCode, String)> {
    verify_phone_token(&state.token, query.token.as_deref())?;

    let files = {
        let guard = state.files.read().await;
        guard
            .iter()
            .map(|entry| entry.meta.clone())
            .collect::<Vec<_>>()
    };

    let mut list_items = String::new();
    if files.is_empty() {
        list_items.push_str(
            "<p class=\"muted\">No files shared from PC yet. Upload a file below to send it to your PC.</p>",
        );
    } else {
        list_items.push_str("<ul class=\"file-list\">");
        for file in files {
            let escaped_name = html_escape(&file.filename);
            let origin_label = match file.origin {
                DropFileOrigin::Pc => "FROM PC",
                DropFileOrigin::Phone => "FROM PHONE",
            };
            list_items.push_str(&format!(
                "<li><div><strong>{}</strong><div class=\"meta\">{} | {} bytes</div></div><a class=\"btn\" href=\"/download/{}?token={}\">Download</a></li>",
                escaped_name,
                origin_label,
                file.size_bytes,
                file.id,
                state.token
            ));
        }
        list_items.push_str("</ul>");
    }

    let notice = if query.uploaded.as_deref() == Some("1") {
        "<div class=\"notice\">File received by DevBox PC session.</div>"
    } else {
        ""
    };

    let page = format!(
        r#"<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1" />
  <title>DevBox LAN Drop</title>
  <style>
    body {{ font-family: system-ui, -apple-system, sans-serif; margin: 0; padding: 16px; background: #141312; color: #f5f2ed; }}
    .wrap {{ max-width: 560px; margin: 0 auto; display: grid; gap: 16px; }}
    .card {{ background: #1d1b19; border: 1px solid #3c3733; border-radius: 6px; padding: 16px; }}
    h1 {{ font-size: 18px; margin: 0 0 4px 0; }}
    h2 {{ font-size: 15px; margin: 0 0 12px 0; }}
    .muted {{ color: #b8b0a6; font-size: 14px; margin: 0; }}
    .notice {{ background: #263125; border: 1px solid #4e8c45; color: #cde8c8; padding: 10px 12px; border-radius: 4px; font-size: 14px; }}
    .file-list {{ list-style: none; padding: 0; margin: 0; display: grid; gap: 10px; }}
    .file-list li {{ display: flex; justify-content: space-between; align-items: center; gap: 12px; padding: 10px; background: #161513; border: 1px solid #2e2a27; border-radius: 4px; }}
    .meta {{ color: #b8b0a6; font-size: 12px; margin-top: 2px; }}
    .btn {{ display: inline-flex; align-items: center; min-height: 44px; padding: 0 14px; background: #d96b27; color: #141312; text-decoration: none; border: none; border-radius: 4px; font-weight: 600; font-size: 14px; cursor: pointer; }}
    input[type="file"] {{ width: 100%; margin-bottom: 12px; color: #f5f2ed; min-height: 44px; }}
  </style>
</head>
<body>
  <div class="wrap">
    <div class="card">
      <h1>DevBox LAN Drop</h1>
      <p class="muted">Temporary Wi-Fi session bound to this device. Only valid with the active token.</p>
    </div>
    {notice}
    <div class="card">
      <h2>Send File to PC</h2>
      <form method="post" action="/upload?token={token}" enctype="multipart/form-data">
        <input type="file" name="file" required />
        <button class="btn" type="submit">Send to PC</button>
      </form>
    </div>
    <div class="card">
      <h2>Files in Session</h2>
      {list_items}
    </div>
  </div>
</body>
</html>"#,
        notice = notice,
        token = state.token,
        list_items = list_items
    );

    Ok(Html(page))
}

async fn phone_upload_handler(
    State(state): State<PhoneRouterState>,
    Query(query): Query<TokenQuery>,
    headers: HeaderMap,
    mut multipart: Multipart,
) -> Result<axum::response::Response, (StatusCode, String)> {
    verify_phone_token(&state.token, query.token.as_deref())?;

    let mut uploaded: Vec<SharedDropFile> = Vec::new();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|err| (StatusCode::BAD_REQUEST, format!("invalid upload: {err}")))?
    {
        if field.file_name().is_none()
            && field.name() != Some("file")
            && field.name() != Some("files")
        {
            continue;
        }
        let filename = field
            .file_name()
            .map(str::to_string)
            .unwrap_or_else(|| "phone-upload.bin".to_string());
        let content_type = field
            .content_type()
            .map(str::to_string)
            .unwrap_or_else(|| "application/octet-stream".to_string());
        let bytes = field
            .bytes()
            .await
            .map_err(|err| {
                (
                    StatusCode::BAD_REQUEST,
                    format!("failed reading upload: {err}"),
                )
            })?
            .to_vec();

        if bytes.is_empty() {
            continue;
        }

        let meta = store_drop_file(
            &state.session_dir,
            &state.files,
            filename,
            content_type,
            bytes,
            DropFileOrigin::Phone,
        )
        .await
        .map_err(|err| (StatusCode::BAD_REQUEST, err.to_string()))?;
        uploaded.push(meta);
    }

    if uploaded.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "no non-empty file provided".to_string(),
        ));
    }

    let wants_json = headers
        .get(ACCEPT)
        .and_then(|val| val.to_str().ok())
        .map(|s| s.contains("application/json"))
        .unwrap_or(false);

    if wants_json {
        return Ok((StatusCode::OK, Json(uploaded)).into_response());
    }

    let redirect_target = format!("/?token={}&uploaded=1", state.token);
    let header_val =
        HeaderValue::from_str(&redirect_target).unwrap_or_else(|_| HeaderValue::from_static("/"));
    Ok((StatusCode::SEE_OTHER, [(LOCATION, header_val)]).into_response())
}

async fn phone_download_handler(
    State(state): State<PhoneRouterState>,
    AxumPath(file_id): AxumPath<String>,
    Query(query): Query<TokenQuery>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    verify_phone_token(&state.token, query.token.as_deref())?;

    let parsed = Uuid::parse_str(file_id.trim())
        .map_err(|_| (StatusCode::BAD_REQUEST, "invalid file_id UUID".to_string()))?;

    let target = {
        let guard = state.files.read().await;
        guard
            .iter()
            .find(|entry| entry.meta.id == parsed.to_string())
            .cloned()
    }
    .ok_or_else(|| {
        (
            StatusCode::NOT_FOUND,
            "file not found in session".to_string(),
        )
    })?;

    let bytes = tokio::fs::read(&target.disk_path)
        .await
        .map_err(|_| (StatusCode::NOT_FOUND, "file payload not found".to_string()))?;

    let content_type = HeaderValue::from_str(&target.meta.content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let disposition_str = format!("attachment; filename=\"{}\"", target.meta.filename);
    let content_disposition = HeaderValue::from_str(&disposition_str)
        .unwrap_or_else(|_| HeaderValue::from_static("attachment"));

    Ok((
        StatusCode::OK,
        [
            (CONTENT_TYPE, content_type),
            (CONTENT_DISPOSITION, content_disposition),
            (CACHE_CONTROL, HeaderValue::from_static("no-store")),
        ],
        bytes,
    ))
}

fn html_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_eq_and_filename_sanitizer_work() {
        let tok = "abcdef1234567890abcdef1234567890";
        assert!(constant_time_eq(tok.as_bytes(), tok.as_bytes()));
        assert!(!constant_time_eq(
            tok.as_bytes(),
            b"abcdef1234567890abcdef1234567891"
        ));
        assert!(!constant_time_eq(tok.as_bytes(), b"short"));

        assert_eq!(sanitize_display_filename("../../secret.txt"), "secret.txt");
        assert_eq!(sanitize_display_filename(".."), "file.bin");
        assert_eq!(
            sanitize_display_filename("my <script>.png"),
            "my _script_.png"
        );
        assert_eq!(html_escape("a<b>&\"c\""), "a&lt;b&gt;&amp;&quot;c&quot;");
    }
}
