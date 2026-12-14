//! Application-owned workspace persistence and compatibility checks.

use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::AtomicU64,
    },
};

use candela_storage::SqliteWorkspaceStateStore;
use gpui::component::dock::DockAreaState;
use tracing::{info, warn};

const WORKSPACE_ID: &str = "default";
const WORKSPACE_SCHEMA_VERSION: u32 = 1;
const DOCK_LAYOUT_VERSION: usize = 1;

/// Shared persistence resources for the desktop shell.
pub(crate) struct WorkspacePersistence {
    pub(crate) restored_state: Option<DockAreaState>,
    pub(crate) store: Option<Arc<Mutex<SqliteWorkspaceStateStore>>>,
    pub(crate) generation: Arc<AtomicU64>,
}

impl WorkspacePersistence {
    /// Opens the per-user database and loads a compatible default workspace.
    ///
    /// An unavailable or incompatible snapshot is deliberately left untouched:
    /// the shell starts with its default layout and a later explicit layout
    /// change may replace it only when the stored schema was compatible.
    pub(crate) fn open() -> Self {
        let generation = Arc::new(AtomicU64::new(0));
        let Some(path) = workspace_database_path() else {
            warn!("Could not determine the Candela application data directory; workspace persistence is disabled");
            return Self {
                restored_state: None,
                store: None,
                generation,
            };
        };

        let store = match SqliteWorkspaceStateStore::open(path) {
            Ok(store) => Arc::new(Mutex::new(store)),
            Err(error) => {
                warn!(%error, "Could not open workspace database; workspace persistence is disabled");
                return Self {
                    restored_state: None,
                    store: None,
                    generation,
                };
            }
        };

        let restored_state = match store.lock() {
            Ok(store) => match store.load(WORKSPACE_ID) {
                Ok(Some(snapshot)) => {
                    if snapshot.schema_version != WORKSPACE_SCHEMA_VERSION {
                        warn!(
                            stored = snapshot.schema_version,
                            supported = WORKSPACE_SCHEMA_VERSION,
                            "Ignoring workspace snapshot with an unsupported schema version"
                        );
                        None
                    } else {
                        match serde_json::from_str::<DockAreaState>(&snapshot.state_json) {
                            Ok(state) if state.version == Some(DOCK_LAYOUT_VERSION) => {
                                info!(revision = snapshot.revision, "Restored saved workspace layout");
                                Some(state)
                            }
                            Ok(state) => {
                                warn!(
                                    stored = ?state.version,
                                    supported = DOCK_LAYOUT_VERSION,
                                    "Ignoring workspace snapshot with an unsupported dock layout version"
                                );
                                None
                            }
                            Err(error) => {
                                warn!(%error, "Ignoring invalid workspace layout JSON");
                                None
                            }
                        }
                    }
                }
                Ok(None) => None,
                Err(error) => {
                    warn!(%error, "Could not read saved workspace layout");
                    None
                }
            },
            Err(error) => {
                warn!(%error, "Workspace database lock was poisoned");
                None
            }
        };

        Self {
            restored_state,
            store: Some(store),
            generation,
        }
    }
}

fn workspace_database_path() -> Option<PathBuf> {
    directories::ProjectDirs::from("org", "Candela", "Candela")
        .map(|directories| directories.data_local_dir().join("workspace.sqlite3"))
}
