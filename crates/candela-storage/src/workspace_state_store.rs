//! SQLite persistence for versioned desktop workspace state.

use std::{path::Path, time::Duration};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use thiserror::Error;

/// A persisted snapshot belonging to one named workspace.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredWorkspaceState {
    /// Stable workspace identifier.
    pub workspace_id: String,
    /// Application-defined schema version for the serialized state.
    pub schema_version: u32,
    /// Monotonically increasing revision assigned by the store.
    pub revision: u64,
    /// JSON snapshot, retained as text to keep this adapter UI-framework agnostic.
    pub state_json: String,
}

/// Errors returned by the workspace state store.
#[derive(Debug, Error)]
pub enum WorkspaceStateError {
    /// SQLite could not read or write the workspace database.
    #[error("workspace state database operation failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// The supplied workspace identifier is empty or whitespace-only.
    #[error("workspace identifier must not be empty")]
    EmptyWorkspaceId,
    /// The supplied schema version is zero, which is reserved.
    #[error("workspace schema version must be greater than zero")]
    InvalidSchemaVersion,
    /// The supplied snapshot is not valid JSON.
    #[error("workspace state must be valid JSON: {0}")]
    InvalidJson(#[from] serde_json::Error),
    /// The persisted revision cannot be represented by the host platform.
    #[error("workspace state revision is outside the supported range")]
    InvalidRevision,
}

/// Durable SQLite storage for independent, versioned workspace snapshots.
///
/// This store uses its own database file and does not share the append-only
/// market event journal. Callers own serialization and schema migration policy.
pub struct SqliteWorkspaceStateStore {
    connection: Connection,
}

impl SqliteWorkspaceStateStore {
    /// Opens or creates a file-backed workspace database.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, WorkspaceStateError> {
        let path = path.as_ref();
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            std::fs::create_dir_all(parent)
                .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        }
        let connection = Connection::open(path)?;
        Self::from_connection(connection)
    }

    /// Creates an isolated in-memory workspace database, primarily for tests.
    pub fn open_in_memory() -> Result<Self, WorkspaceStateError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, WorkspaceStateError> {
        connection.busy_timeout(Duration::from_secs(5))?;
        connection.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE IF NOT EXISTS workspace_states (
                 workspace_id TEXT PRIMARY KEY NOT NULL,
                 schema_version INTEGER NOT NULL CHECK (schema_version > 0),
                 revision INTEGER NOT NULL CHECK (revision > 0),
                 state_json TEXT NOT NULL CHECK (json_valid(state_json)),
                 updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
             );",
        )?;
        Ok(Self { connection })
    }

    /// Loads the latest snapshot for a workspace, if one has been saved.
    pub fn load(
        &self,
        workspace_id: &str,
    ) -> Result<Option<StoredWorkspaceState>, WorkspaceStateError> {
        validate_workspace_id(workspace_id)?;
        self.connection
            .query_row(
                "SELECT workspace_id, schema_version, revision, state_json
                 FROM workspace_states WHERE workspace_id = ?1",
                [workspace_id],
                |row| {
                    let schema_version: i64 = row.get(1)?;
                    let revision: i64 = row.get(2)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        schema_version,
                        revision,
                        row.get::<_, String>(3)?,
                    ))
                },
            )
            .optional()?
            .map(|(workspace_id, schema_version, revision, state_json)| {
                Ok(StoredWorkspaceState {
                    workspace_id,
                    schema_version: u32::try_from(schema_version)
                        .map_err(|_| WorkspaceStateError::InvalidSchemaVersion)?,
                    revision: u64::try_from(revision)
                        .map_err(|_| WorkspaceStateError::InvalidRevision)?,
                    state_json,
                })
            })
            .transpose()
    }

    /// Atomically stores a JSON snapshot and returns its new revision.
    ///
    /// Revisions are incremented inside an immediate SQLite transaction so
    /// concurrent writers cannot allocate the same revision.
    pub fn save(
        &mut self,
        workspace_id: &str,
        schema_version: u32,
        state_json: &str,
    ) -> Result<u64, WorkspaceStateError> {
        validate_workspace_id(workspace_id)?;
        if schema_version == 0 {
            return Err(WorkspaceStateError::InvalidSchemaVersion);
        }
        let _: serde_json::Value = serde_json::from_str(state_json)?;
        let transaction = self
            .connection
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let current: Option<i64> = transaction
            .query_row(
                "SELECT revision FROM workspace_states WHERE workspace_id = ?1",
                [workspace_id],
                |row| row.get(0),
            )
            .optional()?;
        let revision = current
            .unwrap_or(0)
            .checked_add(1)
            .ok_or(WorkspaceStateError::InvalidRevision)?;
        transaction.execute(
            "INSERT INTO workspace_states (workspace_id, schema_version, revision, state_json)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(workspace_id) DO UPDATE SET
                 schema_version = excluded.schema_version,
                 revision = excluded.revision,
                 state_json = excluded.state_json,
                 updated_at = CURRENT_TIMESTAMP",
            params![
                workspace_id,
                i64::from(schema_version),
                revision,
                state_json
            ],
        )?;
        transaction.commit()?;
        u64::try_from(revision).map_err(|_| WorkspaceStateError::InvalidRevision)
    }

    /// Removes a workspace snapshot. Returns whether a row was deleted.
    pub fn delete(&mut self, workspace_id: &str) -> Result<bool, WorkspaceStateError> {
        validate_workspace_id(workspace_id)?;
        let deleted = self.connection.execute(
            "DELETE FROM workspace_states WHERE workspace_id = ?1",
            [workspace_id],
        )?;
        Ok(deleted != 0)
    }
}

fn validate_workspace_id(workspace_id: &str) -> Result<(), WorkspaceStateError> {
    if workspace_id.trim().is_empty() {
        return Err(WorkspaceStateError::EmptyWorkspaceId);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{SqliteWorkspaceStateStore, WorkspaceStateError};

    #[test]
    fn saves_and_loads_versioned_snapshots_with_monotonic_revisions() {
        let mut store = SqliteWorkspaceStateStore::open_in_memory().unwrap();
        let first = store.save("default", 1, r#"{"panels":["chart"]}"#).unwrap();
        let second = store
            .save("default", 2, r#"{"panels":["chart","watchlist"]}"#)
            .unwrap();

        assert_eq!((first, second), (1, 2));
        let state = store.load("default").unwrap().unwrap();
        assert_eq!(state.workspace_id, "default");
        assert_eq!(state.schema_version, 2);
        assert_eq!(state.revision, 2);
        assert_eq!(state.state_json, r#"{"panels":["chart","watchlist"]}"#);
    }

    #[test]
    fn keeps_workspaces_isolated() {
        let mut store = SqliteWorkspaceStateStore::open_in_memory().unwrap();
        store.save("primary", 1, "{}").unwrap();
        assert!(store.load("secondary").unwrap().is_none());
    }

    #[test]
    fn rejects_invalid_identifiers_versions_and_json() {
        let mut store = SqliteWorkspaceStateStore::open_in_memory().unwrap();
        assert!(matches!(
            store.save(" ", 1, "{}"),
            Err(WorkspaceStateError::EmptyWorkspaceId)
        ));
        assert!(matches!(
            store.save("default", 0, "{}"),
            Err(WorkspaceStateError::InvalidSchemaVersion)
        ));
        assert!(matches!(
            store.save("default", 1, "{"),
            Err(WorkspaceStateError::InvalidJson(_))
        ));
    }

    #[test]
    fn deletes_only_the_requested_workspace() {
        let mut store = SqliteWorkspaceStateStore::open_in_memory().unwrap();
        store.save("one", 1, "{}").unwrap();
        store.save("two", 1, "{}").unwrap();
        assert!(store.delete("one").unwrap());
        assert!(!store.delete("one").unwrap());
        assert!(store.load("one").unwrap().is_none());
        assert!(store.load("two").unwrap().is_some());
    }
}
