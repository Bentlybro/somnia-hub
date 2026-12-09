//! SQLite store: project registry, SDK fingerprints.
use crate::error::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProjectRow {
    pub id: String,
    pub path: String,
    pub name: String,
    pub kind: String, // avatar|world|wearable|general|unknown
    pub favorite: bool,
    pub tags: Vec<String>,
    pub added_at: i64,
    pub last_opened_at: Option<i64>,
    pub unity_override: Option<String>,
    pub sdk_release: Option<String>,
}

pub struct Db {
    conn: Connection,
}

const MIGRATIONS: &[&str] = &[
    "CREATE TABLE projects (
        id TEXT PRIMARY KEY, path TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
        kind TEXT NOT NULL DEFAULT 'unknown', favorite INTEGER NOT NULL DEFAULT 0,
        tags TEXT NOT NULL DEFAULT '[]', added_at INTEGER NOT NULL, last_opened_at INTEGER,
        unity_override TEXT, sdk_release TEXT);
     CREATE TABLE sdk_fingerprints (fingerprint TEXT PRIMARY KEY, release TEXT NOT NULL);",
];

fn row(r: &rusqlite::Row) -> rusqlite::Result<ProjectRow> {
    let tags: String = r.get(5)?;
    Ok(ProjectRow {
        id: r.get(0)?,
        path: r.get(1)?,
        name: r.get(2)?,
        kind: r.get(3)?,
        favorite: r.get::<_, i64>(4)? != 0,
        tags: serde_json::from_str(&tags).unwrap_or_default(),
        added_at: r.get(6)?,
        last_opened_at: r.get(7)?,
        unity_override: r.get(8)?,
        sdk_release: r.get(9)?,
    })
}

const COLS: &str = "id,path,name,kind,favorite,tags,added_at,last_opened_at,unity_override,sdk_release";

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        Self::init(Connection::open(path)?)
    }
    pub fn memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }
    fn init(conn: Connection) -> Result<Db> {
        conn.pragma_update(None, "journal_mode", "WAL").ok();
        let v: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        for (i, m) in MIGRATIONS.iter().enumerate().skip(v as usize) {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(m)?;
            tx.pragma_update(None, "user_version", (i + 1) as i64)?;
            tx.commit()?;
        }
        Ok(Db { conn })
    }

    /// Insert, or return the existing row when the path is already registered.
    pub fn add_project(&self, path: &str, name: &str, now: i64) -> Result<ProjectRow> {
        if let Some(p) = self.get_by_path(path)? {
            return Ok(p);
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO projects (id,path,name,added_at) VALUES (?1,?2,?3,?4)",
            params![id, path, name, now],
        )?;
        Ok(self.get(&id)?.expect("just inserted"))
    }
    pub fn get(&self, id: &str) -> Result<Option<ProjectRow>> {
        Ok(self.conn.query_row(&format!("SELECT {COLS} FROM projects WHERE id=?1"), [id], row).optional()?)
    }
    pub fn get_by_path(&self, path: &str) -> Result<Option<ProjectRow>> {
        Ok(self.conn.query_row(&format!("SELECT {COLS} FROM projects WHERE path=?1"), [path], row).optional()?)
    }
    pub fn list_projects(&self) -> Result<Vec<ProjectRow>> {
        let mut st = self.conn.prepare(&format!("SELECT {COLS} FROM projects ORDER BY favorite DESC, COALESCE(last_opened_at, added_at) DESC"))?;
        Ok(st.query_map([], row)?.collect::<std::result::Result<_, _>>()?)
    }
    pub fn remove_project(&self, id: &str) -> Result<bool> {
        Ok(self.conn.execute("DELETE FROM projects WHERE id=?1", [id])? > 0)
    }
    pub fn set_favorite(&self, id: &str, fav: bool) -> Result<()> {
        self.conn.execute("UPDATE projects SET favorite=?2 WHERE id=?1", params![id, fav as i64])?;
        Ok(())
    }
    pub fn set_tags(&self, id: &str, tags: &[String]) -> Result<()> {
        self.conn.execute("UPDATE projects SET tags=?2 WHERE id=?1", params![id, serde_json::to_string(tags)?])?;
        Ok(())
    }
    pub fn set_kind(&self, id: &str, kind: &str) -> Result<()> {
        self.conn.execute("UPDATE projects SET kind=?2 WHERE id=?1", params![id, kind])?;
        Ok(())
    }
    pub fn set_name(&self, id: &str, name: &str) -> Result<()> {
        self.conn.execute("UPDATE projects SET name=?2 WHERE id=?1", params![id, name])?;
        Ok(())
    }
    pub fn set_path(&self, id: &str, path: &str) -> Result<()> {
        self.conn.execute("UPDATE projects SET path=?2 WHERE id=?1", params![id, path])?;
        Ok(())
    }
    pub fn set_unity_override(&self, id: &str, v: Option<&str>) -> Result<()> {
        self.conn.execute("UPDATE projects SET unity_override=?2 WHERE id=?1", params![id, v])?;
        Ok(())
    }
    pub fn touch_opened(&self, id: &str, now: i64) -> Result<()> {
        self.conn.execute("UPDATE projects SET last_opened_at=?2 WHERE id=?1", params![id, now])?;
        Ok(())
    }
    pub fn set_sdk_release(&self, id: &str, release: Option<&str>) -> Result<()> {
        self.conn.execute("UPDATE projects SET sdk_release=?2 WHERE id=?1", params![id, release])?;
        Ok(())
    }
    pub fn record_fingerprint(&self, fp: &str, release: &str) -> Result<()> {
        self.conn.execute("INSERT OR REPLACE INTO sdk_fingerprints VALUES (?1,?2)", params![fp, release])?;
        Ok(())
    }
    pub fn release_for_fingerprint(&self, fp: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT release FROM sdk_fingerprints WHERE fingerprint=?1", [fp], |r| r.get(0)).optional()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crud_and_ordering() {
        let db = Db::memory().unwrap();
        let a = db.add_project("F:/a", "A", 100).unwrap();
        let b = db.add_project("F:/b", "B", 200).unwrap();
        assert_eq!(db.add_project("F:/a", "dup", 300).unwrap().id, a.id, "same path is idempotent");
        assert_eq!(db.list_projects().unwrap()[0].id, b.id, "newest first");
        db.set_favorite(&a.id, true).unwrap();
        db.set_tags(&a.id, &["x".into(), "y".into()]).unwrap();
        db.set_kind(&a.id, "world").unwrap();
        db.touch_opened(&a.id, 500).unwrap();
        let l = db.list_projects().unwrap();
        assert_eq!(l[0].id, a.id, "favorite first");
        assert_eq!((l[0].kind.as_str(), l[0].tags.len(), l[0].last_opened_at), ("world", 2, Some(500)));
        assert!(db.remove_project(&b.id).unwrap() && !db.remove_project(&b.id).unwrap());
        db.record_fingerprint("ff", "3.2.1").unwrap();
        assert_eq!(db.release_for_fingerprint("ff").unwrap().as_deref(), Some("3.2.1"));
        assert_eq!(db.release_for_fingerprint("zz").unwrap(), None);
    }
    #[test]
    fn migrations_are_idempotent_on_disk() {
        let t = tempfile::tempdir().unwrap();
        let p = t.path().join("x.db");
        Db::open(&p).unwrap().add_project("F:/a", "A", 1).unwrap();
        assert_eq!(Db::open(&p).unwrap().list_projects().unwrap().len(), 1);
    }
}
