//! Durable infrastructure adapters for Candela's framework-independent domain.

#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod error;
mod event_codec;
mod persistent_projection;
mod provider_message;
mod provider_message_store;
mod sqlite_schema;
mod sqlite_store;
mod trade_sequence_store;
mod workspace_state_store;

pub use error::StorageError;
pub use persistent_projection::{IngestedTradeUpdate, NewTrade, SqliteMarketTradeProjection};
pub use provider_message::{
    IngestedTradeDisposition, ProviderMessageId, ProviderMessageIdError, ProviderMessageKey,
};
pub use workspace_state_store::{
    SqliteWorkspaceStateStore, StoredWorkspaceState, WorkspaceStateError,
};
