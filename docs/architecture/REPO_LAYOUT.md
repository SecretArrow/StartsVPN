# StarsVPN (STV) — Repository Layout Plan (Monorepo)

> Status: Milestone 1 — Research & Architecture. The layout below is the
> committed target structure for the monorepo. Directories marked **[E]** exist
> today (as documentation and/or research scaffolds); directories marked
> **[P]** are planned and will be created by the Milestone-2 scaffolding work.
> No directory contains production-deployed software today.

## 1. Rationale for a Monorepo

StarsVPN's central discipline is versioned interfaces between twenty
subsystems on three planes. A monorepo keeps interface definitions, test
vectors, and the compatibility matrix in one place, so a change to
`protocol/wire/v1` necessarily lands in the same commit as the node, client,
and SDK changes that consume it — the review unit is the cross-subsystem
change, not a repo. It also lets one CI job own the node-client version matrix
and fail on any interface regression, and it keeps the Rattle research PoCs
and their Rust production counterparts side by side so the gate rule (same
wire contract, shared test vectors) is enforced by directory structure, not
convention. The cost — repo size and tooling complexity — is managed with
sparse checkout guidance and per-directory CI scoping (a PR touching only
`marketplace/` does not rebuild `node/`).

## 2. Top-Level Tree

```text
startsvpn/
├── docs/                     [E]  program-level documentation (this tree)
├── node/                     [E]  node-side runtime and research code
├── protocol/                [E]  specifications, test vectors, compatibility
├── clients/                  [P]  end-user applications per platform
├── blockchain/               [P]  chain abstraction adapters and evaluations
├── marketplace/               [P]  marketplace web app and services
├── discovery/                 [P]  discovery services, snapshots, bootstrap
├── settlement/                [P]  escrow, ledger, staking, token, pricing
├── reputation/                [P]  reputation computation and record store
├── explorer/                  [P]  public explorer web app and indexer
├── dashboard/                 [P]  operator/admin web dashboard
├── sdk/                       [P]  public SDKs (Rust, TypeScript) and bindings
├── infrastructure/            [P]  deployment manifests and environments
├── ci/                        [P]  CI pipelines, compatibility matrix jobs
├── security/                  [P]  advisories, disclosure process, threat models
├── scripts/                   [P]  developer utility scripts
```

## 3. Directory-by-Directory Plan

### docs/ — [E]

Program documentation hub. `docs/architecture/` holds this layout document,
`ARCHITECTURE.md`, and `diagram.txt` and exists today; planned children are
`docs/specs/` (one numbered specification per versioned interface, e.g.
`discovery-api-v1.md`), `docs/decisions/` (architecture decision records,
starting with the Rattle-vs-Rust gate and the chain-choice criteria), and
`docs/runbooks/` (operational procedures for the future testnet).

### node/ — [E]

Node-side code, the home of the Rust production stack and the Rattle research
PoCs. Children: `node/rust-production/` — the production Rust workspace
containing all node-side crates (`starsvpn-node`, `starsvpn-protocol-rs`,
`starsvpn-accounting`, `starsvpn-discovery`, etc.); `node/rattle-research/` —
Rattle PoC sources, each PoC in its own subdirectory named for the property it
proves (e.g. `packet-parser-bounds/`, `session-fsm/`, `config-validation/`),
never exported to any production build; `node/cli/` — the operator CLI
(`starsvpn-cli`, Rust) driving `node/api/v1`; `node/installer/` — platform
install scripts and packaging; `node/tests/` — integration and
kill-one-source drills that CI executes. Today this tree holds scaffolds and
research skeletons only.

### protocol/ — [E]

The contract center of the monorepo, deliberately language-neutral.
`protocol/specifications/` — human-readable normative specs for every
versioned interface (`wire-v1.md`, `kex-v1.md`, `multihop-v1.md`,
`accounting-commit-v1.md`, ...); `protocol/test-vectors/` — content-addressed
vector sets shared between Rattle PoCs, Rust implementations, and SDKs, the
single conformance oracle for the gate rule; `protocol/compatibility/` — the
generated node-client version matrix and the tooling that fails CI when it
regresses. This tree exists today with initial specification drafts.

### clients/ — [P]

End-user applications, strictly separated by platform so the language policy
cannot leak. `clients/android-kotlin/` — pure Kotlin app (VpnService,
Jetpack, Coroutines/Flow, JVM crypto; no Flutter, no React Native, no WebView
engine, no Rust-JNI hidden core); `clients/desktop/` — Rust core with thin
platform shells; `clients/ios-swift/` — Swift app with Network Extension
extension target. Each client consumes only `sdk/` and published
`protocol/` artifacts; none references `node/` internals.

### blockchain/ — [P]

`blockchain/adapter/` — the `starsvpn-chain-adapter` crate implementing
`blockchain/adapter/v1`; `blockchain/evaluations/` — the pending
algorithm-choice work: criteria matrix (PQ migration roadmap, validation
decentralization, fee predictability, contract capability, multi-client
support, ecosystem maturity), candidate evaluations, and the decision record
once made. No mainnet configuration lives here; deployment requires explicit
authorization recorded in `docs/decisions/`.

### marketplace/ — [P]

TypeScript web application and services: listing browse/search, order creation
against `marketplace/api/v1`, dispute entry. Contains
`marketplace/web/` (frontend), `marketplace/services/` (BFF over discovery,
pricing, escrow), and `marketplace/config/` (environment definitions).
Browsing must function against cached signed listings when backends are
degraded; that requirement is tested here.

### discovery/ — [P]

`discovery/dht/` — the Rust DHT node implementation; `discovery/snapshots/` —
the signed snapshot generator and publication tooling; `discovery/bootstrap/` —
the maintained hardcoded bootstrap peer lists embedded into client and node
releases. The three-way fallback (DHT, snapshots, hardcoded peers) is a
structural requirement of this directory: removing any one source must be a
visible design change, not a silent default.

### settlement/ — [P]

The settlement-plane Rust workspace: `settlement/escrow/` (`starsvpn-escrow`),
`settlement/ledger/` (`starsvpn-settlement`), `settlement/staking/`
(`starsvpn-staking`), `settlement/token/` (`starsvpn-token`),
`settlement/pricing/` (`starsvpn-pricing`). All financial logic lives here
behind versioned interfaces and reaches chains only through
`blockchain/adapter/`. Serialization here is audited by the CI
privacy checklist: no field may carry user-activity data.

### reputation/ — [P]

`reputation/core/` — the `starsvpn-reputation` computation engine (signed,
versioned, replayable over settlement facts); `reputation/feed/` — the
publication service serving `reputation/feed/v1`; `reputation/records/` —
signed record storage. Consumption of raw facts is read-only from
`settlement/`; reputation never receives traffic data, only outcome counters
and slashing events.

### explorer/ — [P]

`explorer/web/` — the read-only TypeScript explorer application;
`explorer/indexer/` — the indexing service reading chain state through
`blockchain/adapter/`. The explorer has no privileged credentials by design;
everything it renders must be recomputable by a third party from public chain
data and signed records.

### dashboard/ — [P]

TypeScript operator/admin web surface for provider management and security
dashboards. It is authenticated against `node/admin/v1` and speaks
`provider/api/v1`; it holds no data-plane capability and no session-unwrapping
authority. Aggregate-only observability rules apply to every chart it renders.

### sdk/ — [P]

`sdk/rust/` — the native SDK (session setup, discovery queries, purchase
flows) built from node-side crates; `sdk/typescript/` — the web SDK for
marketplace/governance/explorer integrations; `sdk/examples/` — compiled
sample apps pinned to SDK versions; `sdk/faucet/` — the future testnet
faucet service (disabled until the testnet is authorized).

### infrastructure/ — [P]

Deployment manifests for the minimal independent testnet design: node
composition (providers, relays, discovery seeds, dev-mode chain, explorer),
environment definitions, and the kill-one-source drill harness. All
environments defined here are testnet-by-default; no mainnet environment
exists in this directory, and creating one requires a recorded authorization
decision.

### ci/ — [P]

Pipeline definitions: build matrix (Rust stable targets, Kotlin, Swift,
TypeScript), the compatibility-matrix job (node releases x client releases x
interface versions), the Rattle PoC conformance job (runs PoCs against
`protocol/test-vectors` and fails if a PoC is stale relative to its Rust
counterpart), and the privacy serialization checklist (rejects user-activity
fields in control/settlement traffic). CI scope rules limit each job to
affected directories.

### security/ — [P]

`security/advisories/` — signed advisory records; `security/disclosure/` —
the coordinated disclosure process document and contact points;
`security/threatmodels/` — per-plane threat models (data, control,
settlement), maintained alongside the architecture document. Monitoring
agents themselves live in `node/rust-production/`; this directory is their
governance and publication home.

### scripts/ — [P]

Developer utilities: workspace bootstrap, vector generation, matrix
regeneration, snapshot signing helpers. Everything here is developer
tooling; nothing in `scripts/` is a runtime dependency of any subsystem.

## 4. Module Naming Conventions

Crate and package names follow one rule: `starsvpn-` prefix, lowercase,
hyphenated, subsystem-identifying. Rust crates, npm scopes, and Android/iOS
bundle identifiers derive from the same table so a subsystem has exactly one
name everywhere.

| Module | Rust crate | TypeScript package | Notes |
| --- | --- | --- | --- |
| Node runtime | `starsvpn-node` | — | workspace root crate |
| Wire protocol | `starsvpn-protocol-rs` | — | `-rs` suffix disambiguates from spec |
| KEX/negotiation | `starsvpn-kex` | — | PQ algorithm negotiation |
| Multi-hop routing | `starsvpn-routing` | — | circuit construction |
| Discovery | `starsvpn-discovery` | `@starsvpn/discovery-ts` | DHT core in Rust |
| Provider mgmt | `starsvpn-provider` | `@starsvpn/provider-ts` | |
| Accounting | `starsvpn-accounting` | — | the D->S bridge |
| Escrow | `starsvpn-escrow` | — | settlement workspace |
| Settlement ledger | `starsvpn-settlement` | — | idempotent batches |
| Staking | `starsvpn-staking` | — | |
| Token system | `starsvpn-token` | — | PQ signature swappable |
| Pricing engine | `starsvpn-pricing` | `@starsvpn/pricing-ts` | replayable quotes |
| Reputation | `starsvpn-reputation` | `@starsvpn/reputation-ts` | |
| Chain adapter | `starsvpn-chain-adapter` | — | one adapter per candidate chain |
| Node CLI | `starsvpn-cli` | — | operator tooling |
| SDK (native) | `starsvpn-sdk` | — | client-facing |
| SDK (web) | — | `@starsvpn/sdk` | marketplace/governance integrations |
| Explorer | — | `@starsvpn/explorer` | read-only app |
| Dashboard | — | `@starsvpn/dashboard` | operator/admin |
| Marketplace | — | `@starsvpn/marketplace` | buyer-facing app |

Rattle research PoCs are not crates and never carry the production `starsvpn-`
prefix; they live only in `node/rattle-research/<property-name>/` and are named
for the property they prove (e.g. `packet-parser-bounds/`), which keeps the
production namespace clean of anything unaudited. Interface names are
unchanged by packaging: `discovery/api/v1` means the same thing whether it is
called from Rust, TypeScript, Kotlin, or Swift.

## 5. Status Summary

Existing today: `docs/architecture/` with the three Milestone-1 documents,
plus initial scaffold directories under `node/` and `protocol/` holding
specification drafts and research skeletons. Everything else in the tree is
planned and lands in Milestone 2, sequenced so that `protocol/` matures first
(specs and vectors), then `node/rust-production/` and its Rattle research
counterparts, then `clients/` and the settlement workspace, and only then the
web surfaces (`marketplace/`, `explorer/`, `dashboard/`). That ordering is
deliberate: every consumer is built against already-frozen versioned
interfaces, which is the only sequencing that makes the compatibility matrix
enforceable rather than aspirational.
