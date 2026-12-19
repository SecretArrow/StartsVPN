# StarsVPN (STV)

**A decentralized, post-quantum-ready VPN network and bandwidth marketplace, coordinated by the STV utility token (fixed 21,000,000 STV maximum supply).**

> **Status — read this first.** StarsVPN is in the **research & architecture phase
> (Milestone 1 complete, early Milestone 2 scaffolding in progress)**. What exists
> today is a set of engineering documents and early source scaffolds. **Nothing is
> deployed, no testnet exists, the STV token does not exist, and no VPN
> functionality is operational.** No claim in this repository should be read
> otherwise. See [Current status](#current-status) for exactly what exists.

| | |
|---|---|
| Program phase | Milestone 1 (research & architecture) complete; Milestone 2 (protocol & node core) in progress |
| Position on the roadmap | [ROADMAP.md](ROADMAP.md) — Milestone 2 |
| License | **TBD pending governance decision** (see [License](#license)) |

---

## What StarsVPN is

StarsVPN is a decentralized virtual private network in which **providers stake
collateral, sell egress bandwidth, and are paid for genuine, verified service**,
while **clients purchase bandwidth with post-quantum (PQ) end-to-end encryption**
and can route through multi-hop circuits so that no single provider observes both
the client's network identity and the destination. The network is coordinated by
three separated trust planes — a **data plane** (encrypted user traffic), a
**control plane** (authenticated discovery, reputation, governance signaling,
never traffic contents), and a **settlement plane** (escrow, staking, payments,
never browsing data) — and by **STV**, a utility token with a fixed maximum
supply of exactly 21,000,000 STV, used for staking and governance. Users pay for
connectivity in stablecoin or fiat-pegged terms and are **never required to hold
or speculate on STV**.

The design mandate is post-quantum safety by construction: PQ key encapsulation
(ML-KEM-768, FIPS 203) and PQ identity signatures (ML-DSA-65, FIPS 204; SLH-DSA,
FIPS 205 for long-lived signatures) are the default, with a hybrid transition
profile and a hard fail-closed policy against silent downgrades. The full
security posture — including what the design honestly **cannot** defend — is in
the [threat model](docs/security/THREAT_MODEL.md), which registers 32 threats
with explicit residual-risk dispositions.

## Current status

**What exists (as of 2026-12-19):**

- **Architecture baseline** — 20 subsystems across 3 trust planes, all
  *planned/documented*:
  [ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md),
  [REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md) (monorepo plan),
  [diagram.txt](docs/architecture/diagram.txt) (ASCII system diagram).
- **Wire protocol specification (draft)** — STVP v0.1-draft, the UDP-first
  PQ transport protocol, with a shared interop test-vector plan:
  [TRANSPORT_SPEC.md](docs/protocol/TRANSPORT_SPEC.md),
  [TEST_VECTORS_PLAN.md](docs/protocol/TEST_VECTORS_PLAN.md).
- **Control- and settlement-plane protocol specs (v0.1-drafts)** — design
  documentation only, nothing implemented:
  [DISCOVERY_SPEC.md](docs/protocol/DISCOVERY_SPEC.md) (signed node
  discovery, capability caps),
  [STAKING_SPEC.md](docs/protocol/STAKING_SPEC.md) (collateral tiers,
  slashing, no-APY rule),
  [SETTLEMENT_SPEC.md](docs/protocol/SETTLEMENT_SPEC.md) (escrow,
  streaming micropayments, the 85/7/3/3/2 batch split),
  [REPUTATION_SPEC.md](docs/protocol/REPUTATION_SPEC.md) (attestation-fed
  scoring, k-anonymity floors).
- **Security threat model (v1.0)** — 32-entry threat register, mandated
  algorithm baseline, crypto-agility migration plan, and verification-honesty
  rules: [THREAT_MODEL.md](docs/security/THREAT_MODEL.md).
- **Tokenomics and economics (initial proposal)** — fixed 21M supply,
  script-verified allocations, emission schedule, staking tiers, payment-flow
  architecture; **no APY is defined or implied anywhere**:
  [TOKENOMICS.md](docs/tokenomics/TOKENOMICS.md),
  [ECONOMICS.md](docs/tokenomics/ECONOMICS.md),
  machine-verified output in
  [simulation_output.txt](docs/tokenomics/simulation_output.txt)
  (model: [scripts/tokenomics_model.py](scripts/tokenomics_model.py)).
- **Rattle/AnTT feasibility assessment** — the evidence-based decision that
  Rattle is a research-vehicle-only language for this program and production
  stays in stable Rust:
  [RATTLE_FEASIBILITY.md](docs/feasibility/RATTLE_FEASIBILITY.md).
- **Web ecosystem specification (v0.1, planned software)** — the TypeScript
  explorer/marketplace/dashboard/governance surfaces, specified but **not
  implemented**: [EXPLORER_MARKETPLACE_SPEC.md](docs/web/EXPLORER_MARKETPLACE_SPEC.md).
- **Privacy-plane protocol specs (v0.1-drafts)** — multi-hop onion route
  construction with per-node visibility contracts and a 70 B/layer nesting
  budget ([ONION_SPEC.md](docs/protocol/ONION_SPEC.md)), the phased
  zero-knowledge architecture for ten use cases, most of them honestly
  deferred beyond phase A ([ZK_SPEC.md](docs/protocol/ZK_SPEC.md)),
  privacy-preserving identity & authentication with a 13-row linkage audit
  ([IDENTITY_AUTH_SPEC.md](docs/protocol/IDENTITY_AUTH_SPEC.md)), DNS &
  metadata leak prevention with three resolver modes
  ([DNS_PRIVACY_SPEC.md](docs/protocol/DNS_PRIVACY_SPEC.md)), and
  traffic-analysis defenses with four normative profiles and a
  billable-vs-wire accounting rule
  ([TRAFFIC_ANALYSIS_SPEC.md](docs/protocol/TRAFFIC_ANALYSIS_SPEC.md)).
- **Security & QA program documentation (v0.1-drafts)** — the cross-cutting
  "what each party can see" matrix, 17 rows × 11 observers
  ([NODE_VISIBILITY_MATRIX.md](docs/security/NODE_VISIBILITY_MATRIX.md)),
  [RETENTION_POLICY.md](docs/security/RETENTION_POLICY.md),
  [INCIDENT_RESPONSE.md](docs/security/INCIDENT_RESPONSE.md),
  [KNOWN_LIMITATIONS.md](docs/security/KNOWN_LIMITATIONS.md) (14 numbered
  honest limitations), and the anonymity & leak test program — 21 planned
  tests covering all 20 program verification questions, **zero executed so
  far** ([ANONYMITY_TEST_PROGRAM.md](docs/qa/ANONYMITY_TEST_PROGRAM.md)).
  Batch validation record:
  [VALIDATION_REPORT_M2.md](docs/qa/VALIDATION_REPORT_M2.md).
- **Early Milestone-2 scaffolds (in progress, concurrent workstreams)** — a
  Rust production workspace scaffold ([node/rust-production/](node/rust-production/)
  per the repo layout), Rattle PoC sources for the STVP packet parser and session
  state machine ([node/rattle-research/](node/rattle-research/), authored as
  `.rt` sources, **not compiled in this environment** — see the feasibility
  report's build analysis), a pure Kotlin Android scaffold
  ([clients/android-kotlin/](clients/android-kotlin/), status in
  [ANDROID_STATUS.md](docs/clients/ANDROID_STATUS.md)), and CI workflow
  definitions (`.github/workflows/`, documented in
  [PIPELINES.md](docs/ci/PIPELINES.md); supply-chain policy in
  [SUPPLY_CHAIN.md](docs/security/SUPPLY_CHAIN.md)). These are scaffolds:
  they do not run, and none of them constitutes working VPN software.

**What does *not* exist:** any deployed node, client, marketplace, explorer or
chain integration; any testnet or mainnet; the STV token or any contract; any
operational VPN tunnel. No mainnet deployment is authorized at any point in the
current milestones; deployment decisions are recorded governance decisions, not
defaults.

## Architecture at a glance

Three planes with hard trust boundaries — data (encrypted traffic; opaque to
everything else), control (discovery, reputation, governance; never sees packet
contents, DNS, or destinations), settlement (escrow, staking, ledger; sees only
signed byte/duration accounting commitments). Twenty subsystems:

| # | Subsystem | Plane | Language |
|---:|---|---|---|
| 1 | VPN transport protocol (STVP; "STV-Wire" in earlier drafts) | Data | Rattle PoC → Rust (wire) |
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

Full responsibilities, versioned interfaces (`<domain>/api/v1` style), failure
modes, and fallback designs for each subsystem:
[ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md).

## Language strategy

The program's language policy is a deliberate five-way split, and the "why" is
documented rather than assumed. **Rattle** — a dependently typed, verified
memory-safety research language (x86-64 Linux research preview) — is used
**only for research proofs of concept** aimed at the security-critical inner
loops (packet parsing, protocol state transitions, bounds checking,
configuration validation), because that is where its verified-capability
demonstrations (a verified zlib codec, a verified compiler to x86 bytes)
genuinely fit. The feasibility assessment
([RATTLE_FEASIBILITY.md](docs/feasibility/RATTLE_FEASIBILITY.md)) found that
the three capabilities a VPN node core most needs beyond parsing — **cryptographic
orchestration, identity validation, and distributed payment correctness — are
UNSUPPORTED** by Rattle today: its standard library has no cryptographic
primitives, its verification scope is a single userspace Linux process, and the
project itself is a research preview, not security-audited, and not accepting
contributions. Our own build attempt confirmed the toolchain does not fit this
environment (the documented bootstrap needs 4–6 hours on 12 cores / 32 GiB; our
2-core / 4 GiB sandbox failed at Stage 0 with an out-of-memory kill).
**Production node and settlement code is therefore stable Rust** — memory-safe,
auditable, with a mature PQ cryptography ecosystem — sharing the *same wire
contract and the same test vectors* as the Rattle PoCs so conformance is
measured, not asserted. **Android is pure Kotlin** (Jetpack, Coroutines/Flow,
VpnService, JVM crypto — no cross-platform engine, no WebView core, no hidden
Rust-JNI layer) and **iOS is Swift** (Network Extension), because the client
platforms demand platform-native kill-switch, keystore, and VPN-service
integration that cross-platform abstraction layers routinely degrade.
**Web surfaces are TypeScript**, because the marketplace, explorer, governance
portal, and dashboards are UX-and-data-plumbing problems, not crypto problems.
The gate rule is hard: no Rattle code ships in any production binary, and a
Rattle PoC that goes stale relative to its Rust counterpart fails CI.

## STVP — transport protocol teaser

STVP (STarsVPN Transport Protocol) is the UDP-first, datagram-oriented transport
carrying opaque inner IP packets between clients and nodes, composing into
multi-hop circuits (entry / middle / exit, up to 3 hops in v1), with a
TCP-encapsulated fallback that preserves the negotiated cryptographic profile.
It is currently a **v0.1-draft**: every constant below is a normative proposal
open to review before v1.0. Full specification:
[TRANSPORT_SPEC.md](docs/protocol/TRANSPORT_SPEC.md).

| Constant | Value | Meaning |
|---|---|---|
| `MAX_PACKET` | 1400 B | Whole-datagram ceiling; fits worst-case path MTUs with nesting headroom |
| `MIN_PACKET` | 48 B | Header (32) + AEAD tag (16), empty payload |
| Inner link MTU | 1280 B | IPv6 minimum MTU; inner fragmentation eliminated by construction |
| `REPLAY_WINDOW` | 1024 pkts | Per-direction sliding window (≈11 ms reorder tolerance at 1 Gbit/s) |
| `KEEPALIVE_INTERVAL` | 20 s | Encrypted random-payload keepalive; below common NAT timeouts |
| `IDLE_TIMEOUT` | 90 s | Silent state destruction for dead sessions |
| `HANDSHAKE_TIMEOUT` | 10 s / 5 attempts | Bounded handshake state exposure |
| `EPOCH_PACKET_LIMIT` | 2^32 pkts | Rekey trigger bound (nonce-safety headroom) |
| `EPOCH_TIME_LIMIT` | 24 h | Key-rotation hygiene even on idle circuits |
| `REKEY_DEADLINE` | 120 s | A stalled rekey degrades to close, never to zombie state |
| `MAX_HANDSHAKES_PER_IP_PER_SEC` | 8 | Hello-flood cap before cookie exchange |

Each connection negotiates exactly one security profile, surfaced in the UI and
never silently weakened:

| Profile | Key establishment | Identity signature | Meaning |
|---|---|---|---|
| `PQ-Secure` (default) | ML-KEM-768 (FIPS 203) | ML-DSA-65 (FIPS 204); SLH-DSA on the manifest | Pure post-quantum |
| `Hybrid-Secure` | ML-KEM-768 + X25519 | ML-DSA-65 + Ed25519ph | Secure if either lattice or classical assumption holds |
| `Classical-Compat` | X25519 | Ed25519ph | Legacy peers only; displayed as weaker; explicit configuration required |
| `Unverified` | any completed | identity check **failed** | Display state; proceeds only on explicit user override |

## Tokenomics summary

The maximum supply of STV is **exactly 21,000,000 STV**, with no inflation
mechanism and no discretionary minting path. The initial allocation is fixed and
**verified by code** — the model prints
`CHECK: allocation sum = 21,000,000 STV -> PASS`:

| Bucket | Share | STV |
|---|---:|---:|
| Provider Rewards (hard-capped emission pool) | 40.0% | 8,400,000 |
| Ecosystem & Community | 15.0% | 3,150,000 |
| Treasury | 15.0% | 3,150,000 |
| Team & Contributors | 12.0% | 2,520,000 |
| Early Community | 10.0% | 2,100,000 |
| Liquidity | 5.0% | 1,050,000 |
| Security & Research | 3.0% | 630,000 |
| **TOTAL** | **100.0%** | **21,000,000** |

Provider rewards are an **earned emission pool capped at 8,400,000 STV**,
released on a linearly declining 10-year schedule (year 1: 1,260,000 STV; year
10: 252,000 STV; cumulative 7,560,000 STV = 90% of the pool, plus an
840,000 STV post-year-10 continuation reserve activatable only by timelocked
governance), and paid **only for genuine, verified service**. Staking is
collateral for service quality (slashable for provable misconduct), not a yield
promise; initial tiers are Starter 100, Verified 500, Professional 2,500,
Enterprise 10,000 STV. Service revenue splits 85% provider / 7% treasury / 3%
validators / 3% security & insurance reserve / 2% ecosystem incentives, applied
to Net Settleable Revenue.

**No APY, yield, price, or profitability is defined, implied, or guaranteed
anywhere in this program.** Users can pay for connectivity without holding STV.
Details, vesting proposals, and the machine-verified simulation:
[TOKENOMICS.md](docs/tokenomics/TOKENOMICS.md),
[ECONOMICS.md](docs/tokenomics/ECONOMICS.md),
[simulation_output.txt](docs/tokenomics/simulation_output.txt).

## Repository layout

The committed target is a monorepo (rationale and directory-by-directory plan:
[REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md)):

```text
startsvpn/
├── docs/            program documentation (exists: architecture/, feasibility/,
│                    protocol/, security/, tokenomics/, web/)
├── node/            node-side Rust production workspace + Rattle research PoCs
│                    + operator CLI + installers + integration drills
├── protocol/        language-neutral specs, shared test vectors, compatibility
│                    matrix (the conformance oracle for the Rattle↔Rust gate)
├── clients/         end-user apps: android-kotlin/, desktop/, ios-swift/
├── blockchain/      chain abstraction adapter + pending algorithm-choice work
├── marketplace/     TS marketplace web app + services
├── settlement/      escrow, ledger, staking, token, pricing (Rust workspace)
├── reputation/      reputation computation, feed, signed records
├── explorer/        read-only TS explorer app + indexer
├── dashboard/       operator/admin TS dashboard
├── sdk/             public SDKs (Rust, TypeScript), examples, testnet faucet
├── infrastructure/  testnet environment definitions + kill-one-source drills
├── ci/              pipelines, compatibility-matrix job, PoC conformance job
├── security/        advisories, coordinated disclosure, per-plane threat models
└── scripts/         developer utilities (exists: tokenomics_model.py)
```

Today `docs/` and `scripts/` are populated; the `node/`, `clients/` and CI
scaffolds are being created by concurrent Milestone-2 workstreams; every other
directory is planned with its purpose already fixed in
[REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md) so consumers are built against
frozen, versioned interfaces in dependency order.

## Roadmap summary

The program runs on 10 milestones; the full objective / entry / exit criteria,
deliverables, dependencies, and per-milestone risk notes are in
[ROADMAP.md](ROADMAP.md).

| # | Milestone | Status |
|---:|---|---|
| 1 | Research, architecture & feasibility | **Complete** |
| 2 | Protocol finalization & node core (Rust + Rattle PoCs) | **In progress ← current position** |
| 3 | Discovery, geolocation & multi-hop data plane | Planned |
| 4 | Settlement plane & chain abstraction | Planned |
| 5 | Client applications & SDKs | Planned |
| 6 | Minimal independent testnet (first integration) | Planned |
| 7 | Marketplace & provider dashboard | Planned |
| 8 | Explorer, governance, docs & admin web surfaces | Planned |
| 9 | Security assurance, external audits & public testnet | Planned |
| 10 | Mainnet readiness & token generation (authorization-gated) | Planned |

Every feature ships through a uniform Definition of Done (implementation
evidence, automated tests, compatibility results, security assessment, known
limitations, documentation, operational procedures), and the program's 20 final
success criteria are enumerated in [ROADMAP.md](ROADMAP.md).

## Contributing

StarsVPN is in its research & architecture phase, and the most valuable
contributions right now are **issues and discussions**: review of the STVP
draft specification and its constants, the threat model's residual-risk
dispositions, the tokenomics constraints, and the web-ecosystem specification.
Spec review from protocol engineers, cryptographers (especially PQ
practitioners), and Rust/Kotlin/Swift/TypeScript implementers is welcome.
Code contributions are limited while the Milestone-2 scaffolds land and the
versioned interfaces freeze; a fuller contribution guide will follow the
interface freeze.

One boundary worth stating explicitly: the upstream **Rattle** language project
is a third-party research effort that is, per its own documentation, *not
maintained and not accepting contributions*. That repository is theirs, not
ours; it is not a StarsVPN component, and none of our deliverables depend on
changing it. Our Rattle research PoCs live in `node/rattle-research/` and target
the language as published.

## Security

The security baseline is
[THREAT_MODEL.md](docs/security/THREAT_MODEL.md): 32 registered threats with
attack vector, impact, likelihood, named mitigations, and explicit residual
dispositions (including "accepted — not fully mitigatable" entries such as
global traffic correlation, provider logging, and endpoint compromise — the
model states these limits rather than overclaiming). The coordinated-disclosure
entry point is [SECURITY.md](SECURITY.md); the full process (signed advisories,
contact points, handling policy) lands under `security/` per
[REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md) and is a Milestone-9
deliverable. Please do not open security issues publicly; use the disclosure
channel.

## License

**License: TBD pending governance decision.**

No license has been selected yet, and none is implied. The team will choose and
record the license as an explicit governance decision; until then, all rights
are reserved on the documents in this repository, and no third-party reuse
should be assumed. Third-party components referenced by the feasibility work
(e.g., the upstream Rattle project and its documentation) remain under their
own licenses.
