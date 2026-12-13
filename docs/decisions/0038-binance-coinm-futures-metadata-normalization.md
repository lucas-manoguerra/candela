# ADR-0038: Binance COIN-M Futures metadata normalization

- Status: Accepted
- Date: 2026-12-08

## Context

COIN-M exchangeInfo differs from USD-M. Order quantity filters count contracts, while contractSize expresses each contract value in the quote asset. Margin asset can differ from base and quote.

## Decision

- Isolate the COIN-M parser from transport and authentication.
- Preserve provider symbol/pair, raw contract type/status, base/quote/margin tickers, and lifecycle timestamps.
- Require positive contractSize and represent it as domain ContractSize denominated in quote asset. Never infer canonical AssetId from ticker.
- Parse PRICE_FILTER, LOT_SIZE, and MARKET_LOT_SIZE independently. Quantities are contract counts; zero disables corresponding constraints.
- Preserve unknown provider values; normalize only recognized statuses.
- Reject duplicate symbols and recognized filters; ignore unknown filters.

## Consequences

COIN-M multipliers and contract-count constraints cannot be confused with USD-M quantity semantics. Canonical identity remains a separate concern.
