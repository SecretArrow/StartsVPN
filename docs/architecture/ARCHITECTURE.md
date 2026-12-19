# StarsVPN (STV) — System Architecture

> Status: Milestone 1 — Research & Architecture. This document describes the
> target architecture, the interfaces between subsystems, and the honest
> current build state. All subsystems are **planned/documented**: architecture,
> specifications, and feasibility analyses exist; code is scaffolded
> research-phase. Nothing described here is running software, and no mainnet
> deployment is authorized.

## 1. Overview and Architectural Goals

StarsVPN is a decentralized, post-quantum (PQ) VPN network and bandwidth
marketplace. Providers stake collateral, sell egress bandwidth, and are paid
through a settlement plane backed by a blockchain whose final algorithm choice
is still pending evaluation. Clients purchase bandwidth with PQ-safe
end-to-end encryption, and routing can be multi-hop so that no single provider
observes both the client's network identity and the destination. The system is
governed by token holders, observable through a public explorer, and extended
by third-party developers through SDKs.

Five goals drive every decision below. First, **plane separation**: encrypted
user traffic (data plane), authenticated coordination (control plane), and
money movement (settlement plane) are distinct trust domains with narrow,
versioned, authenticated interfaces. Second, **no single company-operated
dependency**: every critical control-plane service has independent fallbacks,
and no centralized service ever has unrestricted access to user traffic.
Third, **post-quantum safety by construction**: PQ key encapsulation and
signatures are the default design assumption, and EVM-style signatures are
explicitly not assumed quantum-resistant. Fourth, **honest gatekeeping**: the
Rattle verified-programming language is used for research proofs of concept
only — never in production — while all production node and desktop code is
stable Rust, Android is pure Kotlin, iOS is Swift, and web surfaces are
TypeScript. Fifth, **versioned interfaces and designed-in failure/recovery**:
subsystems communicate only through named, versioned contracts from day one.

## 2. The Three Planes and Their Trust Boundaries

### 2.1 Data plane

The data plane carries encrypted user traffic between clients, relay nodes, and
egress providers. Its payloads are opaque ciphertext to everything else in the
system: the control plane sees only that a session exists (session id, node
pair, quota envelope), never its contents; the settlement plane sees only
byte-count and duration accounting commitments, never traffic itself. Data
plane participants authenticate each other with PQ KEM-derived session keys;
packet parsing, bounds checking, and state transitions are the security-critical
inner loops and are exactly where Rattle research PoCs are aimed, with the
production implementation always in Rust on an identical wire contract.

### 2.2 Control plane

The control plane performs authenticated discovery, configuration
distribution, coordination, and health monitoring: node discovery, geographic
location verification, reputation feed aggregation, governance signaling, and
security monitoring coordination. It may never see user traffic contents, DNS
queries, browsing destinations, or any plaintext derived from a user session.
No control-plane service holds a master key, session-unwrapping capability, or
override authority over an established data-plane session. Every critical
control-plane service has an independent fallback: discovery falls back from
the DHT/directory service to signed snapshots and a hardcoded bootstrap peer
list; location verification falls back from attestations to self-declared
geolocation flagged as unverified in the marketplace listing.

### 2.3 Settlement plane

The settlement plane carries payments, escrow, collateral, staking, and
financial accounting. It may never carry browsing history, DNS, or
destinations; its only data-plane-derived inputs are usage accounting
commitments (bytes, duration, multiset of session ids) signed by the parties.
The settlement plane anchors to a blockchain through a chain abstraction layer
so that the algorithm choice (including a future PQ-safe chain) remains a
deployment decision rather than a design constraint. No mainnet deployment
occurs without explicit authorization.

### 2.4 What each plane may never see

| Plane | May see | Must never see |
| --- | --- | --- |
| Data | session ciphertext, per-session keys, next-hop addresses within an established tunnel | accounting state of unrelated sessions, anything not addressed to it |
| Control | node liveness, capacity, geolocation, reputation aggregates, session *existence* | packet contents, plaintext, DNS, browsing destinations, history of user activity |
| Settlement | byte/duration commitments, stakes, escrow balances, slashing events | packet contents, DNS, browsing history, traffic destinations |

On-chain data is therefore limited to financial state and public machine
attestations; a review checklist in CI rejects any serialization that carries
user-activity fields into settlement or control traffic.

## 3. Component Architecture — 20 Subsystems

Each subsystem entry gives responsibility, interfaces exposed/consumed
(versioned names), plane, failure modes and fallback, and current build status
(planned/documented).

| # | Subsystem | Plane | Language |
| --- | --- | --- | --- |
| 1 | VPN transport protocol | Data | Rattle PoC → Rust (wire) |
| 2 | Node runtime | Data + Control | Rust (Rattle PoCs) |
| 3 | Provider management | Control + Settlement | Rust node + TS web |
| 4 | Client applications | Data + Control | Kotlin / Swift / Rust |
| 5 | Node discovery | Control | Rust (DHT core) |
| 6 | Geographic location verification | Control | Rust node + TS verifier |
| 7 | Marketplace | Control (UI over Settlement) | TypeScript |
| 8 | Pricing engine | Settlement | Rust core |
| 9 | Staking | Settlement | Rust |
| 10 | Token system | Settlement | Rust |
| 11 | Payment escrow | Settlement | Rust |
| 12 | Usage accounting | Data→Settlement bridge | Rust |
| 13 | Settlement | Settlement | Rust + chain abstraction |
| 14 | Reputation | Control | Rust core + TS feed |
| 15 | Multi-hop routing | Data | Rust (Rattle PoCs) |
| 16 | Blockchain integration | Settlement | Rust |
| 17 | Governance | Control + Settlement | TypeScript + Rust |
| 18 | Security monitoring | Control | Rust + TS |
| 19 | Public explorer | Control (read-only) | TypeScript |
| 20 | Developer infrastructure | Control (external) | TypeScript + Rust |

### 3.1 VPN transport protocol (STVP)

Protocol name: "STVP" (StarsVPN Transport Protocol); earlier drafts used
"STV-Wire" — treat STVP as canonical.

**Responsibility.** Define the packet format, PQ handshake (KEM-based key
establishment), per-session stream AEAD framing, replay protection, and
keepalive/teardown semantics for the encrypted tunnel. Every byte crossing the
data plane is STVP ciphertext.

**Interfaces.** Exposes `protocol/wire/v1` (framing spec + test vectors).
Consumes `protocol/kex/v1` (PQ KEM algorithm negotiation) and
`protocol/addr/v1`. Rust reference implementation is the crate
`starsvpn-protocol-rs`; a Rattle research PoC proves memory safety and contract
conformance of the packet parser and state machine on the same test vectors.

**Plane.** Data plane.

**Failure & fallback.** Corrupt or out-of-bounds packets must fail closed
(drop, increment a counter, never panic the runtime); a dead session is torn
down and rekeyed without user-visible state loss where possible. Version
mismatch falls back by negotiating the highest common wire version (the
node-client version matrix is a hard compatibility contract).

**Status.** Planned/documented. Wire format specification, handshake state
machine design, and test-vector methodology exist; implementations are
research scaffolds.

### 3.2 Node runtime

**Responsibility.** The long-running process on a provider machine: tunnel
endpoint, packet scheduler, quota enforcement, session lifecycle, resource
limits, self-updates, and the composition point for all node-side subsystems
(discovery client, accounting meter, attestation agent, reputation beacon).

**Interfaces.** Exposes `node/api/v1` (local RPC for CLI and dashboard),
`node/session/v1` to the transport protocol, and `node/admin/v1` (attested
admin). Consumes `protocol/wire/v1`, `discovery/api/v1`, `geo/attest/v1`,
`accounting/meter/v1`.

**Plane.** Data plane primarily; it hosts control-plane client functions.

**Failure & fallback.** Crash-only design: all session state is rebuildable
from a journal; on restart, in-flight sessions either resume from journal
commitments or are cleanly closed with refundable accounting. Resource
exhaustion triggers admission control before it triggers packet loss. If any
hosted control client (e.g., discovery) fails, the runtime isolates it and
serves established tunnels from a minimal mode.

**Status.** Planned/documented; repo scaffolding and interface drafts exist.

### 3.3 Provider management

**Responsibility.** Provider onboarding, identity keys (PQ), machine
attestation where available, capacity declaration, pricing preferences,
listing management, and operator tooling.

**Interfaces.** Exposes `provider/api/v1` to the marketplace and dashboard;
consumes `staking/api/v1` (bond check), `geo/attest/v1`, `reputation/feed/v1`.

**Plane.** Control plane; touches settlement only to read bond state.

**Failure & fallback.** A provider whose attestation cannot be renewed is
delisted automatically, not fatally; listing metadata survives via signed
snapshots. Operator misconfiguration degrades to safe defaults (no listing)
rather than serving traffic with wrong metadata.

**Status.** Planned/documented (onboarding spec, attestation options analysis).

### 3.4 Client applications

**Responsibility.** Android (pure Kotlin, VpnService + Jetpack + Coroutines/Flow,
JVM crypto libraries — no Flutter/RN/WebView and no Rust-JNI hidden engine),
iOS (Swift, Network Extension), desktop (Rust core with platform shells), plus
account/identity management, node selection UI, and payment UX on top of the
SDK.

**Interfaces.** Consume `sdk/client/v1` (session setup, quota display),
`discovery/api/v1` (read-only listing view), `marketplace/api/v1` (purchase),
`protocol/wire/v1` via the shared Rust core (desktop) or JVM-native
implementation (Android).

**Plane.** Data plane client endpoints; control plane for discovery and
purchases.

**Failure & fallback.** If discovery is unreachable, clients fall back to
signed snapshots / hardcoded bootstrap nodes; if the marketplace is
unreachable, prepaid balance and established sessions continue to work. Kill
switch on tunnel failure is mandatory on every platform.

**Status.** Planned/documented; platform requirement specs and SDK surface
drafts exist.

### 3.5 Node discovery

**Responsibility.** Let clients and nodes find each other: a DHT plus signed
directory snapshots, gossip of node liveness, and rotation of bootstrap lists.

**Interfaces.** Exposes `discovery/api/v1` (query, announce, signed snapshot
fetch). Consumes `provider/api/v1` (listings), `reputation/feed/v1`.

**Plane.** Control plane.

**Failure & fallback.** Three independent sources by design: the live DHT, a
signed snapshot service, and hardcoded bootstrap peers embedded in releases.
Any one of the three suffices to bootstrap; snapshots are signed with PQ keys
so a compromised directory cannot forge node lists. No company-operated
discovery endpoint is a single point of failure.

**Status.** Planned/documented (DHT design, snapshot signing scheme).

### 3.6 Geographic location verification

**Responsibility.** Give buyers honest geolocation signals for egress nodes:
network attestations (RIR/route data, latency triangulation corroboration),
signed self-declarations, and a per-node verification status level.

**Interfaces.** Exposes `geo/attest/v1` (attestation records, verification
level). Consumes `discovery/api/v1` (node identity), external route/latency
data sources through pluggable verifiers.

**Plane.** Control plane.

**Failure & fallback.** Verifier outage degrades the node's listing status to
"unverified" (still usable, displayed honestly) rather than ejecting it.
Attestations expire; stale ones are visually distinct in every client.

**Status.** Planned/documented (verification levels and data-source survey).

### 3.7 Marketplace

**Responsibility.** The buyer-facing surface where providers, locations,
prices, and reputation are browsed, and where sessions are purchased. Includes
listing search, comparison, order creation, and dispute entry points.

**Interfaces.** Exposes `marketplace/api/v1` and the web app. Consumes
`discovery/api/v1`, `pricing/engine/v1`, `escrow/api/v1`, `reputation/feed/v1`,
`geo/attest/v1`.

**Plane.** Control plane front end orchestrating settlement actions.

**Failure & fallback.** The marketplace being down never kills active
sessions; purchases require settlement-plane availability but browsing works
from cached signed listings. Dispute flows are asynchronous by design.

**Status.** Planned/documented (information architecture, order state
machine).

### 3.8 Pricing engine

**Responsibility.** Compute dynamic prices: base rates, regional multipliers,
demand signals, reputation-tier discounts, and anti-abuse bounds. Outputs a
deterministic price function verifiable by both counterparties.

**Interfaces.** Exposes `pricing/engine/v1` (quote, explain). Consumes
`reputation/feed/v1`, `discovery/api/v1` (capacity signals), `staking/api/v1`
(tier data).

**Plane.** Settlement plane (pricing is a financial computation); read-only
control inputs.

**Failure & fallback.** If live signals are stale, pricing falls back to
bounded last-known values; every quote carries an expiry and the inputs hash,
so a dispute can replay the calculation exactly.

**Status.** Planned/documented (formula design, bounds, replayability rules).

### 3.9 Staking

**Responsibility.** Provider bond/collateral lifecycle: stake to list, stake
tiers, slashing conditions (provably bad behavior), and unstake cooldowns that
protect buyers in flight.

**Interfaces.** Exposes `staking/api/v1` (bond, unbond, tier query, slashing
event feed). Consumes `token/system/v1`, `reputation/feed/v1` (slashing
triggers), `settlement/ledger/v1`.

**Plane.** Settlement plane.

**Failure & fallback.** Slashing is a slow, evidence-gated process (challenge
period), never an instant automatic penalty; disputes during infra outage
pause rather than expire. Unbonding during a pending dispute is blocked by
design.

**Status.** Planned/documented (slashing condition catalogue, tier table).

### 3.10 Token system

**Responsibility.** The STV token definition on the settlement layer: supply
policy, transfer rules compatible with the chosen chain abstraction, burning
and minting policy for fees, and PQ signature support so token control is not
trapped under classical signatures.

**Interfaces.** Exposes `token/system/v1` (balance, transfer, allowances,
fee burn). Consumes `blockchain/adapter/v1` for all chain interaction.

**Plane.** Settlement plane.

**Failure & fallback.** The token system never assumes one specific chain: all
semantics go through the chain abstraction layer. PQ migration is a design
requirement (signature-scheme swappability), and the algorithm-choice criteria
include PQ roadmap of the candidate chains.

**Status.** Planned/documented (token policy paper, PQ migration notes).

### 3.11 Payment escrow

**Responsibility.** Hold prepaid session funds, release them against signed
usage commitments, refund unused balances, and feed dispute resolution.

**Interfaces.** Exposes `escrow/api/v1` (open, settle, refund, dispute).
Consumes `accounting/commit/v1`, `pricing/engine/v1`, `settlement/ledger/v1`.

**Plane.** Settlement plane.

**Failure & fallback.** Escrow is conservative: if a usage commitment is
missing or ambiguous, the buyer-friendly default applies (refund unproven
consumption). Timelocks return funds if settlement infrastructure is
unavailable for a bounded period.

**Status.** Planned/documented (escrow state machine, timelock parameters).

### 3.12 Usage accounting

**Responsibility.** Meter bytes and session-seconds at both endpoints, produce
signed usage commitments, and reconcile them into the settlement plane. This
is the *only* sanctioned data→settlement bridge.

**Interfaces.** Exposes `accounting/commit/v1` (signed counters) and
`accounting/meter/v1` (runtime metering hooks). Consumes `protocol/wire/v1`
(packet counts), `node/session/v1`.

**Plane.** Data plane collection, settlement-plane consumption — explicitly a
bridge with a narrow contract.

**Failure & fallback.** Double-entry counters at both ends; divergence beyond
tolerance triggers dispute rather than silent settlement. Crash recovery uses
the journal's last mutually acknowledged counter. No content-derived data
exists in commitments — only counters and ids.

**Status.** Planned/documented (commitment format, tolerance policy).

### 3.13 Settlement

**Responsibility.** The financial ledger: netting of session outcomes against
escrow, fee accounting, provider payout batches, and buyer refunds — the
authoritative post-session financial state.

**Interfaces.** Exposes `settlement/ledger/v1` (batch states, payout
schedules). Consumes `escrow/api/v1`, `accounting/commit/v1`,
`staking/api/v1`, `token/system/v1`, `pricing/engine/v1`.

**Plane.** Settlement plane.

**Failure & fallback.** Settlement is batched and replayable: any batch can be
recomputed from commitments (idempotent). If the chain is unavailable, batches
queue with bounded staleness windows and deterministic ordering, and later
replay converges to the same final state.

**Status.** Planned/documented (batching design, idempotency rules).

### 3.14 Reputation

**Responsibility.** Compute and publish per-provider reputation: fulfilled
session history (counters only, no traffic data), dispute outcomes, slashing
events, uptime attestations — aggregated into signed reputation records.

**Interfaces.** Exposes `reputation/feed/v1`. Consumes
`settlement/ledger/v1` (outcomes), `staking/api/v1` (slashing),
`discovery/api/v1` (liveness).

**Plane.** Control plane (publication) over settlement facts.

**Failure & fallback.** Reputation records are signed and versioned; a feed
outage degrades clients to last-known cached records with explicit staleness
display. Reputation algorithms are versioned and replayable over the same
underlying facts so a bad algorithm iteration can be audited and superseded.

**Status.** Planned/documented (signal taxonomy, algorithm versioning scheme).

### 3.15 Multi-hop routing

**Responsibility.** Compose multi-hop circuits (client → relay(s) → egress) so
no single provider sees both source identity and destination; per-hop key
wrapping, relay selection constraints, and latency budget enforcement.

**Interfaces.** Exposes `routing/multihop/v1` (circuit build, per-hop
envelopes). Consumes `protocol/wire/v1`, `discovery/api/v1`,
`geo/attest/v1`, `reputation/feed/v1`.

**Plane.** Data plane.

**Failure & fallback.** A failing mid-circuit hop triggers a circuit rebuild
around the surviving prefix (prefix-rebuild, not full teardown) where the
protocol allows; otherwise the session degrades to single-hop only if the user
consented to that fallback. Relay state machines are among the Rattle PoC
targets (state transitions under adversarial input).

**Status.** Planned/documented (circuit construction and failure analysis).

### 3.16 Blockchain integration

**Responsibility.** The chain abstraction layer: adapters for candidate chains,
transaction submission, event indexing, and the PQ migration path (signature
scheme negotiation) — while the algorithm choice remains open.

**Interfaces.** Exposes `blockchain/adapter/v1` (submit, read events, confirm
depths). Consumed by `token/system/v1`, `staking/api/v1`, `escrow/api/v1`,
`settlement/ledger/v1`.

**Plane.** Settlement plane.

**Failure & fallback.** Adapter isolation means a chain failure is contained
to settlement; data-plane sessions continue on their existing accounting
commitments. The evaluation criteria for the final chain choice are:
PQ migration roadmap, decentralization of validation, fee predictability,
contract capability adequate for escrow/staking, ecosystem maturity, and
credible multi-client support. No mainnet deployment without authorization.

**Status.** Planned/documented (criteria matrix, adapter interface draft).

### 3.17 Governance

**Responsibility.** Token-holder governance over protocol parameters: fee
parameters, slashing conditions, reputation algorithm versions, treasury
spending, and PQ migration decisions. Proposal → discussion → vote →
timelocked execution.

**Interfaces.** Exposes `governance/api/v1` (proposals, votes, execution
state). Consumes `token/system/v1` (voting power), `settlement/ledger/v1`
(execution anchoring).

**Plane.** Control plane for the process; settlement plane for execution.

**Failure & fallback.** Governance cannot touch user traffic under any vote
outcome — its authority is over parameters and code versions only. Execution
is timelocked and cancellable; a governance-frontend outage never invalidates
on-chain voting (direct chain interaction remains possible).

**Status.** Planned/documented (parameter scope catalogue, process flow).

### 3.18 Security monitoring

**Responsibility.** Detect network-level abuse and node compromise without
user-activity telemetry: aggregate anomaly signals (traffic volume envelopes,
error rates, attestation failures), coordinated-disclosure handling, and
security advisory publication.

**Interfaces.** Exposes `security/alert/v1` (signed advisories) and
`security/attest/v1` (node health checks). Consumes `node/api/v1`,
`reputation/feed/v1`.

**Plane.** Control plane.

**Failure & fallback.** Monitoring is passive and aggregate by design: it may
trigger delisting or staged investigation, never packet inspection. Advisory
distribution is signed and mirrored so no single bulletin board is a
dependency. Node-side checks run locally and report only pass/fail attestations.

**Status.** Planned/documented (signal taxonomy, disclosure process draft).

### 3.19 Public explorer

**Responsibility.** Read-only public transparency: provider listings,
reputation records, settlement batches (aggregate numbers), slashing history,
governance state — verifiable against chain data.

**Interfaces.** Exposes `explorer/api/v1` (read-only). Consumes
`settlement/ledger/v1`, `reputation/feed/v1`, `staking/api/v1`,
`governance/api/v1`, `blockchain/adapter/v1` (indexer).

**Plane.** Control plane, read-only.

**Failure & fallback.** Explorer is a pure derived view; its outage removes
transparency browsing, not the network. All rendered data is independently
recomputable from chain state by third parties.

**Status.** Planned/documented (data model, verifiability statement).

### 3.20 Developer infrastructure

**Responsibility.** SDKs (Rust core, TypeScript web SDK), docs portal,
protocol specifications and test-vector distribution, a testnet faucet, and
CI for compatibility matrices.

**Interfaces.** Exposes `sdk/client/v1`, `sdk/provider/v1`, and publishes
`protocol/*` specifications. Consumes the versioned interfaces of most other
subsystems.

**Plane.** Control plane (external-facing surfaces).

**Failure & fallback.** SDKs pin interface versions and refuse to run against
incompatible nodes (fail fast with actionable errors). Spec distribution is
mirrored; test vectors are content-addressed so tooling cannot silently drift.

**Status.** Planned/documented (SDK surface inventory, versioning rules).

## 4. Technology Decisions

### 4.1 The Rattle-vs-Rust gate rule

Rattle (the x86-64 Linux research-preview verified language offering memory
safety down to the executable with `requires`/`ensures` contracts via AnTT) is
used **only** where those verified capabilities genuinely fit, and only as
research proofs of concept: packet parsing, protocol state transitions,
bounds checking, and config validation. Every production path is stable Rust.
The gate has four hard clauses. (1) A Rattle PoC exists only to prove a
property (no out-of-bounds parse, no invalid state transition) that a Rust
implementation then must match behaviorally. (2) The Rattle PoC and the Rust
implementation share the same wire contract and the same test vectors
(`protocol/test-vectors`), so conformance is measured, not asserted. (3) No
Rattle code ships in any production binary; Rattle's single-process scope, lack
of security audit, and no-production-use status make it ineligible. (4) When a
PoC's verified property is superseded or the contract changes, the PoC is
regenerated in the same change; a stale PoC fails CI.

### 4.2 Per-subsystem technology table

| Subsystem | Implementation | Storage | Rationale |
| --- | --- | --- | --- |
| VPN transport protocol | Rust (`starsvpn-protocol-rs`) + Rattle PoC | none (library) | Parser/state-machine safety is the highest-leverage Rattle PoC target; Rust for production performance and auditability |
| Node runtime | Rust (`starsvpn-node`) + Rattle PoCs (config validation, state transitions) | journal + SQLite (local state) | Crash-only recovery needs a replayable journal; Rust owns the long-lived process |
| Provider management | Rust (`starsvpn-provider`) + TypeScript dashboard | SQLite + chain state | Node-side onboarding is local Rust; operator UI is web TS |
| Client — Android | Pure Kotlin (Jetpack, Coroutines/Flow, VpnService, JVM crypto) | Encrypted local prefs | Directive-mandated: no cross-platform engine, no Rust-JNI hidden core |
| Client — iOS | Swift, Network Extension | Keychain/UserDefaults | Platform-native requirement |
| Client — desktop | Rust core + platform shells | OS keychain + local store | Rust core shared with node-side wire code; shells stay thin |
| Node discovery | Rust (`starsvpn-discovery`) | DHT state + signed snapshots | Signing and gossip logic benefits from Rust memory safety |
| Geographic location verification | Rust node agent + TypeScript verifier services | attestation records (DB) | Verifiers are data plumbing (TS); attestations are signed Rust artifacts |
| Marketplace | TypeScript (web) | application DB (postgres) | Directive-mandated web surface; complexity is UX, not crypto |
| Pricing engine | Rust (`starsvpn-pricing`) core, TS adapter | rules + last-known values | Deterministic replayable math belongs in Rust; TS calls it |
| Staking | Rust (`starsvpn-staking`) | chain state | Financial logic; shares chain abstraction |
| Token system | Rust (`starsvpn-token`) | chain state | PQ signature swappability demands a single audited core |
| Payment escrow | Rust (`starsvpn-escrow`) | chain state + timelock queue | Financial correctness; Rust for shared settlement core |
| Usage accounting | Rust (`starsvpn-accounting`) | signed counter journals | Bridge must be small, audited, and content-blind |
| Settlement | Rust (`starsvpn-settlement`) | chain + batch store | Idempotent replayable batches; one audited core |
| Reputation | Rust (`starsvpn-reputation`) core + TS feed services | signed record store | Aggregation is offline batch (Rust); publication is web |
| Multi-hop routing | Rust (`starsvpn-routing`) + Rattle PoC (relay state machine) | none (library) | Adversarial-input state machine is a prime PoC target |
| Blockchain integration | Rust (`starsvpn-chain-adapter`) | indexer DB | Adapters must be airtight against chain quirks |
| Governance | TypeScript frontend + Rust execution contracts | chain state | Voting UX is web; execution logic is settlement-grade Rust |
| Security monitoring | Rust node attest agents + TS dashboard | time-series (aggregate only) | Agents are Rust; dashboards are web |
| Public explorer | TypeScript (`explorer` web) | read-optimized indexer DB | Pure derived view; TS web mandate |
| Developer infrastructure | TypeScript SDK + Rust SDK + docs (TS tooling) | content-addressed vectors | Web SDK in TS; native SDK shares Rust crates |

## 5. Deployment Topology — Minimal Independent Testnet (design only, NOT YET DEPLOYED)

> Nothing in this section is deployed. This is the Milestone-1 design for the
> smallest network that exercises all three planes and every fallback.

A minimal independent testnet needs **9 nodes across at least 3 regions**: 3
full providers (data plane egress + accounting), 2 relay-only nodes (multi-hop
exercises), 2 bootstrap/discovery seed nodes (one primary DHT seed, one
snapshot signer), 1 settlement chain node (running the pending-choice chain in
dev mode via `starsvpn-chain-adapter`), and 1 explorer/indexer host. The
discovery service runs with all three fallback sources live: the DHT, a signed
snapshot served from a second host, and bootstrap peers hardcoded into client
builds — and the test plan requires the network to keep bootstrapping with any
one of the three disabled. Geographic verification runs in self-declared mode
at first, with one verifier service, so listings honestly show "unverified"
status. The settlement chain choice is explicitly pending: the testnet runs on
a dev-mode chain selected only for tooling convenience, and swapping the
adapter must be a configuration change, not a redesign.

Client coverage for the testnet: one desktop client (Rust core) and one
Android client (pure Kotlin) as first-class test drivers, since they exercise
the two extremes of the language policy. The explorer runs read-only against
the indexer with no privileged access, proving that transparency needs no
backdoor into control or data planes. Success criteria are defined in advance:
sessions survive a discovery outage, a settlement outage pauses payouts but not
traffic, and a corrupted packet stream never crashes a node. Authorization
gates: no mainnet deployment, and even this testnet deployment waits for an
explicit go decision after the Milestone-1 review.

## 6. Cross-Cutting Concerns

### 6.1 Versioning & compatibility policy

Every interface is named and versioned (`<domain>/api|protocol|feed/v<N>`, e.g.
`discovery/api/v1`, `protocol/wire/v1`). The node-client version matrix is a
hard contract: every node release declares the exact set of interface versions
it speaks, every client release likewise, and CI maintains (and fails on
regression of) the published compatibility matrix. Wire protocol changes are
additive within a major version; a major bump requires dual-version support in
nodes for at least one release cycle so clients never see a hard cliff.
Test vectors are versioned with the interfaces and content-addressed, so a
compatibility claim is always checkable: `node X speaks wire/v1` means
"passes the v1 vector set", nothing less.

### 6.2 Upgrade and rollback philosophy

Crash-only components with replayable state make upgrade a non-event: a node
upgrade restarts against its journal, a settlement batch replays idempotently,
a client resyncs from signed snapshots. Rollback is the same mechanism in
reverse — because state is derived from journals and commitments, reverting a
binary never orphans state. Protocol upgrades ship behind version flags with
dual running where needed (two wire versions served concurrently for one
cycle). The settlement chain carries the strictest policy: on-chain parameter
changes go through governance timelocks, never emergency unilateral pushes;
there is deliberately no emergency admin key over user funds.

### 6.3 Observability without user-activity telemetry

Observability is aggregate and content-blind by construction. Nodes export
counters (bytes, sessions, errors, memory) and pass/fail attestations; nothing
exports destinations, DNS, or per-user timelines. Dashboards may show "node X
relayed N GB with 99.9% success", never "user U visited D". The accounting
bridge is the template for all cross-plane observability: signed counters with
no content-derived fields, and a CI serialization checklist that rejects any
field named or shaped like user activity in control/settlement traffic.

### 6.4 Preserving "no single company-operated dependency"

Four mechanisms, one per risk. (1) Discovery: three independent bootstrap
sources (DHT, signed snapshots, hardcoded peers), any one sufficient.
(2) Software distribution: signed releases, reproducible builds where the
platform allows, and mirrors; an official operator is a convenience, not a
choke point. (3) Chain choice: validation is delegated to an existing
decentralized chain rather than an operated ledger, and the adapter model
means StarsVPN cannot become the sole validator of its own settlement.
(4) Escape hatches: clients keep working through cache and snapshot fallbacks,
and every fallback path is exercised by the testnet's kill-one-source drills.

## 7. Milestone-1 Status and Risks

Everything above is architecture, specification, and feasibility work; the
code artifacts today are scaffolds and research PoC skeletons. The top
architectural risks are recorded for the program-level risk register. First,
**post-quantum assumptions vs. real chains**: the PQ migration path exists on
paper, but every candidate settlement chain's actual PQ roadmap may lag the
token system's signature-swappability requirement — mitigated by keeping the
algorithm choice open and mandating PQ-roadmap criteria in the evaluation.
Second, **multi-hop + accounting complexity**: circuits compound failure modes
(double-entry metering across hops, prefix-rebuild state machines) — mitigated
by Rattle PoCs on the state machines and by test-vector-driven conformance
before any production claim. Third, **three-fallback discipline decay**: the
no-single-dependency property erodes if fallback paths are designed but never
drilled — mitigated by making kill-one-source drills a testnet acceptance
criterion rather than a best-effort test.
