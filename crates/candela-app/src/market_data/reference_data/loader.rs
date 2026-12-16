//! Strict manifest parsing and transactional canonical catalog construction.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use candela_domain::{
    instrument::{
        Asset, AssetId, CanonicalContractSize, CanonicalDerivativeTerms, CanonicalInstrument,
        ExchangeAssetReference, InstrumentId, InstrumentKind, MarketCatalog, MarketCatalogError,
    },
    market::{
        AssetCode, ContractKind, DerivativeOptionType, Exchange, MarginModel, OptionContractTerms,
        OptionExerciseStyle, OptionSettlementStyle, StrikePrice,
    },
    market_data::{MarketTimestamp, Price, Volume},
};
use serde_json::Error as JsonError;
use thiserror::Error;

use super::manifest::{
    AssetRecord, ContractKindRecord, DerivativeRecord, ExerciseStyleRecord, InstrumentRecord,
    InstrumentRecordKind, Manifest, MarginModelRecord, OptionTypeRecord, SettlementStyleRecord,
};
use super::provenance::{ReferenceDataProvenance, validate_provenance};

const SUPPORTED_SCHEMA_VERSION: u32 = 1;

/// A fully validated in-memory canonical catalog and its audit provenance.
#[derive(Debug, Eq, PartialEq)]
pub struct CanonicalReferenceData {
    pub(super) catalog: MarketCatalog,
    schema_version: u32,
    provenance: BTreeMap<String, ReferenceDataProvenance>,
}

impl CanonicalReferenceData {
    /// Returns the fully validated catalog.
    pub fn catalog(&self) -> &MarketCatalog {
        &self.catalog
    }

    /// Returns the manifest schema version used to build this catalog.
    pub const fn schema_version(&self) -> u32 {
        self.schema_version
    }

    /// Returns provenance by stable manifest record key.
    ///
    /// Keys use `asset:<id>`, `instrument:<id>`, or
    /// `binding:<exchange>:<reference>` namespaces.
    pub fn provenance(&self, record_key: &str) -> Option<&ReferenceDataProvenance> {
        self.provenance.get(record_key)
    }

    /// Returns the number of retained provenance records.
    pub(super) fn provenance_record_count(&self) -> usize {
        self.provenance.len()
    }

    /// Provides mutation access only inside the reference-data application boundary.
    pub(super) fn catalog_mut(&mut self) -> &mut MarketCatalog {
        &mut self.catalog
    }
}

/// Errors returned when a canonical reference manifest cannot be loaded.
#[derive(Debug, Error)]
pub enum CanonicalReferenceDataError {
    /// The JSON document is malformed or violates the declared schema.
    #[error("canonical reference manifest is invalid: {0}")]
    InvalidManifest(#[from] JsonError),
    /// The manifest schema version is not supported.
    #[error("unsupported canonical reference manifest schema version `{0}`")]
    UnsupportedSchemaVersion(u32),
    /// A record is invalid; the key identifies the manifest entry.
    #[error("invalid canonical reference record `{record}`: {reason}")]
    InvalidRecord { record: String, reason: String },
    /// A canonical domain invariant rejected the candidate catalog.
    #[error("canonical reference catalog rejected a record: {0}")]
    Catalog(#[from] MarketCatalogError),
}

pub(super) fn load_manifest(
    input: &str,
) -> Result<CanonicalReferenceData, CanonicalReferenceDataError> {
    let manifest: Manifest = serde_json::from_str(input)?;
    if manifest.schema_version != SUPPORTED_SCHEMA_VERSION {
        return Err(CanonicalReferenceDataError::UnsupportedSchemaVersion(
            manifest.schema_version,
        ));
    }

    let mut catalog = MarketCatalog::new();
    let mut provenance = BTreeMap::new();
    let mut asset_ids = BTreeSet::new();
    let mut binding_keys = BTreeSet::new();
    let mut instrument_ids = BTreeSet::new();

    for record in manifest.assets {
        let key = format!("asset:{}", record.id);
        if !asset_ids.insert(record.id.clone()) {
            return Err(invalid(&key, "duplicate canonical asset ID"));
        }
        let review = validate_provenance(record.provenance.clone())
            .map_err(|reason| invalid(&key, reason))?;
        let asset = build_asset(&key, record)?;
        catalog.register_asset(asset)?;
        provenance.insert(key, review);
    }

    for record in manifest.exchange_asset_bindings {
        let key = format!("binding:{}:{}", record.exchange, record.reference);
        if !binding_keys.insert((record.exchange.clone(), record.reference.clone())) {
            return Err(invalid(&key, "duplicate exchange-scoped asset binding"));
        }
        let review = validate_provenance(record.provenance.clone())
            .map_err(|reason| invalid(&key, reason))?;
        let exchange = parse_exchange(&key, &record.exchange)?;
        let reference = ExchangeAssetReference::new(exchange, record.reference)
            .map_err(|error| invalid(&key, error.to_string()))?;
        let asset_id =
            AssetId::new(record.asset_id).map_err(|error| invalid(&key, error.to_string()))?;
        catalog.bind_asset_reference(reference, asset_id)?;
        provenance.insert(key, review);
    }

    for record in manifest.instruments {
        let key = format!("instrument:{}", record.id);
        if !instrument_ids.insert(record.id.clone()) {
            return Err(invalid(&key, "duplicate canonical instrument ID"));
        }
        let review = validate_provenance(record.provenance.clone())
            .map_err(|reason| invalid(&key, reason))?;
        let instrument = build_instrument(&key, record)?;
        catalog.register_instrument(instrument)?;
        provenance.insert(key, review);
    }

    Ok(CanonicalReferenceData {
        catalog,
        schema_version: manifest.schema_version,
        provenance,
    })
}

fn build_asset(
    record_key: &str,
    record: AssetRecord,
) -> Result<Asset, CanonicalReferenceDataError> {
    let id = AssetId::new(record.id).map_err(|error| invalid(record_key, error.to_string()))?;
    let code =
        AssetCode::new(record.code).map_err(|error| invalid(record_key, error.to_string()))?;
    Asset::new(id, code, record.display_name)
        .map_err(|error| invalid(record_key, error.to_string()))
}

fn build_instrument(
    record_key: &str,
    record: InstrumentRecord,
) -> Result<CanonicalInstrument, CanonicalReferenceDataError> {
    let id =
        InstrumentId::new(record.id).map_err(|error| invalid(record_key, error.to_string()))?;
    let base = AssetId::new(record.base_asset_id)
        .map_err(|error| invalid(record_key, error.to_string()))?;
    let quote = AssetId::new(record.quote_asset_id)
        .map_err(|error| invalid(record_key, error.to_string()))?;

    match (record.kind, record.derivative) {
        (InstrumentRecordKind::Spot, None) => Ok(CanonicalInstrument::new(
            id,
            InstrumentKind::Spot,
            base,
            quote,
        )),
        (InstrumentRecordKind::Spot, Some(_)) => Err(invalid(
            record_key,
            "spot instruments must not declare derivative terms",
        )),
        (InstrumentRecordKind::Derivative, None) => Err(invalid(
            record_key,
            "derivative instruments require complete derivative terms",
        )),
        (InstrumentRecordKind::Derivative, Some(terms)) => {
            let terms = build_derivative_terms(record_key, terms)?;
            Ok(CanonicalInstrument::new_derivative(id, base, quote, terms))
        }
    }
}

fn build_derivative_terms(
    record_key: &str,
    record: DerivativeRecord,
) -> Result<CanonicalDerivativeTerms, CanonicalReferenceDataError> {
    let margin_asset = parse_asset_id(record_key, record.margin_asset_id)?;
    let settlement_asset = parse_asset_id(record_key, record.settlement_asset_id)?;
    let size_asset = parse_asset_id(record_key, record.contract_size.asset_id)?;
    let amount = Volume::from_str(&record.contract_size.amount)
        .map_err(|error| invalid(record_key, error.to_string()))?;
    let contract_size = CanonicalContractSize::new(amount, size_asset)
        .map_err(|error| invalid(record_key, error.to_string()))?;
    let contract_kind = match record.contract_kind {
        ContractKindRecord::Perpetual => ContractKind::Perpetual,
        ContractKindRecord::DatedFuture { expiry } => ContractKind::DatedFuture {
            expiry: MarketTimestamp::from_str(&expiry)
                .map_err(|error| invalid(record_key, error.to_string()))?,
        },
        ContractKindRecord::Option {
            expiry,
            strike,
            option_type,
            exercise_style,
            settlement_style,
        } => {
            let expiry = MarketTimestamp::from_str(&expiry)
                .map_err(|error| invalid(record_key, error.to_string()))?;
            let strike =
                Price::from_str(&strike).map_err(|error| invalid(record_key, error.to_string()))?;
            let strike =
                StrikePrice::new(strike).map_err(|error| invalid(record_key, error.to_string()))?;
            let option_type = match option_type {
                OptionTypeRecord::Call => DerivativeOptionType::Call,
                OptionTypeRecord::Put => DerivativeOptionType::Put,
            };
            let exercise_style = match exercise_style {
                ExerciseStyleRecord::European => OptionExerciseStyle::European,
                ExerciseStyleRecord::American => OptionExerciseStyle::American,
                ExerciseStyleRecord::Bermudan => OptionExerciseStyle::Bermudan,
            };
            let settlement_style = match settlement_style {
                SettlementStyleRecord::CashSettled => OptionSettlementStyle::CashSettled,
                SettlementStyleRecord::PhysicalDelivery => OptionSettlementStyle::PhysicalDelivery,
            };
            ContractKind::Option {
                terms: OptionContractTerms::new(
                    expiry,
                    strike,
                    option_type,
                    exercise_style,
                    settlement_style,
                ),
            }
        }
    };
    let margin_model = match record.margin_model {
        MarginModelRecord::Linear => MarginModel::Linear,
        MarginModelRecord::Inverse => MarginModel::Inverse,
    };

    Ok(CanonicalDerivativeTerms::new(
        contract_kind,
        margin_model,
        margin_asset,
        settlement_asset,
        contract_size,
    ))
}

fn parse_asset_id(record_key: &str, value: String) -> Result<AssetId, CanonicalReferenceDataError> {
    AssetId::new(value).map_err(|error| invalid(record_key, error.to_string()))
}

fn parse_exchange(record_key: &str, value: &str) -> Result<Exchange, CanonicalReferenceDataError> {
    match value {
        "binance" => Ok(Exchange::Binance),
        "okx" => Ok(Exchange::Okx),
        "bingx" => Ok(Exchange::Bingx),
        "lbank" => Ok(Exchange::Lbank),
        "bitunix" => Ok(Exchange::Bitunix),
        "bybit" => Ok(Exchange::Bybit),
        _ => Err(invalid(
            record_key,
            format!("unsupported exchange `{value}`"),
        )),
    }
}

fn invalid(record: &str, reason: impl Into<String>) -> CanonicalReferenceDataError {
    CanonicalReferenceDataError::InvalidRecord {
        record: record.to_owned(),
        reason: reason.into(),
    }
}
