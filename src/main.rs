mod db;
mod kuma;
mod metrics;

use axum::{
    body::Bytes,
    extract::{Path, Request, State},
    middleware::{self, Next},
    http::{header, HeaderMap, StatusCode, Uri},
    response::{sse::{Event, KeepAlive, Sse}, IntoResponse, Redirect, Response},
    routing::{get, post, put},
    Json, Router,
};
use rust_embed::RustEmbed;
use serde_json::{json, Value};
use std::{
    collections::{HashMap, HashSet},
    convert::Infallible,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, RwLock},
};
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};

#[derive(RustEmbed)]
#[folder = "web/"]
struct Assets;

#[derive(Clone)]
pub struct Config {
    pub kuma_url: String,
    pub kuma_public_url: String,
    pub kuma_user: String,
    pub kuma_pass: String,
    pub kuma_totp: String,
    pub kuma_api_key: String,
    pub kuma_mode: String,
    pub poll_seconds: u64,
    pub edit_password: String,
    pub app_user: String,
    pub app_pass: String,
    pub auth_disabled: bool,
    pub data_dir: String,
}

fn env(k: &str, d: &str) -> String {
    std::env::var(k).unwrap_or_else(|_| d.to_string())
}

pub struct AppState {
    pub cfg: Config,
    pub db: Mutex<rusqlite::Connection>,
    pub monitors: RwLock<HashMap<i64, kuma::Monitor>>,
    pub connected: AtomicBool,
    pub tx: broadcast::Sender<String>,
    pub sessions: Mutex<HashSet<String>>,
    pub auth_sessions: Mutex<HashMap<String, std::time::Instant>>,
    pub login_fails: Mutex<(std::time::Instant, u32)>,
}

impl AppState {
    pub fn publish(&self, v: Value) {
        let _ = self.tx.send(v.to_string());
    }
    pub fn monitor_list(&self) -> Vec<kuma::Monitor> {
        let mut v: Vec<_> = self.monitors.read().unwrap().values().cloned().collect();
        v.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        v
    }
    pub fn publish_all_monitors(&self) {
        self.publish(json!({"type":"monitors","monitors":self.monitor_list()}));
    }
    pub fn set_connected(&self, c: bool) {
        if self.connected.swap(c, Ordering::SeqCst) != c {
            self.publish(json!({"type":"conn","connected":c}));
        }
    }
    fn is_authed(&self, h: &HeaderMap) -> bool {
        let Some(t) = cookie_token(h) else { return false };
        let mut m = self.auth_sessions.lock().unwrap();
        match m.get(&t) {
            Some(at) if at.elapsed() < SESSION_TTL => true,
            Some(_) => { m.remove(&t); false }
            None => false,
        }
    }
    fn can_edit(&self, h: &HeaderMap) -> bool {
        if self.cfg.edit_password.is_empty() {
            return true;
        }
        h.get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|t| self.sessions.lock().unwrap().contains(t))
            .unwrap_or(false)
    }
}

type S = Arc<AppState>;

const SESSION_TTL: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);

fn gen_token() -> String {
    (0..48).map(|_| format!("{:x}", rand::random::<u8>() % 16)).collect()
}

fn ct_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut d = (a.len() ^ b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        d |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    d == 0
}

fn cookie_token(h: &HeaderMap) -> Option<String> {
    h.get(header::COOKIE)?.to_str().ok()?.split(';').find_map(|p| p.trim().strip_prefix("km_session=").map(String::from))
}

fn cookie_header(h: &HeaderMap, value: &str, max_age: u64) -> String {
    let secure = h.get("x-forwarded-proto").and_then(|v| v.to_str().ok()) == Some("https");
    format!("km_session={value}; Path=/; HttpOnly; SameSite=Strict; Max-Age={max_age}{}", if secure { "; Secure" } else { "" })
}

/// Semua halaman dan API wajib login, kecuali halaman login itu sendiri dan /healthz.
async fn gate(State(st): State<S>, req: Request, next: Next) -> Response {
    if st.cfg.auth_disabled {
        return next.run(req).await;
    }
    let open = matches!(req.uri().path(), "/healthz" | "/login.html" | "/style.css" | "/api/auth/login");
    if open || st.is_authed(req.headers()) {
        return next.run(req).await;
    }
    if req.uri().path().starts_with("/api/") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Redirect::to("/login.html").into_response()
}

async fn auth_login(State(st): State<S>, h: HeaderMap, Json(b): Json<Value>) -> Response {
    {
        let mut f = st.login_fails.lock().unwrap();
        if f.0.elapsed().as_secs() > 300 { *f = (std::time::Instant::now(), 0); }
        if f.1 >= 10 {
            return (StatusCode::TOO_MANY_REQUESTS, "terlalu banyak percobaan, coba lagi beberapa menit lagi").into_response();
        }
    }
    let u = b.get("username").and_then(|v| v.as_str()).unwrap_or("");
    let p = b.get("password").and_then(|v| v.as_str()).unwrap_or("");
    let ok = ct_eq(u, &st.cfg.app_user) & ct_eq(p, &st.cfg.app_pass);
    if !ok {
        st.login_fails.lock().unwrap().1 += 1;
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;
        return (StatusCode::UNAUTHORIZED, "username atau password salah").into_response();
    }
    let token = gen_token();
    {
        let mut m = st.auth_sessions.lock().unwrap();
        m.retain(|_, at| at.elapsed() < SESSION_TTL);
        m.insert(token.clone(), std::time::Instant::now());
    }
    ([(header::SET_COOKIE, cookie_header(&h, &token, SESSION_TTL.as_secs()))], StatusCode::NO_CONTENT).into_response()
}

async fn auth_logout(State(st): State<S>, h: HeaderMap) -> Response {
    if let Some(t) = cookie_token(&h) {
        st.auth_sessions.lock().unwrap().remove(&t);
    }
    ([(header::SET_COOKIE, cookie_header(&h, "", 0))], StatusCode::NO_CONTENT).into_response()
}

fn bg_path(st: &AppState, id: i64) -> String {
    format!("{}/background-{}.bin", st.cfg.data_dir, id)
}

async fn state(State(st): State<S>, h: HeaderMap) -> impl IntoResponse {
    let db = st.db.lock().unwrap();
    let maps: Vec<Value> = db::list_maps(&db)
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let l = db::load_layout(&db, m.id).unwrap_or_default();
            json!({"id": m.id, "name": m.name, "has_bg": m.has_bg, "bg_ver": m.bg_ver, "nodes": l.nodes, "links": l.links})
        })
        .collect();
    drop(db);
    Json(json!({
        "connected": st.connected.load(Ordering::SeqCst),
        "kuma_url": st.cfg.kuma_public_url,
        "auth_required": !st.cfg.edit_password.is_empty(),
        "login_enabled": !st.cfg.auth_disabled,
        "can_edit": st.can_edit(&h),
        "monitors": st.monitor_list(),
        "maps": maps,
    }))
}

async fn login(State(st): State<S>, Json(b): Json<Value>) -> Response {
    let pw = b.get("password").and_then(|v| v.as_str()).unwrap_or("");
    if st.cfg.edit_password.is_empty() || !ct_eq(pw, &st.cfg.edit_password) {
        return (StatusCode::UNAUTHORIZED, "password salah").into_response();
    }
    let token = gen_token();
    st.sessions.lock().unwrap().insert(token.clone());
    Json(json!({"token": token})).into_response()
}

fn clean_name(b: &Value) -> Option<String> {
    let n = b.get("name")?.as_str()?.trim();
    if n.is_empty() || n.chars().count() > 60 { None } else { Some(n.to_string()) }
}

async fn create_map(State(st): State<S>, h: HeaderMap, Json(b): Json<Value>) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(name) = clean_name(&b) else { return (StatusCode::BAD_REQUEST, "nama kosong / terlalu panjang").into_response() };
    match db::create_map(&st.db.lock().unwrap(), &name) {
        Ok(id) => {
            st.publish(json!({"type":"maps"}));
            Json(json!({"id": id})).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn rename_map(State(st): State<S>, h: HeaderMap, Path(id): Path<i64>, Json(b): Json<Value>) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let Some(name) = clean_name(&b) else { return (StatusCode::BAD_REQUEST, "nama kosong / terlalu panjang").into_response() };
    match db::rename_map(&st.db.lock().unwrap(), id, &name) {
        Ok(true) => {
            st.publish(json!({"type":"maps"}));
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn delete_map(State(st): State<S>, h: HeaderMap, Path(id): Path<i64>) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let r = db::delete_map(&mut st.db.lock().unwrap(), id);
    match r {
        Ok(true) => {
            let _ = tokio::fs::remove_file(bg_path(&st, id)).await;
            st.publish(json!({"type":"maps"}));
            StatusCode::NO_CONTENT.into_response()
        }
        Ok(false) => (StatusCode::CONFLICT, "map tidak ada atau satu-satunya map").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn save_layout(State(st): State<S>, h: HeaderMap, Path(id): Path<i64>, Json(l): Json<db::Layout>) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut db = st.db.lock().unwrap();
    if !db::map_exists(&db, id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match db::save_layout(&mut db, id, &l) {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

async fn get_bg(State(st): State<S>, Path(id): Path<i64>) -> Response {
    let mime = db::bg_mime(&st.db.lock().unwrap(), id);
    match (mime, tokio::fs::read(bg_path(&st, id)).await) {
        (Some(m), Ok(bytes)) => ([(header::CONTENT_TYPE, m), (header::CACHE_CONTROL, "no-cache".into())], bytes).into_response(),
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn put_bg(State(st): State<S>, h: HeaderMap, Path(id): Path<i64>, body: Bytes) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    if !db::map_exists(&st.db.lock().unwrap(), id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let mime = h.get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok()).unwrap_or("");
    if !matches!(mime, "image/png" | "image/jpeg" | "image/webp" | "image/gif") {
        return (StatusCode::BAD_REQUEST, "hanya png/jpeg/webp/gif").into_response();
    }
    if tokio::fs::write(bg_path(&st, id), &body).await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    db::set_bg(&st.db.lock().unwrap(), id, Some(mime));
    st.publish(json!({"type":"maps"}));
    StatusCode::NO_CONTENT.into_response()
}

async fn del_bg(State(st): State<S>, h: HeaderMap, Path(id): Path<i64>) -> Response {
    if !st.can_edit(&h) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    db::set_bg(&st.db.lock().unwrap(), id, None);
    let _ = tokio::fs::remove_file(bg_path(&st, id)).await;
    st.publish(json!({"type":"maps"}));
    StatusCode::NO_CONTENT.into_response()
}

async fn events(State(st): State<S>) -> Sse<impl tokio_stream::Stream<Item = Result<Event, Infallible>>> {
    let s = BroadcastStream::new(st.tx.subscribe()).filter_map(|m| m.ok()).map(|m| Ok(Event::default().data(m)));
    Sse::new(s).keep_alive(KeepAlive::default())
}

async fn static_files(uri: Uri) -> Response {
    let p = uri.path().trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    match Assets::get(p) {
        Some(f) => ([(header::CONTENT_TYPE, mime_guess::from_path(p).first_or_octet_stream().to_string())], f.data.into_owned()).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "kuma_map=info".into()))
        .init();

    let kuma_url = env("KUMA_URL", "");
    if kuma_url.is_empty() {
        eprintln!("KUMA_URL wajib diisi");
        std::process::exit(1);
    }
    let cfg = Config {
        kuma_public_url: env("KUMA_PUBLIC_URL", &kuma_url).trim_end_matches('/').to_string(),
        kuma_url,
        kuma_user: env("KUMA_USERNAME", ""),
        kuma_pass: env("KUMA_PASSWORD", ""),
        kuma_totp: env("KUMA_TOTP", ""),
        kuma_api_key: env("KUMA_API_KEY", ""),
        kuma_mode: env("KUMA_MODE", "metrics"),
        poll_seconds: env("POLL_SECONDS", "10").parse().unwrap_or(10),
        edit_password: env("EDIT_PASSWORD", ""),
        app_user: env("APP_USERNAME", "admin"),
        app_pass: env("APP_PASSWORD", ""),
        auth_disabled: env("AUTH_DISABLED", "") == "true",
        data_dir: env("DATA_DIR", "./data"),
    };
    if cfg.auth_disabled {
        tracing::warn!("AUTH_DISABLED=true: tanpa login, siapa pun yang bisa membuka port ini bisa melihat dan mengubah map");
    } else if cfg.app_pass.is_empty() {
        eprintln!("APP_PASSWORD wajib diisi (atau set AUTH_DISABLED=true untuk menonaktifkan login secara eksplisit)");
        std::process::exit(1);
    } else if cfg.app_pass.chars().count() < 8 {
        tracing::warn!("APP_PASSWORD kurang dari 8 karakter, sebaiknya lebih panjang");
    }
    std::fs::create_dir_all(&cfg.data_dir).expect("buat DATA_DIR");
    // migrasi v0.1.0: background tunggal -> background-1.bin
    let old_bg = format!("{}/background.bin", cfg.data_dir);
    let new_bg = format!("{}/background-1.bin", cfg.data_dir);
    if std::path::Path::new(&old_bg).exists() && !std::path::Path::new(&new_bg).exists() {
        let _ = std::fs::rename(&old_bg, &new_bg);
    }
    let conn = db::open(&format!("{}/map.db", cfg.data_dir)).expect("buka db");
    let (tx, _) = broadcast::channel(1024);
    let st = Arc::new(AppState {
        cfg,
        db: Mutex::new(conn),
        monitors: RwLock::new(HashMap::new()),
        connected: AtomicBool::new(false),
        tx,
        sessions: Mutex::new(HashSet::new()),
        auth_sessions: Mutex::new(HashMap::new()),
        login_fails: Mutex::new((std::time::Instant::now(), 0)),
    });

    if !st.cfg.kuma_api_key.is_empty() && st.cfg.kuma_mode == "metrics" {
        tracing::info!("mode: polling /metrics tiap {}s (API key)", st.cfg.poll_seconds);
        tokio::spawn(metrics::run(st.clone()));
    } else {
        tokio::spawn(kuma::run(st.clone()));
    }

    let app = Router::new()
        .route("/api/state", get(state))
        .route("/api/auth/login", post(auth_login))
        .route("/api/auth/logout", post(auth_logout))
        .route("/api/login", post(login))
        .route("/api/maps", post(create_map))
        .route("/api/maps/:id", put(rename_map).delete(delete_map))
        .route("/api/maps/:id/layout", put(save_layout))
        .route("/api/maps/:id/background", get(get_bg).put(put_bg).delete(del_bg))
        .route("/api/events", get(events))
        .route("/healthz", get(|| async { "ok" }))
        .fallback(static_files)
        .layer(axum::extract::DefaultBodyLimit::max(20 * 1024 * 1024))
        .layer(middleware::from_fn_with_state(st.clone(), gate))
        .with_state(st);

    let addr = env("LISTEN", "0.0.0.0:8080");
    tracing::info!("kuma-map listen di {addr}");
    let l = tokio::net::TcpListener::bind(&addr).await.expect("bind");
    axum::serve(l, app).await.unwrap();
}
