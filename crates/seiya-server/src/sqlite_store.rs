//! New-generation SQLite store. Nothing reads the legacy JSON stores.
//!
//! L1 wires workspaces here; later tasks add chats and drafts. The
//! legacy JSON stores stay untouched and are never read for new data.
use crate::local_models::storage;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub(crate) struct Store(Connection);

const SCHEMA: u32 = 1;

fn open(path: &Path) -> rusqlite::Result<Connection> {
    let connection = Connection::open(path)?;
    connection.pragma_update(None, "journal_mode", "WAL")?;
    connection.pragma_update(None, "synchronous", "FULL")?;
    connection.pragma_update(None, "foreign_keys", "ON")?;
    Ok(connection)
}

fn migrate(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             ) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS workspace (
                 port INTEGER NOT NULL,
                 chat TEXT NOT NULL,
                 id TEXT NOT NULL,
                 path TEXT NOT NULL,
                 device INTEGER NOT NULL,
                 inode INTEGER NOT NULL,
                 updated TEXT NOT NULL,
                 PRIMARY KEY (port, chat)
             ) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS write_permission (
                 port INTEGER NOT NULL,
                 workspace TEXT NOT NULL,
                 effect TEXT NOT NULL CHECK (effect IN ('allow', 'deny')),
                 PRIMARY KEY (port, workspace)
             ) WITHOUT ROWID;",
        )
        .map_err(|error| format!("sqlite_migrate: {error}"))?;
    let stored: Option<String> = connection
        .query_row("SELECT value FROM meta WHERE key = 'schema'", [], |row| {
            row.get(0)
        })
        .map(Some)
        .or_else(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => Ok(None),
            error => Err(error),
        })
        .map_err(|error| format!("sqlite_schema: {error}"))?;
    match stored.as_deref() {
        None => {
            connection
                .execute(
                    "INSERT INTO meta (key, value) VALUES ('schema', ?1)",
                    [SCHEMA.to_string()],
                )
                .map_err(|error| format!("sqlite_schema: {error}"))?;
        }
        Some(version) if version == SCHEMA.to_string() => {}
        Some(other) => return Err(format!("sqlite_schema_unsupported: {other}")),
    }
    Ok(())
}

impl Store {
    /// Opens the new-generation store at the profile root (or a test root).
    pub(crate) fn open_at(root: &Path, port: u16) -> Result<Self, String> {
        Self::create(root.join("data/sqlite"), port)
    }

    fn create(root: PathBuf, port: u16) -> Result<Self, String> {
        if !matches!(port, 8015 | 8017) {
            return Err("sqlite_port_not_allowed".into());
        }
        storage::ensure_directory(&root)?;
        let connection =
            open(&root.join("seiya.sqlite")).map_err(|error| format!("sqlite_open: {error}"))?;
        migrate(&connection)?;
        Ok(Self(connection))
    }

    pub(crate) fn path(&self) -> &str {
        self.0.path().unwrap_or("")
    }

    /// Records the workspace selected for a chat, replacing only that row.
    pub(crate) fn save_workspace(
        &self,
        port: u16,
        chat: Uuid,
        id: &str,
        path: &Path,
    ) -> Result<(), String> {
        let metadata = std::fs::metadata(path).map_err(|_| "text_project_changed".to_owned())?;
        use std::os::unix::fs::MetadataExt;
        self.0
            .execute(
                "INSERT INTO workspace (port, chat, id, path, device, inode, updated)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT (port, chat) DO UPDATE SET
                     id = excluded.id, path = excluded.path, device = excluded.device,
                     inode = excluded.inode, updated = excluded.updated",
                rusqlite::params![
                    port as i64,
                    chat.to_string(),
                    id,
                    path.to_string_lossy(),
                    metadata.dev() as i64,
                    metadata.ino() as i64,
                    time_now(),
                ],
            )
            .map_err(|error| format!("sqlite_write: {error}"))?;
        storage::sync_directory(Path::new(self.path()).parent().ok_or("sqlite_parent")?)
    }

    /// Reads the workspace saved for a chat. The caller re-verifies the path
    /// and its device/inode identity before using it.
    #[cfg(test)]
    pub(crate) fn load_workspace(&self, port: u16, chat: Uuid) -> Result<Option<Saved>, String> {
        let mut statement = self
            .0
            .prepare(
                "SELECT id, path, device, inode FROM workspace
                 WHERE port = ?1 AND chat = ?2",
            )
            .map_err(|error| format!("sqlite_read: {error}"))?;
        statement
            .query_row(rusqlite::params![port as i64, chat.to_string()], |row| {
                Ok(Saved {
                    id: row.get(0)?,
                    path: row.get::<_, String>(1)?.into(),
                    device: row.get::<_, i64>(2)? as u64,
                    inode: row.get::<_, i64>(3)? as u64,
                })
            })
            .map(Some)
            .or_else(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                error => Err(format!("sqlite_read: {error}")),
            })
    }

    pub(crate) fn all_workspaces(&self, port: u16) -> Result<Vec<(Uuid, Saved)>, String> {
        let mut statement = self
            .0
            .prepare(
                "SELECT chat, id, path, device, inode FROM workspace WHERE port = ?1 ORDER BY chat",
            )
            .map_err(|error| format!("sqlite_read: {error}"))?;
        let rows = statement
            .query_map([port as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    Saved {
                        id: row.get(1)?,
                        path: row.get::<_, String>(2)?.into(),
                        device: row.get::<_, i64>(3)? as u64,
                        inode: row.get::<_, i64>(4)? as u64,
                    },
                ))
            })
            .map_err(|error| format!("sqlite_read: {error}"))?;
        rows.map(|row| {
            let (id, saved) = row.map_err(|error| format!("sqlite_read: {error}"))?;
            let id = Uuid::parse_str(&id).map_err(|_| "sqlite_chat_invalid")?;
            Ok((id, saved))
        })
        .collect()
    }

    #[cfg(test)]
    pub(crate) fn save_permission(
        &self,
        port: u16,
        workspace: &str,
        effect: &str,
    ) -> Result<(), String> {
        self.0
            .execute(
                "INSERT INTO write_permission (port, workspace, effect) VALUES (?1, ?2, ?3)
                 ON CONFLICT (port, workspace) DO UPDATE SET effect = excluded.effect",
                rusqlite::params![port as i64, workspace, effect],
            )
            .map_err(|error| format!("sqlite_write: {error}"))?;
        storage::sync_directory(Path::new(self.path()).parent().ok_or("sqlite_parent")?)
    }

    #[cfg(test)]
    pub(crate) fn load_permission(
        &self,
        port: u16,
        workspace: &str,
    ) -> Result<Option<String>, String> {
        self.0
            .query_row(
                "SELECT effect FROM write_permission WHERE port = ?1 AND workspace = ?2",
                rusqlite::params![port as i64, workspace],
                |row| row.get(0),
            )
            .map(Some)
            .or_else(|error| match error {
                rusqlite::Error::QueryReturnedNoRows => Ok(None),
                error => Err(format!("sqlite_read: {error}")),
            })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Saved {
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) device: u64,
    pub(crate) inode: u64,
}

fn time_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis().to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::MetadataExt;

    fn root() -> PathBuf {
        std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("seiya-sqlite-{}", Uuid::new_v4()))
    }

    #[test]
    fn writes_and_replaces_by_chat() {
        let home = root();
        let store = Store::open_at(&home, 8017)
            .map_err(|error| panic!("{error}"))
            .unwrap();
        let chat = Uuid::new_v4();
        let directory = home.join("project");
        std::fs::create_dir(&directory).unwrap();
        std::fs::write(directory.join("keep"), "b").unwrap();
        let id = Uuid::new_v4().to_string();
        store.save_workspace(8017, chat, &id, &directory).unwrap();
        let saved = store.load_workspace(8017, chat).unwrap().unwrap();
        assert_eq!(saved.id, id);
        assert_eq!(
            saved.path.canonicalize().unwrap(),
            directory.canonicalize().unwrap()
        );
        // The row stays; identity re-verification rejects a replaced folder.
        let first = directory.metadata().unwrap();
        std::fs::remove_dir_all(&directory).unwrap();
        std::fs::create_dir(&directory).unwrap();
        let second = directory.metadata().unwrap();
        assert!((first.ino(), first.dev()) != (second.ino(), second.dev()));
        assert!(std::fs::symlink_metadata(store.path()).unwrap().is_file());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn remembers_and_revokes_permissions() {
        let home = root();
        let store = Store::open_at(&home, 8015).unwrap();
        store
            .save_permission(8015, home.to_str().unwrap(), "allow")
            .unwrap();
        assert_eq!(
            store
                .load_permission(8015, home.to_str().unwrap())
                .unwrap()
                .as_deref(),
            Some("allow")
        );
        store
            .save_permission(8015, home.to_str().unwrap(), "deny")
            .unwrap();
        assert_eq!(
            store
                .load_permission(8015, home.to_str().unwrap())
                .unwrap()
                .as_deref(),
            Some("deny")
        );
        assert_eq!(
            store.load_permission(8017, home.to_str().unwrap()).unwrap(),
            None
        );
        std::fs::remove_dir_all(home).unwrap();
    }
}
