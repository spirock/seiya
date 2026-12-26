//! New-generation SQLite store. Nothing reads the legacy JSON stores.
//!
//! L1 wires workspaces here; later tasks add chats and drafts. The
//! legacy JSON stores stay untouched and are never read for new data.
use crate::local_models::storage;
use rusqlite::{Connection, OptionalExtension};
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
             CREATE TABLE IF NOT EXISTS selected_gguf (
                 port INTEGER NOT NULL, id TEXT NOT NULL, model TEXT NOT NULL,
                 PRIMARY KEY(port,id), UNIQUE(port,model)
             ) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS chat_history (
                 port INTEGER NOT NULL, surface TEXT NOT NULL,
                 revision INTEGER NOT NULL, snapshot TEXT NOT NULL,
                 PRIMARY KEY(port, surface)
             ) WITHOUT ROWID;
             CREATE TABLE IF NOT EXISTS turn_receipt (
                 port INTEGER NOT NULL, chat TEXT NOT NULL, request TEXT NOT NULL,
                 state TEXT NOT NULL, PRIMARY KEY(port,chat,request)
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
    pub(crate) fn remember_gguf(&self, port: u16, model: &str) -> rusqlite::Result<String> {
        self.0.execute("INSERT INTO selected_gguf(port,id,model) VALUES(?1,?2,?3) ON CONFLICT(port,model) DO NOTHING",(port,Uuid::new_v4().to_string(),model))?;
        self.0.query_row(
            "SELECT id FROM selected_gguf WHERE port=?1 AND model=?2",
            (port, model),
            |r| r.get(0),
        )
    }

    pub(crate) fn selected_gguf(&self, port: u16, id: Uuid) -> rusqlite::Result<Option<String>> {
        self.0
            .query_row(
                "SELECT model FROM selected_gguf WHERE port=?1 AND id=?2",
                (port, id.to_string()),
                |r| r.get(0),
            )
            .optional()
    }
    #[cfg(test)]
    pub(crate) fn memory() -> Self {
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        Self(db)
    }

    pub(crate) fn history(
        &self,
        port: u16,
        surface: &str,
    ) -> rusqlite::Result<(i64, Option<String>)> {
        Ok(self
            .0
            .query_row(
                "SELECT revision,snapshot FROM chat_history WHERE port=?1 AND surface=?2",
                (port, surface),
                |r| Ok((r.get(0)?, Some(r.get(1)?))),
            )
            .optional()?
            .unwrap_or_default())
    }

    pub(crate) fn save_history(
        &self,
        port: u16,
        surface: &str,
        revision: i64,
        snapshot: &str,
    ) -> rusqlite::Result<bool> {
        let rows = if revision == 0 {
            self.0.execute(
                "INSERT INTO chat_history VALUES (?1,?2,1,?3) ON CONFLICT DO NOTHING",
                (port, surface, snapshot),
            )?
        } else {
            self.0.execute("UPDATE chat_history SET revision=revision+1,snapshot=?4 WHERE port=?1 AND surface=?2 AND revision=?3",
                (port,surface,revision,snapshot))?
        };
        Ok(rows == 1)
    }

    pub(crate) fn receipt(
        &self,
        port: u16,
        chat: &str,
        request: &str,
        state: Option<&str>,
    ) -> rusqlite::Result<Option<String>> {
        if let Some(state) = state {
            let rows = if state == "received" {
                self.0.execute(
                    "INSERT INTO turn_receipt VALUES (?1,?2,?3,'received') ON CONFLICT DO NOTHING",
                    (port, chat, request),
                )?
            } else {
                self.0.execute("UPDATE turn_receipt SET state=?4 WHERE port=?1 AND chat=?2 AND request=?3 AND state='received'",(port,chat,request,state))?
            };
            return Ok((rows == 1).then(|| state.to_owned()));
        }
        self.0
            .query_row(
                "SELECT state FROM turn_receipt WHERE port=?1 AND chat=?2 AND request=?3",
                (port, chat, request),
                |r| r.get(0),
            )
            .optional()
    }

    /// Opens the new-generation store at the profile root (or a test root).
    pub(crate) fn open_at(root: &Path, port: u16) -> Result<Self, String> {
        Self::create(root.join("data/sqlite"), port)
    }

    fn create(root: PathBuf, port: u16) -> Result<Self, String> {
        if !matches!(port, 8015 | 8017) {
            return Err("sqlite_port_not_allowed".into());
        }
        storage::ensure_directory(&root)?;
        let path = root.join("seiya.sqlite");
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .map_err(|_| "sqlite_open")?;
        let m = file.metadata().map_err(|_| "sqlite_metadata")?;
        if !m.is_file()
            || m.nlink() != 1
            || m.uid() != root.metadata().map_err(|_| "sqlite_metadata")?.uid()
        {
            return Err("sqlite_private_required".into());
        }
        // Early builds created 0644 files inside the private directory.
        // Restrict only this open descriptor, preserving all existing rows.
        if m.mode() & 0o077 != 0 {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|_| "sqlite_private_required")?;
        }
        let connection = open(&path).map_err(|error| format!("sqlite_open: {error}"))?;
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
        identity: (u64, u64),
    ) -> Result<(), String> {
        let metadata = std::fs::metadata(path).map_err(|_| "text_project_changed".to_owned())?;
        use std::os::unix::fs::MetadataExt;
        if (metadata.dev(), metadata.ino()) != identity || path.to_str().is_none() {
            return Err("text_project_changed".into());
        }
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
        Ok(())
    }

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
    fn history_reopens_without_replaying_or_overwriting_another_tab() {
        let root = root();
        let db = Store::open_at(&root, 8017).unwrap();
        assert!(db.save_history(8017, "main", 0, "draft").unwrap());
        let selection = db.remember_gguf(8017, "model").unwrap();
        let path = PathBuf::from(db.path());
        assert!(db
            .receipt(8017, "a", "b", Some("received"))
            .unwrap()
            .is_some());
        drop(db);
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        let db = Store::open_at(&root, 8017).unwrap();
        assert_eq!(path.metadata().unwrap().mode() & 0o777, 0o600);
        assert_eq!(selection, db.remember_gguf(8017, "model").unwrap());
        let id = Uuid::parse_str(&selection).unwrap();
        assert_eq!(
            db.selected_gguf(8017, id).unwrap().as_deref(),
            Some("model")
        );
        assert_eq!(db.selected_gguf(8015, id).unwrap(), None);
        assert!(!db.save_history(8017, "main", 0, "old").unwrap());
        assert_eq!(db.history(8017, "main").unwrap(), (1, Some("draft".into())));
        assert_eq!(db.history(8015, "main").unwrap(), (0, None));
        assert_eq!(db.history(8017, "solo").unwrap(), (0, None));
        assert!(db
            .receipt(8017, "a", "b", Some("received"))
            .unwrap()
            .is_none());
        assert!(db
            .receipt(8017, "a", "b", Some("complete"))
            .unwrap()
            .is_some());
        assert_eq!(
            db.receipt(8017, "a", "b", None).unwrap().as_deref(),
            Some("complete")
        );
        drop(db);
        std::fs::remove_dir_all(root).unwrap();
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
        let m = directory.metadata().unwrap();
        store
            .save_workspace(8017, chat, &id, &directory, (m.dev(), m.ino()))
            .unwrap();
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
        assert!(store
            .save_workspace(8017, chat, &id, &directory, (first.dev(), first.ino()))
            .is_err());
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
