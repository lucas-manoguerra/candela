# ADR-0030: Native local-first desktop product boundary

- Status: Accepted
- Date: 2026-12-13

## Context

Candela is the replacement product for the existing browser-based TradingView clone. The target is one native desktop application implemented in Rust and built on GPUI, distributed for Windows, macOS, and Linux. The browser application is not a parallel product target.

The application must not require user registration, sign-in, a hosted identity service, or a mandatory application backend. The native client owns its workspace, preferences, layouts, watchlists, and local application state.

Market data is obtained from external providers through provider-specific adapters. Public market-data endpoints should be used without credentials where supported. If a future provider or trading feature requires credentials, those credentials authorize access to that provider only; they do not create a Candela user account or change the local-first product boundary.

The chart engine remains a separate reusable Rust library. Its core must remain independent of GPUI and the Candela application.

## Decision

1. Candela ships as a native desktop application for Windows, macOS, and Linux. GPUI is the selected UI framework, subject to the compatibility gates in ADR-0002.
2. Candela has no user-account, registration, sign-in, session, or application-level identity subsystem.
3. Core application workflows must work without a Candela-hosted server. Local persistence is the source of truth for user-owned workspace state.
4. SQLite remains the default durable local store. Database migrations, backups, and recovery are application responsibilities.
5. Market-data providers are isolated behind provider adapters. Public market-data access must not require user credentials when the provider supports it.
6. Provider credentials, if later needed for private provider APIs, are optional provider-scoped secrets and must be stored separately from ordinary workspace data using the platform's secure credential facilities.
7. The existing web application is a migration reference only. It is not a runtime dependency or a long-term parallel product. Its capabilities and data contracts may be inspected and reimplemented in Rust; its authentication stack and web-specific infrastructure are not carried forward.
8. The native chart renderer and chart interaction are implemented in Rust. The chart core remains GPUI-independent and is consumed through a narrow desktop adapter.

## Consequences

- No auth routes, account tables, user sessions, or hosted identity dependencies are required in the target application.
- No mandatory application server or network connection is required to open the app or access locally persisted workspaces.
- Market-data connectivity can fail independently of local workspace access.
- Provider authentication, where applicable, is not confused with application authentication.
- The web implementation can be retired after feature parity, data migration, and release acceptance are complete.
- Windows, macOS, and Linux packaging and platform-specific secure storage require explicit validation.

## Acceptance criteria

- A fresh installation opens directly into a usable local workspace without registration or sign-in.
- The app can create, reopen, and persist a workspace while offline.
- Watchlists, chart layouts, preferences, and other user-owned settings survive restart.
- Public market data can be fetched without application credentials.
- Provider failures do not prevent opening the local workspace.
- No browser runtime, WebView, or JavaScript application layer is required for core UI or chart rendering.
- The same core workspace and domain behavior is testable on all three desktop operating systems.
