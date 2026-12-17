# Canonical market reference manifest, schema version 1

The desktop application bundles its reviewed canonical reference-data input at `crates/candela-app/reference-data/manifest.v1.json`. The file is JSON, UTF-8 without a byte-order mark, and declares `schema_version: 1`. Unknown fields and schema versions are rejected; all record IDs are explicit opaque identities.

The bundled manifest contains the initial reviewed Bybit Inverse market-reference set: Bitcoin, Ether, and US Dollar assets; exact Bybit market-metadata bindings for BTC, ETH, and USD; and the BTCUSD and ETHUSD inverse perpetual identities. These records enable the corresponding Bybit Inverse discovery mappings. The manifest deliberately does not define wallet, deposit, withdrawal, chain, or account-collateral identities. An empty manifest remains valid for deployments that have not curated provider references.

## Top-level structure

```json
{
  "schema_version": 1,
  "assets": [],
  "exchange_asset_bindings": [],
  "instruments": []
}
```

All four fields are required in the bundled artifact. The loader accepts omitted record arrays as empty for forward-compatible construction in tests, but the checked-in artifact always includes them.

## Asset records

Each asset contains:

- `id`: explicitly assigned stable `AssetId`; never generated from a ticker.
- `code`: canonical uppercase ASCII asset code (display/denomination metadata, not identity).
- `display_name`: human-readable name.
- `provenance`: mandatory review rationale, RFC 3339 `reviewed_at`, and one or more HTTP(S) source records (`uri`, `description`).

## Exchange asset bindings

Each binding contains exact `exchange`, opaque provider-native `reference`, canonical `asset_id`, and its own provenance. Supported exchange identifiers are `binance`, `okx`, `bingx`, `lbank`, `bitunix`, and `bybit`. A reference must be scoped to the source namespace whose semantics the consumer actually uses; it may be a market-instrument metadata code when the provider endpoint defines that scope, but must not imply wallet, deposit, withdrawal, or network identity. Include a network discriminator when the source exposes one and the binding represents a network-specific asset. References are never matched by ticker or display name.

## Canonical instruments

Every instrument has explicit `id`, `kind`, `base_asset_id`, `quote_asset_id`, and provenance. `kind` is `spot` or `derivative`. Spot records must omit `derivative`. Derivative records must include all fields:

- `contract_kind`: tagged object with `kind` equal to `perpetual`, `dated_future` (plus RFC 3339 `expiry`), or `option` (plus `expiry`, positive decimal `strike`, `option_type`, `exercise_style`, and `settlement_style`).
- `margin_model`: `linear` or `inverse`.
- `margin_asset_id`: stable canonical identity of the provider-defined reference margin denomination of the contract. It is not the set of assets eligible as collateral for a particular account or margin mode.
- `settlement_asset_id`: stable canonical identity of the asset in which the contract settles realized PnL and other documented settlement flows; it is independent of `margin_asset_id`.
- `contract_size`: positive exact decimal string `amount` and stable `asset_id` denomination.

Option enum values are `call`/`put`, `european`/`american`/`bermudan`, and `cash_settled`/`physical_delivery`. Decimal quantities and strikes are strings to avoid binary floating-point conversion.

## Validation and publication

The application loader parses into private DTOs, validates provenance and explicit IDs, then builds a fresh `MarketCatalog` in dependency order: assets, exchange bindings, instruments. Domain registration enforces unknown-asset and canonical identity conflicts. The candidate is returned only if every record succeeds; no partial catalog is exposed. Provenance remains available by `asset:<id>`, `binding:<exchange>:<reference>`, and `instrument:<id>` keys.

No exchange endpoint may create canonical identities. Ambiguous or unsupported mappings fail closed. A source URL is evidence for a reviewed decision, not automatic proof of cross-exchange equivalence.

## Curation and change review

Manifest changes must be reviewed as identity changes, with provenance updated alongside the record. Stable IDs are not casually renamed or reassigned. Do not add demonstration assets or guessed mappings. If evidence is insufficient, leave the manifest empty or omit the unresolved record. Runtime listing/status/rule state is not stored in this manifest and remains non-durable as specified by [ADR-0075](../decisions/0075-market-catalog-ownership-and-reference-data-bootstrap.md).
