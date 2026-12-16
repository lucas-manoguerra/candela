//! Versioned, application-owned canonical market reference data.

pub mod catalog_runtime;

mod loader;
mod manifest;
mod provenance;

pub use loader::{CanonicalReferenceData, CanonicalReferenceDataError};
pub use provenance::{ReferenceDataProvenance, ReferenceDataSource};

/// Loads a complete canonical reference-data manifest into a fresh catalog.
///
/// The returned catalog is published only after every record has passed schema,
/// provenance, and domain consistency validation.
pub fn load_manifest(input: &str) -> Result<CanonicalReferenceData, CanonicalReferenceDataError> {
    loader::load_manifest(input)
}

/// Loads the reviewed reference-data manifest bundled with this application build.
pub fn load_embedded_manifest() -> Result<CanonicalReferenceData, CanonicalReferenceDataError> {
    load_manifest(include_str!("../../../reference-data/manifest.v1.json"))
}

#[cfg(test)]
mod tests;
