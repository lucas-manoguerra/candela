//! Ordered collections of instrument identities for user watchlists.

use std::{collections::HashSet, fmt};

use thiserror::Error;

use crate::{instrument::InstrumentId, validation::is_valid_non_empty_trimmed_text};

/// Stable, opaque identity for a watchlist.
///
/// The value is supplied by the application or persistence boundary; this type
/// does not prescribe an ID generation strategy.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WatchlistId(String);

impl WatchlistId {
    /// Creates a watchlist identity from a non-empty opaque value.
    pub fn new(value: impl Into<String>) -> Result<Self, WatchlistIdError> {
        let value = value.into();
        if !is_valid_non_empty_trimmed_text(&value) {
            return Err(WatchlistIdError);
        }

        Ok(Self(value))
    }

    /// Returns the underlying opaque value.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WatchlistId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// User-facing watchlist name, preserved exactly as supplied.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct WatchlistName(String);

impl WatchlistName {
    /// Creates a name that is non-empty and has no surrounding/control whitespace.
    pub fn new(value: impl Into<String>) -> Result<Self, WatchlistNameError> {
        let value = value.into();
        if !is_valid_non_empty_trimmed_text(&value) {
            return Err(WatchlistNameError);
        }

        Ok(Self(value))
    }

    /// Returns the exact name without normalization.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for WatchlistName {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// An ordered, duplicate-free collection of instrument identities.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Watchlist {
    id: WatchlistId,
    name: WatchlistName,
    instruments: Vec<InstrumentId>,
}

impl Watchlist {
    /// Creates an empty watchlist with validated identity and name.
    pub fn new(id: WatchlistId, name: WatchlistName) -> Self {
        Self {
            id,
            name,
            instruments: Vec::new(),
        }
    }

    /// Returns the stable watchlist identity.
    pub fn id(&self) -> &WatchlistId {
        &self.id
    }

    /// Returns the current user-facing name.
    pub fn name(&self) -> &WatchlistName {
        &self.name
    }

    /// Replaces the user-facing name while preserving watchlist identity.
    pub fn rename(&mut self, name: WatchlistName) {
        self.name = name;
    }

    /// Returns instrument identities in their user-defined display order.
    pub fn instruments(&self) -> &[InstrumentId] {
        &self.instruments
    }

    /// Adds an instrument to the end of the watchlist.
    ///
    /// An instrument identity can occur only once in a watchlist.
    pub fn add(&mut self, instrument: InstrumentId) -> Result<(), WatchlistError> {
        if self.instruments.contains(&instrument) {
            return Err(WatchlistError::DuplicateInstrument);
        }

        self.instruments.push(instrument);
        Ok(())
    }

    /// Removes an instrument while preserving the relative order of remaining entries.
    pub fn remove(&mut self, instrument: &InstrumentId) -> Option<InstrumentId> {
        let index = self
            .instruments
            .iter()
            .position(|current| current == instrument)?;

        Some(self.instruments.remove(index))
    }

    /// Moves an existing instrument to its final zero-based position.
    ///
    /// `new_index` must be less than the current watchlist length.
    pub fn move_instrument(
        &mut self,
        instrument: &InstrumentId,
        new_index: usize,
    ) -> Result<(), WatchlistError> {
        let current_index = self
            .instruments
            .iter()
            .position(|current| current == instrument)
            .ok_or(WatchlistError::InstrumentNotFound)?;

        if new_index >= self.instruments.len() {
            return Err(WatchlistError::InvalidPosition);
        }

        let instrument = self.instruments.remove(current_index);
        self.instruments.insert(new_index, instrument);
        Ok(())
    }

    /// Replaces the display order with an exact permutation of current members.
    ///
    /// The operation is atomic: invalid permutations leave the watchlist unchanged.
    pub fn reorder(&mut self, ordered: Vec<InstrumentId>) -> Result<(), WatchlistError> {
        if ordered.len() != self.instruments.len() {
            return Err(WatchlistError::InvalidReorder);
        }

        let current: HashSet<&InstrumentId> = self.instruments.iter().collect();
        let mut seen = HashSet::with_capacity(ordered.len());

        for instrument in &ordered {
            if !current.contains(&instrument) || !seen.insert(instrument) {
                return Err(WatchlistError::InvalidReorder);
            }
        }

        self.instruments = ordered;
        Ok(())
    }
}

/// Error returned when a watchlist identity is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("watchlist identity must be non-empty, trimmed, and contain no control characters")]
pub struct WatchlistIdError;

/// Error returned when a watchlist name is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
#[error("watchlist name must be non-empty, trimmed, and contain no control characters")]
pub struct WatchlistNameError;

/// Error returned when a watchlist membership or ordering operation is invalid.
#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum WatchlistError {
    /// The instrument is already a member of the watchlist.
    #[error("instrument is already in the watchlist")]
    DuplicateInstrument,
    /// The requested instrument is not a member of the watchlist.
    #[error("instrument is not in the watchlist")]
    InstrumentNotFound,
    /// The requested final position is outside the current watchlist bounds.
    #[error("watchlist position is outside the valid range")]
    InvalidPosition,
    /// The new order is not an exact permutation of current members.
    #[error("new order must contain every current instrument exactly once")]
    InvalidReorder,
}
