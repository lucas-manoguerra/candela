//! Private serialization schema for the curated canonical reference manifest.

use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Manifest {
    pub schema_version: u32,
    pub assets: Vec<AssetRecord>,
    pub exchange_asset_bindings: Vec<ExchangeAssetBindingRecord>,
    pub instruments: Vec<InstrumentRecord>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AssetRecord {
    pub id: String,
    pub code: String,
    pub display_name: String,
    pub provenance: ProvenanceRecord,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExchangeAssetBindingRecord {
    pub exchange: String,
    pub reference: String,
    pub asset_id: String,
    pub provenance: ProvenanceRecord,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct InstrumentRecord {
    pub id: String,
    pub kind: InstrumentRecordKind,
    pub base_asset_id: String,
    pub quote_asset_id: String,
    #[serde(default)]
    pub derivative: Option<DerivativeRecord>,
    pub provenance: ProvenanceRecord,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub(super) enum InstrumentRecordKind {
    Spot,
    Derivative,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DerivativeRecord {
    pub contract_kind: ContractKindRecord,
    pub margin_model: MarginModelRecord,
    pub margin_asset_id: String,
    pub settlement_asset_id: String,
    pub contract_size: ContractSizeRecord,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum ContractKindRecord {
    Perpetual,
    DatedFuture {
        expiry: String,
    },
    Option {
        expiry: String,
        strike: String,
        option_type: OptionTypeRecord,
        exercise_style: ExerciseStyleRecord,
        settlement_style: SettlementStyleRecord,
    },
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum MarginModelRecord {
    Linear,
    Inverse,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ContractSizeRecord {
    pub amount: String,
    pub asset_id: String,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum OptionTypeRecord {
    Call,
    Put,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ExerciseStyleRecord {
    European,
    American,
    Bermudan,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum SettlementStyleRecord {
    CashSettled,
    PhysicalDelivery,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ProvenanceRecord {
    pub rationale: String,
    pub reviewed_at: String,
    pub sources: Vec<SourceRecord>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceRecord {
    pub uri: String,
    pub description: String,
}
