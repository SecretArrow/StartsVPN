# StarsVPN (STV) — Engineering Roadmap

> **Status of this document.** The 10 milestones below are the program-level
> plan. Current position: **Milestone 1 complete, Milestone 2 in progress**.
> Nothing in this roadmap changes the standing rule: **no software described
> here is deployed, no testnet exists, the token does not exist, and no VPN
> functionality is operational today.** Deployment of any network environment is
> an explicitly recorded authorization decision, never a default.

Companion documents:
[README.md](README.md) (program overview),
[ARCHITECTURE.md](docs/architecture/ARCHITECTURE.md) (20 subsystems, 3 planes),
[REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md) (monorepo plan),
[TRANSPORT_SPEC.md](docs/protocol/TRANSPORT_SPEC.md) (STVP v0.1-draft),
[THREAT_MODEL.md](docs/security/THREAT_MODEL.md) (32 threats),
[RATTLE_FEASIBILITY.md](docs/feasibility/RATTLE_FEASIBILITY.md) (language gate),
[TOKENOMICS.md](docs/tokenomics/TOKENOMICS.md) /
[ECONOMICS.md](docs/tokenomics/ECONOMICS.md) (token & payment design),
[EXPLORER_MARKETPLACE_SPEC.md](docs/web/EXPLORER_MARKETPLACE_SPEC.md) (web surfaces),
[ONION_SPEC.md](docs/protocol/ONION_SPEC.md) /
[ZK_SPEC.md](docs/protocol/ZK_SPEC.md) /
[IDENTITY_AUTH_SPEC.md](docs/protocol/IDENTITY_AUTH_SPEC.md) /
[DNS_PRIVACY_SPEC.md](docs/protocol/DNS_PRIVACY_SPEC.md) /
[TRAFFIC_ANALYSIS_SPEC.md](docs/protocol/TRAFFIC_ANALYSIS_SPEC.md) (privacy-plane specs),
[ANONYMITY_TEST_PROGRAM.md](docs/qa/ANONYMITY_TEST_PROGRAM.md) /
[VALIDATION_REPORT_M2.md](docs/qa/VALIDATION_REPORT_M2.md) (QA program & batch record).

---

## Milestone overview

| # | Milestone | Status | Depends on |
|---:|---|---|---|
| 1 | Research, architecture & feasibility | **Complete** | — |
| 2 | Protocol finalization & node core (Rust + Rattle PoCs) | **In progress — current position** | M1 |
| 3 | Discovery, geolocation & multi-hop data plane | Planned | M2 |
| 4 | Settlement plane & chain abstraction | Planned | M2 (contract interfaces) |
| 5 | Client applications & SDKs | Planned | M2, M3 |
| 6 | Minimal independent testnet (first integration) | Planned | M2–M5 |
| 7 | Marketplace & provider dashboard | Planned | M4 (escrow/pricing interfaces), M6 |
| 8 | Explorer, governance portal, docs portal & admin | Planned | M4, M6 |
| 9 | Security assurance, external audits & public testnet | Planned | M6–M8 |
| 10 | Mainnet readiness & token generation | Planned (authorization-gated) | M9 |

Dependency spine: `protocol/` contracts freeze first (M2), then node-side
consumers (M3–M4), then clients and SDKs (M5), then integration (M6), then web
surfaces (M7–M8), then assurance (M9), then — only with explicit authorization —
mainnet (M10). This ordering is deliberate ([REPO_LAYOUT.md, §5](docs/architecture/REPO_LAYOUT.md)):
every consumer is built against already-frozen versioned interfaces, which is
the only sequencing that makes the compatibility matrix enforceable.

---

## Milestone 1 — Research, architecture & feasibility

**Status: Complete (as of 2026-12-19).**

**Objective.** Establish the honest engineering baseline: what StarsVPN is, how
its 20 subsystems decompose across three trust planes, which language builds
what, what the wire protocol looks like, what the threats are, and what the
token may and may not promise — before any production code is written.

**Entry criteria (were):** program master directive; Rattle upstream repository
available read-only for assessment; no prior StarsVPN artifacts.

**Exit criteria (met, checkable):**

- Architecture document exists with all 20 subsystems, their planes, languages,
  versioned interface names, failure modes and fallbacks — checkable against
  [ARCHITECTURE.md §3](docs/architecture/ARCHITECTURE.md).
- Rattle/AnTT feasibility verdict is evidence-cited (every claim traceable to a
  path in the upstream repository) and concludes with a production decision gate
  — [RATTLE_FEASIBILITY.md](docs/feasibility/RATTLE_FEASIBILITY.md); the three
  UNSUPPORTED node-core capabilities (crypto orchestration, identity validation,
  distributed payment correctness) are named, and production is assigned to
  stable Rust.
- Wire protocol draft (STVP v0.1) exists with a normative constants table,
  handshake and session state machines, multi-hop design, and an explicit
  open-issues / non-overclaims section —
  [TRANSPORT_SPEC.md](docs/protocol/TRANSPORT_SPEC.md).
- Threat model exists with 32 registered threats (TQ/TN/TP/TE/TS/TB), mandated
  algorithm baseline, crypto-agility migration plan, trusted-assumptions table,
  and explicit accepted-residual entries —
  [THREAT_MODEL.md](docs/security/THREAT_MODEL.md).
- Tokenomics exists with a fixed 21,000,000 STV max supply, code-verified
  allocation table (`CHECK: allocation sum = 21,000,000 STV -> PASS` in
  [simulation_output.txt](docs/tokenomics/simulation_output.txt)), emission
  schedule, staking tiers, and a no-APY rule stated in every artifact —
  [TOKENOMICS.md](docs/tokenomics/TOKENOMICS.md),
  [ECONOMICS.md](docs/tokenomics/ECONOMICS.md).
- Monorepo target layout is committed with existing/planned markers —
  [REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md).

**Primary deliverables (all exist):** `docs/architecture/` (ARCHITECTURE.md,
REPO_LAYOUT.md, diagram.txt), `docs/protocol/` (TRANSPORT_SPEC.md,
TEST_VECTORS_PLAN.md), `docs/security/THREAT_MODEL.md`,
`docs/tokenomics/` (TOKENOMICS.md, ECONOMICS.md, simulation_output.txt),
`docs/feasibility/` (RATTLE_FEASIBILITY.md, BUILD_LOG_EXCERPT.txt,
rattle-syntax-cheatsheet.md), and the verification model
`scripts/tokenomics_model.py`.

**Dependencies:** none.

**Risk notes (carried forward):** (1) PQ assumptions vs. real chains — every
candidate settlement chain's actual PQ roadmap may lag the token system's
signature-swappability requirement; mitigation is keeping the chain choice open
with PQ-roadmap criteria mandatory in the evaluation. (2) Multi-hop + accounting
complexity compounds failure modes; mitigation is Rattle PoCs on the state
machines plus test-vector-driven conformance before any production claim. (3)
Three-fallback discipline decay — fallback paths that are designed but never
drilled erode the no-single-dependency property; mitigation is making
kill-one-source drills a testnet acceptance criterion (M6).

---

## Milestone 2 — Protocol finalization & node core (Rust + Rattle PoCs)

**Status: In progress — current position.**

**Objective.** Freeze STVP v1.0 and build the node-core inner loop twice: a
stable-Rust production implementation (`starsvpn-protocol-rs`,
`starsvpn-node` scaffolds) and Rattle research PoCs proving memory-safety
properties of the packet parser and session state machine against the same
test vectors — with the Rattle-Rust gate rule enforced by CI from day one.

**Entry criteria (met):** M1 exit criteria; Rattle feasibility verdict recorded;
wire spec draft available to derive vectors from.

**Exit criteria (planned, checkable):**

- STVP v1.0 spec frozen: constants table final, open issues from v0.1 resolved
  or explicitly deferred with rationale.
- Shared test-vector corpus under `protocol/test-vectors/` generated (not
  hand-written) per [TEST_VECTORS_PLAN.md](docs/protocol/TEST_VECTORS_PLAN.md);
  Rust parser passes 100% of valid/invalid/truncated/malformed vectors.
- Rattle PoC(s) for packet-parser bounds and session FSM pass the same vector
  set with identical accept/drop decisions (compiled on hardware meeting the
  documented bootstrap requirements; **not compiled in this environment** —
  see below).
- Rust node-core crates compile on stable Rust with no `unsafe` in parser paths;
  fuzzing integrated in CI with corpus collection.
- Compatibility-matrix job exists and fails on interface regression
  (`protocol/compatibility/`).
- PoC conformance job exists: a Rattle PoC stale relative to its Rust
  counterpart fails CI (gate rule clause 4).

**What exists today (honest inventory):**

- **Rust production workspace scaffold** (`node/rust-production/` per
  [REPO_LAYOUT.md](docs/architecture/REPO_LAYOUT.md)) — workspace structure and
  crate skeletons being scaffolded by a concurrent workstream; it does not yet
  implement the protocol.
- **Rattle research PoC sources** (`node/rattle-research/`) — STVP
  packet-parser and session-FSM PoCs authored as `.rt` sources,
  **source-ready but not compiled**: the Rattle toolchain does not build in
  this environment (documented bootstrap requirement 4–6 h on 12 cores/32 GiB;
  our 2-core/4 GiB attempt failed at Stage 0, OOM —
  [RATTLE_FEASIBILITY.md §6](docs/feasibility/RATTLE_FEASIBILITY.md)). No
  correctness claim is made until they are compiled and run against vectors on
  adequate hardware.
- **Privacy-plane & QA documentation (authored in this phase)** — the onion
  routing, ZK, identity/auth, DNS-leak and traffic-analysis specs, the node
  visibility matrix, retention/incident/limitations policies, the 21-test
  anonymity program (all planned, none run), and the batch validation record
  ([VALIDATION_REPORT_M2.md](docs/qa/VALIDATION_REPORT_M2.md)). The Rattle
  research sources gained an `auth_parser` field-walk module
  (`node/rattle-research/src/auth_parser.rt`, source-ready, not compiled).
- **Pure Kotlin Android scaffold** (`clients/android-kotlin/`) — project
  skeleton (no Flutter/RN/WebView engine, no Rust-JNI hidden core, per the
  language policy); no VPN functionality.
- **CI workflow definitions** (`.github/workflows/`) — being scaffolded by a
  concurrent workstream.

None of these scaffolds runs, and none constitutes working VPN software.

**Primary deliverables:** frozen STVP v1.0 + test-vector corpus; Rust
`starsvpn-protocol-rs` parser/state machine; Rust `starsvpn-node` runtime
skeleton with journal; Rattle PoCs for parser bounds, session FSM, config
validation; compatibility matrix tooling; CI (build matrix, vector conformance,
PoC-staleness, fuzzing).

**Dependencies:** M1 (spec, feasibility gate, threat model).

**Risk notes:** (1) Rattle compilation requires hardware this program's current
environment lacks; if adequate hardware is not secured, the PoC conformance job
runs only on external runners and the "same vectors" clause is delayed — the
Rust implementation proceeds regardless, and no verification claim is made from
uncompiled sources. (2) PQ library maturity (ML-KEM/ML-DSA implementations are
young in deployment terms) — mitigation: vetted libraries only, hybrid profile,
dual-vendor vector cross-checks ([THREAT_MODEL.md TQ-02](docs/security/THREAT_MODEL.md)).
(3) v0.1 constants may need revision after vector work (e.g., reliable-plane
buffering); the spec's single normative constants table makes such revisions
single-point.

---

## Milestone 3 — Discovery, geolocation & multi-hop data plane

**Status: Planned.**

**Objective.** Implement the control-plane discovery stack (DHT + signed
snapshots + hardcoded bootstrap — three independent sources by design) and the
data-plane multi-hop routing (up to 3-hop circuits, layered encryption, per-hop
failure signaling, prefix-rebuild route replacement), plus the geolocation
verification levels that marketplace listings display honestly.

**Entry criteria:** STVP v1.0 frozen; `protocol/wire/v1` and `discovery/api/v1`
interface contracts frozen; Rust node runtime skeleton from M2.

**Exit criteria (planned, checkable):**

- A client can bootstrap discovery with **any one** of the three sources
  enabled and the other two disabled (drill scripted, repeatable).
- Snapshot signing under PQ keys implemented; a compromised-directory forgery
  test fails closed.
- Multi-hop circuit build/teardown passes the layering test vectors: entry
  learns client + middle only; middle learns neither endpoint; exit learns
  middle + destination only (verified by instrumented test drivers).
- `ROUTE_ERROR` upstream signaling and prefix-rebuild replacement verified by
  fault-injection (kill a middle hop mid-session).
- Geolocation records carry a verification level (provider-declared /
  IP-geolocated / ASN-derived / independently verified) and stale attestations
  render visually distinct in consuming surfaces.
- Replayable signed reputation feed v1 publishing outcome counters only (no
  traffic data — enforced by the CI privacy serialization checklist).

**Primary deliverables:** `starsvpn-discovery` (DHT core), snapshot signer and
bootstrap lists, `starsvpn-routing` + Rattle relay-state-machine PoC,
`geo/attest/v1` verifier services, reputation core/feed v1.

**Dependencies:** M2 (wire contract, node runtime, vector methodology).

**Risk notes:** circuit failure modes compound across hops (double-entry
metering, prefix-rebuild states) — the highest-complexity data-plane risk;
mitigation is the Rattle relay FSM PoC plus fault-injection drills before any
integration claim. Honest-limit note carried from the threat model: multi-hop
raises correlation cost but does not eliminate it (TN-01/TP-06 accepted
residuals); no exit criterion claims otherwise.

---

## Milestone 4 — Settlement plane & chain abstraction

**Status: Planned.**

**Objective.** Implement the settlement plane behind the chain abstraction
layer: escrow state machine, usage-commitment reconciliation, idempotent batch
settlement, staking with evidence-gated slashing, pricing engine, and the token
system design with PQ signature swappability — while the final chain algorithm
choice remains an open, criteria-driven decision.

**Entry criteria:** `accounting/commit/v1`, `escrow/api/v1`,
`settlement/ledger/v1`, `staking/api/v1`, `token/system/v1`,
`pricing/engine/v1` interface contracts frozen (M2 output); usage-commitment
format specified.

**Exit criteria (planned, checkable):**

- Escrow enforces the **max-charge-before-connect guarantee**: the protocol can
  never charge more than the user locked; settlement exceeding escrow is
  rejected by a test that attempts it.
- Ambiguous or missing usage commitments resolve to the buyer-friendly default
  (refund unproven consumption) — tested.
- Any settlement batch replays idempotently from its commitment set — property
  test over randomized commitment orders.
- Reward-pool hard cap (8,400,000 STV) enforced fail-closed: a mint/release
  that would exceed the cap reverts regardless of caller — negative test.
- Staking tiers (100 / 500 / 2,500 / 10,000 STV initial proposals) live;
  unbonding blocked during pending dispute; slashing requires evidence +
  challenge period (never instant, never automatic).
- Chain-adapter swap is a configuration change: the escrow/staking test suite
  passes unchanged against a second dev-mode chain.
- CI privacy checklist rejects any serialization carrying user-activity fields
  into control/settlement traffic (structural check, not review convention).

**Primary deliverables:** `starsvpn-escrow`, `starsvpn-settlement`,
`starsvpn-staking`, `starsvpn-token` (design + reference tests),
`starsvpn-pricing` (deterministic, replayable quotes with inputs-hash),
`starsvpn-chain-adapter` + candidate-chain evaluation matrix (PQ migration
roadmap, validation decentralization, fee predictability, contract capability,
ecosystem maturity, multi-client support).

**Dependencies:** M2 (interfaces); token-side invariants from M1 tokenomics
(verified model output is the source of truth for every number).

**Risk notes:** (1) candidate chains' PQ roadmaps may lag the signature-
swappability requirement — the choice stays open and criteria-weighted; no
mainnet deployment without recorded authorization. (2) Smart-contract bug class
risk is bounded by design (escrow caps, batch replay) but only audits (M9)
reduce it; no "settled = correct" claim is made pre-audit. (3) Economic
security is probabilistic (TA-7): an attacker exceeding total honest stake wins
any stake game by definition — documented, not solved.

---

## Milestone 5 — Client applications & SDKs

**Status: Planned.**

**Objective.** Ship the first end-user clients against frozen interfaces: the
pure-Kotlin Android app (VpnService, Jetpack, Coroutines/Flow, JVM crypto), the
Swift iOS app (Network Extension), the Rust-core desktop client, and the public
SDKs (Rust native, TypeScript web) with pinned interface versions.

**Entry criteria:** M2 wire contract + M3 discovery/marketplace read paths
available; SDK surface inventory frozen; `sdk/client/v1` contract published.

**Exit criteria (planned, checkable):**

- Kill switch fails closed on every platform — verified by tunnel-death test on
  each OS; no traffic leaves the device outside the TUN while the client is in
  "protected" state.
- DNS never resolves outside the tunnel (interception at TUN; fail closed) and
  IPv6 cannot bypass (dual-family rules) — platform test suites green
  (THREAT_MODEL.md TN-04/TN-05 mitigations).
- The negotiated security profile (PQ-Secure / Hybrid-Secure /
  Classical-Compat / Unverified) renders on every platform; a profile change or
  Unverified state requires explicit user acknowledgment — UI-conformance test
  per platform (TRANSPORT_SPEC.md §9.5 display requirements).
- Android app contains no Flutter/RN/WebView engine and no Rust-JNI core
  (verifiable in the dependency graph); iOS uses Network Extension.
- SDKs pin interface versions and fail fast with actionable errors against
  incompatible nodes.
- No-logs statement, honest-limit disclosures (entry sees source IP; exits see
  destinations; multi-hop narrows but does not eliminate correlation) render in
  first-run UX — content review against THREAT_MODEL.md §1 honesty rules.

**Primary deliverables:** `clients/android-kotlin/` (pure Kotlin),
`clients/ios-swift/`, `clients/desktop/` (Rust core + shells), `sdk/rust/`,
`sdk/typescript/`, `sdk/examples/` pinned to SDK versions.

**Dependencies:** M2, M3 (discovery), M4 (purchase flows against escrow test
instances).

**Risk notes:** endpoint compromise defeats everything above the OS (TE-01,
accepted residual — client docs must state it); keystore-bound wallet keys and
SLH-DSA release signing (TE-04) are the bounded mitigations. Mobile OS
quirks (DNS special-purpose resolvers, interface-state edge cases) are
per-platform runbook items, not solvable once in shared code — which is itself
the reason for the platform-native language policy.

---

## Milestone 6 — Minimal independent testnet (first integration)

**Status: Planned.** Deployment of this environment requires an explicit go
decision recorded after the M2–M5 reviews; it is not automatic.

**Objective.** Stand up the smallest network that exercises all three planes
and every designed fallback, per the M1 deployment-topology design
([ARCHITECTURE.md §5](docs/architecture/ARCHITECTURE.md)): 9 nodes across at
least 3 regions — 3 full providers, 2 relay-only, 2 bootstrap/discovery seeds,
1 settlement chain node (dev-mode chain via the adapter), 1 explorer/indexer
host.

**Entry criteria:** M2–M5 exit criteria met; drill harness written; success
criteria defined in advance (below) and approved.

**Exit criteria (planned, checkable — the pre-agreed success tests):**

- Sessions survive a discovery outage (kill the DHT; signed snapshots +
  hardcoded bootstrap keep the network usable).
- A settlement outage pauses payouts but **not** traffic (existing sessions run
  on their accounting commitments; queued batches replay correctly on return).
- A corrupted/malformed packet stream never crashes a node (fuzz corpus
  replayed at line rate against a live node; zero panics, counters increment).
- Kill-one-source drills pass for all three discovery sources, in every
  combination of one-disabled.
- One desktop client (Rust core) and one Android client (pure Kotlin) drive
  the testnet end-to-end (the two extremes of the language policy).
- The explorer runs read-only with no privileged credentials and renders
  recomputable data.
- Geolocation runs in self-declared mode first, and listings honestly display
  "unverified" status where applicable.

**Primary deliverables:** `infrastructure/` environment definitions (providers,
relays, seeds, dev-mode chain, indexer), kill-one-source drill harness,
`node/tests/` integration suites, faucet service scaffold (disabled until
authorized).

**Dependencies:** M2–M5.

**Risk notes:** the testnet is where designed-but-undrilled fallbacks die; the
acceptance criteria are drills, not assertions, precisely to catch discipline
decay early. Chain choice remains a configuration; a dev-mode convenience chain
must not silently become the answer to the algorithm-choice question.

---

## Milestone 7 — Marketplace & provider dashboard

**Status: Planned.**

**Objective.** Build the buyer-facing marketplace (browse/search/compare
listings, order creation, dispute entry) and the provider/operator dashboard,
per [EXPLORER_MARKETPLACE_SPEC.md](docs/web/EXPLORER_MARKETPLACE_SPEC.md):
TypeScript surfaces over frozen control/settlement interfaces, real data only
(no mock data in production; mock only behind an explicit dev flag), and
never-fabricate-location labeling.

**Entry criteria:** M6 testnet provides live data sources;
`marketplace/api/v1`, `pricing/engine/v1`, `escrow/api/v1` endpoints
implemented; the spec's data requirements are satisfied by real backend APIs.

**Exit criteria (planned, checkable):**

- Country/city/node browse → compare → select → connect journeys work end to
  end against live data, with per-GB / per-hour / package price display and
  the signed max-charge-before-connect cap shown before connect.
- Every geo field renders its source label (provider-declared /
  IP-geolocated / ASN-derived / independently verified); stale attestations
  visually distinct — UI tests assert label presence, not just data presence.
- Security indicators render with the defined color semantics and never
  silently de-emphasize Unverified.
- Marketplace outage does not kill active sessions; browsing works from cached
  signed listings when backends are degraded — chaos test.
- Request signing implemented per the spec's API authentication model;
  unsigned requests rejected.
- Accessibility (WCAG 2.1 AA target) and responsive (375px upward) checks pass
  on all flows.

**Primary deliverables:** `marketplace/web/` + `marketplace/services/` (BFF),
`dashboard/` (provider management, authenticated against `node/admin/v1`),
integration tests against the testnet.

**Dependencies:** M4 (escrow/pricing), M6 (live data).

**Risk notes:** the marketplace is the surface where honest-display failures
(unlabeled geo, silent security downgrades in UI) would do the most reputational
damage; the required-real-data rule exists because mock data in production
surfaces is the classic way a marketplace demo becomes a fabricated claim. UX
complexity — not crypto — is the risk here, per the architecture's technology
table.

---

## Milestone 8 — Explorer, governance portal, docs portal & admin

**Status: Planned.**

**Objective.** Complete the public web ecosystem: the read-only explorer
(provider listings, reputation records, settlement batch aggregates, slashing
history, governance state), the governance portal (proposal → discussion → vote
→ timelocked execution), the docs portal (specs, test vectors, SDK docs), and
the admin surface — all TypeScript, all per
[EXPLORER_MARKETPLACE_SPEC.md](docs/web/EXPLORER_MARKETPLACE_SPEC.md).

**Entry criteria:** M6 indexer running; `governance/api/v1`,
`explorer/api/v1` implemented; docs corpus from M1–M7 ready to publish.

**Exit criteria (planned, checkable):**

- Every value the explorer renders is independently recomputable by a third
  party from chain state and signed records — verified by an external
  recomputation script in CI against the testnet.
- Explorer holds no privileged credentials by construction (config audit).
- Governance authority is parameter/code-version scoped: a proposal attempting
  to touch user traffic or the max-supply invariant is invalid by construction
  (negative test); execution is timelocked and cancellable.
- Docs portal publishes versioned specs and content-addressed test vectors;
  mirrors exist so no single bulletin board is a dependency.
- Admin surface enforces aggregate-only observability (no per-user timelines;
  serialization checklist applies to every chart's data source).

**Primary deliverables:** `explorer/web/` + `explorer/indexer/`, governance
frontend over Rust execution contracts, docs portal, `dashboard/` admin
extensions.

**Dependencies:** M4, M6.

**Risk notes:** the explorer is a pure derived view — its outage removes
transparency browsing, not the network; keeping it credential-free is the
design property that makes the transparency claim credible. Governance-frontend
outage must never invalidate on-chain voting (direct chain interaction remains
possible) — tested.

---

## Milestone 9 — Security assurance, external audits & public testnet

**Status: Planned.**

**Objective.** Subject everything to independent scrutiny: external audits of
the protocol/ cryptography usage, settlement contracts, and client
kill-switch/leak behavior; continuous fuzzing with published corpus growth;
coordinated-disclosure process live; reproducible builds and SLH-DSA release
signing ceremony operational; then open a public testnet.

**Entry criteria:** M6–M8 exit criteria met; threat model maintenance rule
satisfied (all register entries current against implemented protocol);
audit scope agreed.

**Exit criteria (planned, checkable):**

- At least one independent external audit completed per critical area
  (transport protocol & crypto usage; settlement contracts; client
  leak-prevention), findings triaged, fixes re-reviewed; reports published.
- Reproducible builds cross-checked by two independent builders before
  release signing; SLH-DSA signing ceremony (offline, dual control) executed
  and recorded — per THREAT_MODEL.md TS-01/TE-04 mitigations.
- `security/advisories/` and `security/disclosure/` live with signed advisory
  distribution and mirrored bulletins.
- Public testnet open with faucet, onboarding docs, and the kill-one-source
  drills continuing to pass on the public topology.
- Residual-risk table republished: every accepted-residual entry re-affirmed
  or newly mitigated, with evidence.

**Primary deliverables:** audit reports + remediations, disclosure process
document (`SECURITY.md`, contact points, handling policy), signed release
pipeline, public testnet environment, faucet.

**Dependencies:** M6–M8.

**Risk notes:** audits reduce but do not eliminate the smart-contract bug class
and supply-chain class (TS-01 accepted in the threat model as "partially
mitigated" at best); the program must not present audit completion as a proof
of security — the threat model's verification-honesty section applies to
audits the same discipline it applies to Rattle proofs.

---

## Milestone 10 — Mainnet readiness & token generation

**Status: Planned — authorization-gated. Nothing in M1–M9 authorizes this
milestone by default; it requires an explicit, recorded governance/program
decision, and no mainnet environment may exist in `infrastructure/` before that
decision.**

**Objective.** Take everything through final readiness review and — only on an
explicit go decision — deploy mainnet and generate the STV token exactly per
the verified tokenomics (21,000,000 STV max; allocation table as verified by
`scripts/tokenomics_model.py`).

**Entry criteria (all mandatory):** M9 exit criteria; the 20 success criteria
below each have recorded evidence or a governance-accepted exception with
rationale; token generation parameters match the verified allocation to the
STV; vesting contracts implemented per the initial proposals with timelocked
governance scope; legal/regulatory review complete for the token rollout in the
chosen jurisdictions.

**Exit criteria (planned, checkable):**

- Readiness review board signs off against the 20 success criteria with
  evidence links (no criterion waived silently).
- Token generation executes the verified allocation exactly: on-chain balances
  sum to 21,000,000 STV, no mint path beyond the reward-pool cap; independent
  verification script recomputes the allocation from the verified table.
- Provider-reward emission schedule active with fail-closed cap enforcement
  (negative tests on mainnet-forbid paths run in CI forever).
- No-APY / no-yield-promise language audited across every public surface.
- Monitoring, incident runbooks, and abuse-response processes operational
  (aggregate-only observability enforced).
- Post-launch: compatibility matrix, advisory, and disclosure processes remain
  live; governance timelocks active; no emergency admin key over user funds
  exists (by construction — verified).

**Primary deliverables:** mainnet environment (authorization record in
`docs/decisions/`), token generation + vesting contracts, launch runbooks,
public monitoring surfaces.

**Dependencies:** M9; recorded authorization decision.

**Risk notes:** this is the only milestone with irreversible surface (token
generation). The mitigation is structural: the 21M cap and 8.4M pool cap are
excluded from governance-adjustable parameters and enforced fail-closed in
contract code, so the irreversible step cannot exceed its verified envelope.
Any launch-window risk (liquidity, operational load, abuse pressure) is handled
by staged rollout with the M6-style drill discipline continuing.

---

## Definition of Done per feature

Every feature-level release, in every milestone, passes the same seven quality
gates before it is declared done. A gate without recorded evidence is a gate
not passed; "in progress" features may cite partial evidence, but no milestone
exit criterion may.

| # | Gate | What it requires | Checkable evidence |
|---:|---|---|---|
| 1 | **Implementation evidence** | The feature exists as code in the repository, builds on supported targets, and matches the frozen interface contract it claims to implement | CI build green on the declared target matrix; interface version declared in the crate/package |
| 2 | **Automated tests** | Unit + integration tests covering the normative behaviors *and* the failure modes (fail-closed paths included); fuzzing for parsers with corpus committed | Test suite + fuzz job green in CI; coverage of error taxonomy asserted, not eyeballed |
| 3 | **Compatibility results** | The node-client version matrix row for this feature is regenerated and passes against the shared test-vector corpus; any interface change lands in the same commit as its consumers | `protocol/compatibility/` matrix regenerated; vector conformance job result recorded in the release notes |
| 4 | **Security assessment** | The feature is checked against the threat model: affected register entries updated, STRIDE boundary table re-reviewed, residual dispositions restated where touched | Threat-model diff referenced in the PR; no unreviewed entry left stale (the threat model's own maintenance rule) |
| 5 | **Known limitations** | What the feature does *not* do is written down where the feature is documented — no overclaims, no silent scope growth | A "known limitations" section in the feature's docs; cross-checked against THREAT_MODEL.md accepted residuals |
| 6 | **Documentation** | Interface contract, behavior spec, user-facing description (honest status language), and update notes exist and are published to the docs portal | Docs PR merged and linked from the release; status language matches the program's honest-status rule |
| 7 | **Operational procedures** | Runbooks for deploy, upgrade, rollback, and failure (including the applicable kill-one-source drills and observability counters) exist; aggregate-only observability respected | Runbook path under `docs/runbooks/`; drill scripts present where applicable; privacy serialization checklist applied to every new telemetry field |

---

## Success criteria (program-level, 20 final criteria)

These are the program's final acceptance criteria, each mapped to the milestone
that must evidence it and the primary verifying artifact. At Milestone 10 every
row must have recorded evidence or a governance-accepted exception. Numbering
(SC-01 … SC-20) is stable for traceability from reviews and audit reports.

| # | Criterion | Evidenced by | Verifying artifact |
|---:|---|---|---|
| SC-01 | Every session negotiates a PQ or hybrid profile; no silent downgrade is possible; `Unverified` requires explicit user override | M2, M5 | Test vectors (all profiles) + per-platform UI conformance tests |
| SC-02 | No packet stream crashes a node; parsing validates before allocation, fails closed everywhere | M2, M6 | Fuzz corpus at line rate on live testnet node; zero-panic assertion |
| SC-03 | Replay protection is proven interoperable: sliding window + reliable-plane ordering behave identically across independent implementations | M2 | Shared vector corpus, identical accept/drop decisions |
| SC-04 | In a default multi-hop circuit no single provider observes both client identity and destination | M3, M6 | Instrumented layering tests on the 9-node testnet |
| SC-05 | DNS never leaves the tunnel; resolution fails closed rather than leaking | M5 | Per-platform DNS leak test suites |
| SC-06 | IPv6 cannot bypass the tunnel (dual-family kill-switch rules) | M5 | Per-platform IPv6 leak tests |
| SC-07 | Kill switch fails closed on every supported platform | M5 | Tunnel-death tests on each OS |
| SC-08 | Plane separation is structurally enforced: no user-activity field can enter control or settlement serialization | M4 onward | CI privacy serialization checklist (structural check) |
| SC-09 | No single company-operated dependency: the network bootstraps and operates with any one discovery source disabled | M3, M6 | Kill-one-source drills, all combinations |
| SC-10 | Settlement batches replay idempotently from signed commitments; divergence triggers dispute, never silent settlement | M4 | Property tests over randomized commitment orders |
| SC-11 | The max-charge-before-connect guarantee holds: a user can never be charged more than the locked escrow | M4 | Escrow negative tests (over-charge attempts rejected) |
| SC-12 | Ambiguous or missing usage commitments resolve buyer-friendly (refund unproven consumption) | M4 | Escrow dispute-path tests |
| SC-13 | Max supply is 21,000,000 STV and the reward pool cap is 8,400,000 STV, both enforced fail-closed and excluded from governance adjustment | M4, M10 | Contract negative tests + independent allocation verification script |
| SC-14 | Provider rewards are paid only for genuine, verified service; no APY, yield, or profitability promise exists on any protocol surface | M7–M10 | Attestation/settlement cross-checks + public-surface language audit |
| SC-15 | Slashing is evidence-gated with a challenge period; unstaking is blocked during pending disputes; no instant automatic penalties | M4 | Staking lifecycle tests incl. dispute-window cases |
| SC-16 | Governance authority is limited to parameters and code versions, timelocked and cancellable; it can never touch user traffic or the supply invariant | M8 | Governance negative tests (invalid-proposal classes rejected by construction) |
| SC-17 | The Rattle-Rust gate holds: no Rattle code in any production binary; PoCs share the wire contract and test vectors; a stale PoC fails CI | M2 onward | PoC conformance job + binary provenance audit |
| SC-18 | The node-client compatibility matrix is published, enforced, and regenerating on every release; wire changes are additive within a major version | M2 onward | `protocol/compatibility/` job in CI |
| SC-19 | Every location shown to a user carries its true source label (provider-declared / IP-geolocated / ASN-derived / independently verified); locations are never fabricated | M7, M8 | Marketplace/explorer UI tests asserting label presence + staleness rendering |
| SC-20 | Every public explorer value is independently recomputable from chain state and signed records; the explorer holds no privileged credentials | M8 | Third-party recomputation script in CI + explorer config audit |

**Honesty meta-criterion (applies to all 20):** a criterion is only "evidenced"
by artifacts that exist in the repository or CI output at the time of the claim.
Until Milestone 2's exit criteria are met, the current true status of every row
above is *planned/documented* — designs and verification methods exist, running
evidence does not.
