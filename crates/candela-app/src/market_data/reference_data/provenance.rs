//! Curator provenance validation and immutable evidence records.

use std::str::FromStr;

use candela_domain::market_data::MarketTimestamp;

use super::manifest::ProvenanceRecord;

/// Source evidence retained alongside the loaded canonical catalog.
#[derive(Debug, Eq, PartialEq)]
pub struct ReferenceDataSource {
    uri: String,
    description: String,
}

impl ReferenceDataSource {
    /// Returns the source URI exactly as declared in the manifest.
    pub fn uri(&self) -> &str {
        &self.uri
    }

    /// Returns the curator's explanation of the evidence.
    pub fn description(&self) -> &str {
        &self.description
    }
}

/// Review context retained for one canonical record or exchange binding.
#[derive(Debug, Eq, PartialEq)]
pub struct ReferenceDataProvenance {
    rationale: String,
    reviewed_at: String,
    sources: Vec<ReferenceDataSource>,
}

impl ReferenceDataProvenance {
    /// Returns why the canonical identity or binding was accepted.
    pub fn rationale(&self) -> &str {
        &self.rationale
    }

    /// Returns the curator-supplied review timestamp.
    pub fn reviewed_at(&self) -> &str {
        &self.reviewed_at
    }

    /// Returns the evidence sources supporting the decision.
    pub fn sources(&self) -> &[ReferenceDataSource] {
        &self.sources
    }
}

pub(super) fn validate_provenance(
    record: ProvenanceRecord,
) -> Result<ReferenceDataProvenance, String> {
    if record.rationale.trim().is_empty() {
        return Err("provenance rationale must not be empty".to_owned());
    }
    if MarketTimestamp::from_str(record.reviewed_at.trim()).is_err() {
        return Err("provenance reviewed_at must be a valid RFC 3339 timestamp".to_owned());
    }
    if record.sources.is_empty() {
        return Err("provenance must include at least one source".to_owned());
    }

    let mut sources = Vec::with_capacity(record.sources.len());
    for source in record.sources {
        let uri = source.uri.trim();
        let description = source.description.trim();
        let Some((scheme, authority)) = uri.split_once("://") else {
            return Err("provenance source URI must use HTTP or HTTPS".to_owned());
        };
        let host = authority.split(['/', '?', '#']).next().unwrap_or_default();
        if !matches!(scheme, "http" | "https")
            || host.is_empty()
            || uri.chars().any(char::is_whitespace)
        {
            return Err("provenance source URI must be a valid HTTP or HTTPS URI".to_owned());
        }
        if description.is_empty() {
            return Err("provenance source description must not be empty".to_owned());
        }
        sources.push(ReferenceDataSource {
            uri: uri.to_owned(),
            description: description.to_owned(),
        });
    }

    Ok(ReferenceDataProvenance {
        rationale: record.rationale.trim().to_owned(),
        reviewed_at: record.reviewed_at.trim().to_owned(),
        sources,
    })
}
