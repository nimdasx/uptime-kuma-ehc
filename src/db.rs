use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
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

fn table_exists(c: &Connection, name: &str) -> bool {
    c.query_row("SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1", [name], |_| Ok(())).optional().ok().flatten().is_some()
}

/* ------------------------------------------------------------------------------------------------
   Schema migrations
   - The schema version lives in `PRAGMA user_version`.
   - Every change is a numbered migration that runs in its own transaction, in order, at startup.
   - Before any pending migration runs on an existing database, a consistent backup is written to
     <data dir>/backups (VACUUM INTO, safe with WAL), plus the files the migration may touch.
   - A database whose version is NEWER than this build knows is refused instead of being damaged.
   To change the schema: append a Migration, bump nothing else (SCHEMA_VERSION is derived), add a
   fixture test below, and document it under "Migration" in CHANGELOG.md.
   ------------------------------------------------------------------------------------------------ */

struct Migration {
    version: i64,
    name: &'static str,
    /// Files in the data dir that this migration may rename/change; they are included in the backup.
    files: &'static [&'static str],
    up: fn(&Connection) -> rusqlite::Result<()>,
    /// Runs after the transaction committed (file-system work; must be idempotent).
    after: Option<fn(&Path)>,
}

const MIGRATIONS: &[Migration] = &[
    Migration { version: 1, name: "baseline (v0.1.0 schema)", files: &[], up: m1_baseline, after: None },
    Migration { version: 2, name: "multi-map", files: &["background.bin"], up: m2_multi_map, after: Some(m2_after) },
];

pub fn schema_version() -> i64 {
    MIGRATIONS.last().map(|m| m.version).unwrap_or(0)
}

fn m1_baseline(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS nodes(
            id TEXT PRIMARY KEY, monitor_id INTEGER, label TEXT NOT NULL DEFAULT '',
            icon TEXT NOT NULL DEFAULT 'server', x REAL NOT NULL, y REAL NOT NULL);
         CREATE TABLE IF NOT EXISTS links(id TEXT PRIMARY KEY, a TEXT NOT NULL, b TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )
}

fn m2_multi_map(c: &Connection) -> rusqlite::Result<()> {
    c.execute_batch(
        "CREATE TABLE IF NOT EXISTS maps(
            id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL,
            position INTEGER NOT NULL DEFAULT 0, bg_mime TEXT, bg_ver INTEGER NOT NULL DEFAULT 0);",
    )?;
    for t in ["nodes", "links"] {
        if !has_column(c, t, "map_id") {
            c.execute(&format!("ALTER TABLE {t} ADD COLUMN map_id INTEGER NOT NULL DEFAULT 1"), [])?;
        }
    }
    let n: i64 = c.query_row("SELECT COUNT(*) FROM maps", [], |r| r.get(0))?;
    if n == 0 {
        c.execute("INSERT INTO maps(id, name, position) VALUES (1, 'Utama', 0)", [])?;
        if let Some(m) = kv_get(c, "bg_mime") {
            c.execute("UPDATE maps SET bg_mime=?1, bg_ver=?2 WHERE id=1", params![m, now()])?;
            kv_del(c, "bg_mime");
        }
    }
    Ok(())
}

fn m2_after(dir: &Path) {
    // the single background of v0.1.0 becomes the background of map 1
    let (old, new) = (dir.join("background.bin"), dir.join("background-1.bin"));
    if old.exists() && !new.exists() {
        let _ = std::fs::rename(old, new);
    }
}

fn utc_stamp() -> String {
    let secs = now() / 1000;
    let (days, rem) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // civil-from-days (Howard Hinnant)
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("{y:04}{m:02}{d:02}-{:02}{:02}{:02}", rem / 3600, rem % 3600 / 60, rem % 60)
}

fn prune(dir: &Path, prefix: &str, keep: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<_> = rd.filter_map(|e| e.ok()).filter(|e| e.file_name().to_string_lossy().starts_with(prefix)).collect();
    v.sort_by_key(|e| e.file_name());
    while v.len() > keep {
        let _ = std::fs::remove_file(v.remove(0).path());
    }
}

fn backup(c: &Connection, dir: &Path, from: i64, pending: &[&Migration]) -> Result<(), String> {
    let bdir = dir.join("backups");
    std::fs::create_dir_all(&bdir).map_err(|e| format!("cannot create {}: {e}", bdir.display()))?;
    let stamp = utc_stamp();
    let target = bdir.join(format!("map.db.v{from}-{stamp}.bak"));
    c.execute("VACUUM INTO ?1", [target.to_string_lossy().as_ref()]).map_err(|e| format!("backup failed: {e}"))?;
    for f in pending.iter().flat_map(|m| m.files.iter()) {
        let src = dir.join(f);
        if src.exists() {
            std::fs::copy(&src, bdir.join(format!("{f}.v{from}-{stamp}.bak"))).map_err(|e| format!("backup of {f} failed: {e}"))?;
        }
    }
    prune(&bdir, "map.db.", 10);
    tracing::info!("database backup written to {}", target.display());
    Ok(())
}

pub fn open(path: &str) -> Result<Connection, String> {
    let dir = Path::new(path).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")).to_path_buf();
    let mut c = Connection::open(path).map_err(|e| format!("cannot open database {path}: {e}"))?;
    let e = |x: rusqlite::Error| x.to_string();
    c.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;").map_err(e)?;

    let mut v: i64 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(e)?;
    if v == 0 {
        // databases created before versioning existed (v0.1.0 = baseline, v0.2.0-v0.4.x = multi-map)
        let legacy = if table_exists(&c, "maps") { 2 } else if table_exists(&c, "nodes") { 1 } else { 0 };
        if legacy > 0 {
            c.pragma_update(None, "user_version", legacy).map_err(e)?;
            tracing::info!("existing unversioned database recognised as schema v{legacy}");
            v = legacy;
        }
    }

    let latest = schema_version();
    if v > latest {
        return Err(format!(
            "this database has schema v{v} but this version of Kuma Map only understands up to v{latest}. \\
             It was created by a newer release; downgrading is not supported. Upgrade the app, or restore \\
             a backup from <data dir>/backups."
        ));
    }

    let pending: Vec<&Migration> = MIGRATIONS.iter().filter(|m| m.version > v).collect();
    if pending.is_empty() {
        return Ok(c);
    }
    if v >= 1 {
        backup(&c, &dir, v, &pending)?;
    }
    for m in pending {
        tracing::info!("migrating database to schema v{}: {}", m.version, m.name);
        let tx = c.transaction().map_err(e)?;
        (m.up)(&tx).map_err(|x| format!("migration v{} ({}) failed and was rolled back: {x}", m.version, m.name))?;
        tx.pragma_update(None, "user_version", m.version).map_err(e)?;
        tx.commit().map_err(e)?;
        if let Some(after) = m.after {
            after(&dir);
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn tmp() -> std::path::PathBuf {
        static N: AtomicUsize = AtomicUsize::new(0);
        let d = std::env::temp_dir().join(format!("kmtest-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn ver(c: &Connection) -> i64 { c.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap() }
    fn backups(d: &Path) -> Vec<String> {
        std::fs::read_dir(d.join("backups")).map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into()).collect()).unwrap_or_default()
    }

    /// Fixture: what a v0.1.0 install looked like (single map, single background, no versioning).
    fn make_v010(d: &Path) {
        let c = Connection::open(d.join("map.db")).unwrap();
        c.execute_batch(
            "CREATE TABLE nodes(id TEXT PRIMARY KEY, monitor_id INTEGER, label TEXT NOT NULL DEFAULT '', icon TEXT NOT NULL DEFAULT 'server', x REAL NOT NULL, y REAL NOT NULL);
             CREATE TABLE links(id TEXT PRIMARY KEY, a TEXT NOT NULL, b TEXT NOT NULL);
             CREATE TABLE kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO nodes VALUES('n1',31,'','router',10,10),('n2',35,'x','server',200,10);
             INSERT INTO links VALUES('l1','n1','n2');
             INSERT INTO kv VALUES('bg_mime','image/png');",
        ).unwrap();
        std::fs::write(d.join("background.bin"), b"PNGDATA").unwrap();
    }

    #[test]
    fn fresh_database_gets_latest_schema_and_default_map() {
        let d = tmp();
        let c = open(d.join("map.db").to_str().unwrap()).unwrap();
        assert_eq!(ver(&c), schema_version());
        let maps = list_maps(&c).unwrap();
        assert_eq!(maps.len(), 1);
        assert_eq!(maps[0].name, "Utama");
        assert!(backups(&d).is_empty(), "nothing to back up on a fresh install");
    }

    #[test]
    fn v010_database_is_migrated_with_backup() {
        let d = tmp();
        make_v010(&d);
        let c = open(d.join("map.db").to_str().unwrap()).unwrap();
        assert_eq!(ver(&c), schema_version());
        let l = load_layout(&c, 1).unwrap();
        assert_eq!((l.nodes.len(), l.links.len()), (2, 1), "data survives the migration");
        let m = &list_maps(&c).unwrap()[0];
        assert!(m.has_bg, "background moved to map 1");
        assert!(kv_get(&c, "bg_mime").is_none());
        assert!(d.join("background-1.bin").exists() && !d.join("background.bin").exists());
        let b = backups(&d);
        assert!(b.iter().any(|n| n.starts_with("map.db.v1-")), "db backup: {b:?}");
        assert!(b.iter().any(|n| n.starts_with("background.bin.v1-")), "background backup: {b:?}");
        // the backup is a usable v0.1.0 database
        let bk = b.iter().find(|n| n.starts_with("map.db.v1-")).unwrap();
        let bc = Connection::open(d.join("backups").join(bk)).unwrap();
        let n: i64 = bc.query_row("SELECT COUNT(*) FROM nodes", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 2);
    }

    #[test]
    fn unversioned_current_schema_is_stamped_without_changes() {
        // v0.2.0-v0.4.x databases have the multi-map schema but user_version = 0
        let d = tmp();
        let path = d.join("map.db");
        {
            let c = open(path.to_str().unwrap()).unwrap();
            c.execute("INSERT INTO nodes(id, monitor_id, label, icon, x, y, map_id) VALUES ('a', 1, '', 'db', 1, 2, 1)", []).unwrap();
            c.pragma_update(None, "user_version", 0).unwrap();
        }
        let c = open(path.to_str().unwrap()).unwrap();
        assert_eq!(ver(&c), schema_version());
        assert_eq!(load_layout(&c, 1).unwrap().nodes.len(), 1);
        assert!(backups(&d).is_empty(), "no migration ran, so no backup");
    }

    #[test]
    fn newer_database_is_refused() {
        let d = tmp();
        let path = d.join("map.db");
        { let c = open(path.to_str().unwrap()).unwrap(); c.pragma_update(None, "user_version", schema_version() + 1).unwrap(); }
        let err = open(path.to_str().unwrap()).unwrap_err();
        assert!(err.contains("newer release"), "{err}");
    }

    #[test]
    fn reopening_is_idempotent() {
        let d = tmp();
        make_v010(&d);
        let p = d.join("map.db");
        drop(open(p.to_str().unwrap()).unwrap());
        let n = backups(&d).len();
        let c = open(p.to_str().unwrap()).unwrap();
        assert_eq!(load_layout(&c, 1).unwrap().nodes.len(), 2);
        assert_eq!(backups(&d).len(), n, "no extra backup when already up to date");
    }

    #[test]
    fn layout_and_map_operations_work_on_migrated_db() {
        let d = tmp();
        make_v010(&d);
        let mut c = open(d.join("map.db").to_str().unwrap()).unwrap();
        let id = create_map(&c, "Second").unwrap();
        save_layout(&mut c, id, &Layout { nodes: vec![Node { id: "z".into(), monitor_id: Some(5), label: "".into(), icon: "db".into(), x: 1.0, y: 2.0 }], links: vec![] }).unwrap();
        assert_eq!(load_layout(&c, id).unwrap().nodes.len(), 1);
        assert_eq!(load_layout(&c, 1).unwrap().nodes.len(), 2, "other maps untouched");
        assert!(delete_map(&mut c, id).unwrap());
        assert!(!delete_map(&mut c, 1).unwrap(), "the last map cannot be deleted");
    }
}
