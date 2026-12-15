use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Node {
    pub id: String,
    pub monitor_id: Option<i64>,
    pub label: String,
    pub icon: String,
    pub x: f64,
    pub y: f64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Link {
    pub id: String,
    pub a: String,
    pub b: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Layout {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
}

#[derive(Serialize, Clone, Debug)]
pub struct MapInfo {
    pub id: i64,
    pub name: String,
    pub has_bg: bool,
    pub bg_ver: i64,
}

fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

fn has_column(c: &Connection, table: &str, col: &str) -> bool {
    let mut s = c.prepare(&format!("PRAGMA table_info({table})")).unwrap();
    let r = s.query_map([], |r| r.get::<_, String>(1)).unwrap().filter_map(|x| x.ok()).any(|n| n == col);
    r
}

pub fn open(path: &str) -> rusqlite::Result<Connection> {
    let c = Connection::open(path)?;
    c.execute_batch(
        "PRAGMA journal_mode=WAL;
         PRAGMA foreign_keys=ON;
         CREATE TABLE IF NOT EXISTS maps(
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
            position INTEGER NOT NULL DEFAULT 0, bg_mime TEXT, bg_ver INTEGER NOT NULL DEFAULT 0);
         CREATE TABLE IF NOT EXISTS nodes(
            id TEXT PRIMARY KEY, monitor_id INTEGER, label TEXT NOT NULL DEFAULT '',
            icon TEXT NOT NULL DEFAULT 'server', x REAL NOT NULL, y REAL NOT NULL,
            map_id INTEGER NOT NULL DEFAULT 1);
         CREATE TABLE IF NOT EXISTS links(id TEXT PRIMARY KEY, a TEXT NOT NULL, b TEXT NOT NULL,
            map_id INTEGER NOT NULL DEFAULT 1);
         CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    // migrate from v0.1.0 (single map)
    for t in ["nodes", "links"] {
        if !has_column(&c, t, "map_id") {
            c.execute(&format!("ALTER TABLE {t} ADD COLUMN map_id INTEGER NOT NULL DEFAULT 1"), [])?;
        }
    }
    let n: i64 = c.query_row("SELECT COUNT(*) FROM maps", [], |r| r.get(0))?;
    if n == 0 {
        c.execute("INSERT INTO maps(id, name, position) VALUES (1, 'Utama', 0)", [])?;
        if let Some(m) = kv_get(&c, "bg_mime") {
            c.execute("UPDATE maps SET bg_mime=?1, bg_ver=?2 WHERE id=1", params![m, now()])?;
            kv_del(&c, "bg_mime");
        }
    }
    Ok(c)
}

pub fn list_maps(c: &Connection) -> rusqlite::Result<Vec<MapInfo>> {
    let mut s = c.prepare("SELECT id, name, bg_mime IS NOT NULL, bg_ver FROM maps ORDER BY position, id")?;
    let v = s.query_map([], |r| Ok(MapInfo { id: r.get(0)?, name: r.get(1)?, has_bg: r.get(2)?, bg_ver: r.get(3)? }))?.collect();
    v
}

pub fn map_exists(c: &Connection, id: i64) -> bool {
    c.query_row("SELECT 1 FROM maps WHERE id=?1", [id], |_| Ok(())).optional().ok().flatten().is_some()
}

pub fn create_map(c: &Connection, name: &str) -> rusqlite::Result<i64> {
    let pos: i64 = c.query_row("SELECT COALESCE(MAX(position),-1)+1 FROM maps", [], |r| r.get(0))?;
    c.execute("INSERT INTO maps(name, position) VALUES (?1, ?2)", params![name, pos])?;
    Ok(c.last_insert_rowid())
}

pub fn rename_map(c: &Connection, id: i64, name: &str) -> rusqlite::Result<bool> {
    Ok(c.execute("UPDATE maps SET name=?1 WHERE id=?2", params![name, id])? > 0)
}

/// Returns false if the map does not exist or is the only one left.
pub fn delete_map(c: &mut Connection, id: i64) -> rusqlite::Result<bool> {
    let n: i64 = c.query_row("SELECT COUNT(*) FROM maps", [], |r| r.get(0))?;
    if n <= 1 || !map_exists(c, id) {
        return Ok(false);
    }
    let tx = c.transaction()?;
    tx.execute("DELETE FROM links WHERE map_id=?1", [id])?;
    tx.execute("DELETE FROM nodes WHERE map_id=?1", [id])?;
    tx.execute("DELETE FROM maps WHERE id=?1", [id])?;
    tx.commit()?;
    Ok(true)
}

pub fn load_layout(c: &Connection, map_id: i64) -> rusqlite::Result<Layout> {
    let mut s = c.prepare("SELECT id, monitor_id, label, icon, x, y FROM nodes WHERE map_id=?1")?;
    let nodes = s
        .query_map([map_id], |r| {
            Ok(Node { id: r.get(0)?, monitor_id: r.get(1)?, label: r.get(2)?, icon: r.get(3)?, x: r.get(4)?, y: r.get(5)? })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let mut s = c.prepare("SELECT id, a, b FROM links WHERE map_id=?1")?;
    let links = s
        .query_map([map_id], |r| Ok(Link { id: r.get(0)?, a: r.get(1)?, b: r.get(2)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Layout { nodes, links })
}

pub fn save_layout(c: &mut Connection, map_id: i64, l: &Layout) -> rusqlite::Result<()> {
    let tx = c.transaction()?;
    tx.execute("DELETE FROM links WHERE map_id=?1", [map_id])?;
    tx.execute("DELETE FROM nodes WHERE map_id=?1", [map_id])?;
    for n in &l.nodes {
        tx.execute(
            "INSERT INTO nodes(id, monitor_id, label, icon, x, y, map_id) VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![n.id, n.monitor_id, n.label, n.icon, n.x, n.y, map_id],
        )?;
    }
    for k in &l.links {
        tx.execute("INSERT INTO links(id, a, b, map_id) VALUES (?1,?2,?3,?4)", params![k.id, k.a, k.b, map_id])?;
    }
    tx.commit()
}

pub fn bg_mime(c: &Connection, id: i64) -> Option<String> {
    c.query_row("SELECT bg_mime FROM maps WHERE id=?1", [id], |r| r.get::<_, Option<String>>(0)).ok().flatten()
}
pub fn set_bg(c: &Connection, id: i64, mime: Option<&str>) {
    let _ = c.execute("UPDATE maps SET bg_mime=?1, bg_ver=?2 WHERE id=?3", params![mime, now(), id]);
}

pub fn kv_get(c: &Connection, k: &str) -> Option<String> {
    c.query_row("SELECT value FROM kv WHERE key=?1", [k], |r| r.get(0)).ok()
}
pub fn kv_del(c: &Connection, k: &str) {
    let _ = c.execute("DELETE FROM kv WHERE key=?1", [k]);
}
