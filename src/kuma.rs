//! Read-only Socket.IO client for Uptime Kuma. Keeps a cache of monitors + their latest heartbeat.
use crate::AppState;
use futures_util::FutureExt;
use rust_socketio::{
    asynchronous::{Client, ClientBuilder},
    Event, Payload, TransportType,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tokio::sync::Notify;

#[derive(Serialize, Clone, Debug, Default)]
pub struct Monitor {
    pub id: i64,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub active: bool,
    pub parent: Option<i64>,
    pub status: Option<i64>, // 0 down, 1 up, 2 pending, 3 maintenance
    pub ping: Option<f64>,
    pub msg: String,
    pub time: String,
}

fn args(p: Payload) -> Vec<Value> {
    match p {
        Payload::Text(v) => v,
        #[allow(deprecated)]
        Payload::String(s) => serde_json::from_str(&s).map(|v| vec![v]).unwrap_or_default(),
        _ => vec![],
    }
}

fn parse_monitor(v: &Value) -> Option<Monitor> {
    Some(Monitor {
        id: v.get("id")?.as_i64()?,
        name: v.get("name").and_then(|x| x.as_str()).unwrap_or("").into(),
        kind: v.get("type").and_then(|x| x.as_str()).unwrap_or("").into(),
        active: v.get("active").map(|x| x.as_bool().unwrap_or(x.as_i64() == Some(1))).unwrap_or(true),
        parent: v.get("parent").and_then(|x| x.as_i64()),
        ..Default::default()
    })
}

fn apply_heartbeat(st: &AppState, hb: &Value) {
    let Some(id) = hb.get("monitorID").and_then(|x| x.as_i64()) else { return };
    let mut map = st.monitors.write().unwrap();
    let Some(m) = map.get_mut(&id) else { return };
    // an old (replayed) heartbeat must not overwrite a newer one
    let t = hb.get("time").and_then(|x| x.as_str()).unwrap_or("").to_string();
    if !m.time.is_empty() && t < m.time {
        return;
    }
    m.status = hb.get("status").and_then(|x| x.as_i64());
    m.ping = hb.get("ping").and_then(|x| x.as_f64());
    m.msg = hb.get("msg").and_then(|x| x.as_str()).unwrap_or("").into();
    m.time = t;
    let ev = json!({"type":"monitor","monitor":m});
    drop(map);
    st.publish(ev);
}

fn replace_list(st: &AppState, list: &Value) {
    let Some(obj) = list.as_object() else { return };
    let mut map = st.monitors.write().unwrap();
    let old = std::mem::take(&mut *map);
    for v in obj.values() {
        if let Some(mut m) = parse_monitor(v) {
            if let Some(o) = old.get(&m.id) {
                m.status = o.status;
                m.ping = o.ping;
                m.msg = o.msg.clone();
                m.time = o.time.clone();
            }
            map.insert(m.id, m);
        }
    }
    drop(map);
    st.publish_all_monitors();
}

async fn session(st: Arc<AppState>) -> Result<(), String> {
    let cfg = &st.cfg;
    let gone = Arc::new(Notify::new());
    let logged_in = Arc::new(Notify::new());

    let (s1, s2, s3, s4, s5) = (st.clone(), st.clone(), st.clone(), st.clone(), st.clone());
    let (g1, g2, g3) = (gone.clone(), gone.clone(), gone.clone());
    let li = logged_in.clone();
    let cfg2 = cfg.clone();

    let api_key = !cfg.kuma_api_key.is_empty();
    let mut builder = ClientBuilder::new(cfg.kuma_url.clone());
    if api_key {
        builder = builder.opening_header("Authorization", format!("Bearer {}", cfg.kuma_api_key));
    }
    let (li2, g4) = (logged_in.clone(), gone.clone());
    let client = builder
        .transport_type(TransportType::Websocket)
        .reconnect(false)
        .on(Event::Connect, move |_p, sock: Client| {
            let (cfg, li, g) = (cfg2.clone(), li.clone(), g1.clone());
            async move {
                if api_key {
                    return; // session is created by the server from the header; wait for monitorList / loginRequired
                }
                if cfg.kuma_user.is_empty() {
                    tracing::info!("connected (no login, disableAuth mode)");
                    li.notify_one();
                    return;
                }
                let body = json!({"username": cfg.kuma_user, "password": cfg.kuma_pass, "token": cfg.kuma_totp});
                let res = sock
                    .emit_with_ack("login", body, Duration::from_secs(20), move |p, _| {
                        let (li, g) = (li.clone(), g.clone());
                        async move {
                            let a = args(p);
                            // the ack is sometimes wrapped in an array: [[{ok:true}]]
                            let first = a.first().and_then(|v| if v.is_array() { v.get(0) } else { Some(v) });
                            if first.and_then(|v| v.get("ok")).and_then(|v| v.as_bool()) == Some(true) {
                                tracing::info!("logged in to Uptime Kuma");
                                li.notify_one();
                            } else {
                                tracing::error!("login failed: {:?}", first);
                                g.notify_one();
                            }
                        }
                        .boxed()
                    })
                    .await;
                if let Err(e) = res {
                    tracing::error!("sending login failed: {e}");
                }
            }
            .boxed()
        })
        .on("monitorList", move |p, _| {
            let (s, li) = (s1.clone(), li2.clone());
            async move {
                if let Some(v) = args(p).first() {
                    replace_list(&s, v);
                    li.notify_one(); // we are certainly authenticated now
                }
            }
            .boxed()
        })
        .on("updateMonitorIntoList", move |p, _| {
            let s = s2.clone();
            async move {
                if let Some(o) = args(p).first().and_then(|v| v.as_object()) {
                    let mut map = s.monitors.write().unwrap();
                    for v in o.values() {
                        if let Some(mut m) = parse_monitor(v) {
                            if let Some(old) = map.get(&m.id) {
                                m.status = old.status;
                                m.ping = old.ping;
                                m.msg = old.msg.clone();
                                m.time = old.time.clone();
                            }
                            map.insert(m.id, m);
                        }
                    }
                    drop(map);
                    s.publish_all_monitors();
                }
            }
            .boxed()
        })
        .on("deleteMonitorFromList", move |p, _| {
            let s = s3.clone();
            async move {
                if let Some(id) = args(p).first().and_then(|v| v.as_i64()) {
                    s.monitors.write().unwrap().remove(&id);
                    s.publish_all_monitors();
                }
            }
            .boxed()
        })
        .on("heartbeatList", move |p, _| {
            // (monitorID, [heartbeat...], overwrite)
            let s = s4.clone();
            async move {
                let a = args(p);
                if let Some(last) = a.get(1).and_then(|v| v.as_array()).and_then(|l| l.last()) {
                    apply_heartbeat(&s, last);
                }
            }
            .boxed()
        })
        .on("heartbeat", move |p, _| {
            let s = s5.clone();
            async move {
                if let Some(hb) = args(p).first() {
                    apply_heartbeat(&s, hb);
                }
            }
            .boxed()
        })
        .on("loginRequired", move |_, _| {
            let g = g4.clone();
            async move {
                if api_key {
                    tracing::error!("API key rejected. Make sure the 'API & MCP' setting is enabled in Kuma and the key is valid/active");
                    g.notify_one();
                }
            }
            .boxed()
        })
        .on(Event::Close, move |_, _| {
            let g = g2.clone();
            async move {
                tracing::warn!("connection to Uptime Kuma lost");
                g.notify_one();
            }
            .boxed()
        })
        .on(Event::Error, move |p, _| {
            let g = g3.clone();
            async move {
                tracing::warn!("socket error: {:?}", args(p));
                g.notify_one();
            }
            .boxed()
        })
        .connect()
        .await
        .map_err(|e| format!("connect: {e}"))?;

    // wait for login (max 30 s)
    tokio::select! {
        _ = logged_in.notified() => {}
        _ = gone.notified() => { let _ = client.disconnect().await; return Err("login rejected / disconnected".into()); }
        _ = tokio::time::sleep(Duration::from_secs(30)) => { let _ = client.disconnect().await; return Err("login timeout".into()); }
    }
    st.set_connected(true);
    gone.notified().await;
    st.set_connected(false);
    let _ = client.disconnect().await;
    Ok(())
}

pub async fn run(st: Arc<AppState>) {
    let mut backoff = 3u64;
    loop {
        tracing::info!("connecting to {}", st.cfg.kuma_url);
        let started = std::time::Instant::now();
        match session(st.clone()).await {
            Ok(()) => {}
            Err(e) => tracing::error!("Kuma session failed: {e}"),
        }
        st.set_connected(false);
        backoff = if started.elapsed() > Duration::from_secs(60) { 3 } else { (backoff * 2).min(60) };
        tokio::time::sleep(Duration::from_secs(backoff)).await;
    }
}
