//! API-key mode: poll /metrics (Prometheus format) with Basic Auth (empty user, password = API key).
use crate::{kuma::Monitor, AppState};
use std::{collections::HashMap, sync::Arc, time::Duration};

fn parse_labels(s: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let b: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < b.len() {
        let st = i;
        while i < b.len() && b[i] != '=' { i += 1; }
        let key: String = b[st..i].iter().collect::<String>().trim_matches(|c| c == ',' || c == ' ').to_string();
        i += 2; // =\"
        let mut v = String::new();
        while i < b.len() && b[i] != '"' {
            if b[i] == '\\' && i + 1 < b.len() { i += 1; v.push(match b[i] { 'n' => '\n', c => c }); } else { v.push(b[i]); }
            i += 1;
        }
        i += 1;
        if !key.is_empty() { out.insert(key, v); }
    }
    out
}

fn parse(text: &str) -> HashMap<i64, Monitor> {
    let mut map: HashMap<i64, Monitor> = HashMap::new();
    for line in text.lines() {
        let is_status = line.starts_with("monitor_status{");
        let is_rt = line.starts_with("monitor_response_time{");
        if !is_status && !is_rt { continue; }
        let (Some(a), Some(z)) = (line.find('{'), line.rfind('}')) else { continue };
        let labels = parse_labels(&line[a + 1..z]);
        let Some(val) = line[z + 1..].trim().split_whitespace().next().and_then(|v| v.parse::<f64>().ok()) else { continue };
        let Some(id) = labels.get("monitor_id").and_then(|v| v.parse::<i64>().ok()) else { continue };
        let m = map.entry(id).or_insert_with(|| Monitor {
            id,
            name: labels.get("monitor_name").cloned().unwrap_or_default(),
            kind: labels.get("monitor_type").cloned().unwrap_or_default(),
            active: true,
            ..Default::default()
        });
        if is_status { m.status = Some(val as i64); } else if val >= 0.0 { m.ping = Some(val); }
    }
    map
}

async fn poll(st: &Arc<AppState>, http: &reqwest::Client) -> Result<(), String> {
    let url = format!("{}/metrics", st.cfg.kuma_url.trim_end_matches('/'));
    let r = http.get(&url).basic_auth("", Some(&st.cfg.kuma_api_key)).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("HTTP {} (wrong or inactive API key?)", r.status())); }
    let text = r.text().await.map_err(|e| e.to_string())?;
    let fresh = parse(&text);
    if fresh.is_empty() { return Err("metrics response is empty".into()); }
    let now = "metrics".to_string();
    let mut map = st.monitors.write().unwrap();
    let list_changed = map.len() != fresh.len() || fresh.keys().any(|k| !map.contains_key(k)) || fresh.iter().any(|(k, v)| map[k].name != v.name);
    let mut changed = vec![];
    for (id, mut m) in fresh.clone() {
        m.time = now.clone();
        if let Some(o) = map.get(&id) { if o.status != m.status || o.ping != m.ping { changed.push(m.clone()); } }
        map.insert(id, m);
    }
    map.retain(|k, _| fresh.contains_key(k));
    drop(map);
    if list_changed { st.publish_all_monitors(); } else { for m in changed { st.publish(serde_json::json!({"type":"monitor","monitor":m})); } }
    Ok(())
}

pub async fn run(st: Arc<AppState>) {
    let http = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().expect("http client");
    let every = Duration::from_secs(st.cfg.poll_seconds.max(2));
    let mut last_err = String::new();
    loop {
        match poll(&st, &http).await {
            Ok(()) => { if !last_err.is_empty() { tracing::info!("metrics recovered"); last_err.clear(); } st.set_connected(true); }
            Err(e) => { if e != last_err { tracing::error!("metrics polling failed: {e}"); last_err = e; } st.set_connected(false); }
        }
        tokio::time::sleep(every).await;
    }
}
