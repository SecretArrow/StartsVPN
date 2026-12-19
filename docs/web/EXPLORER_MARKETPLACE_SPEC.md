# StarsVPN Web Ecosystem — Explorer & Marketplace Specification

**Document:** STV web surfaces specification (v0.1, **planned software — no
implementation exists yet**)
**Status:** Specification draft. The TypeScript applications described here are
planned deliverables of Milestones 7–8 (see [ROADMAP.md](../../ROADMAP.md)).
Nothing in this document is deployed or operational.
**Scope:** The six TypeScript web surfaces of the StarsVPN ecosystem — provider
dashboard, marketplace, public explorer, governance portal, docs portal, and
admin — their user journeys, backend data requirements, honesty rules
(real data, never fabricated locations), security-indicator display contract,
accessibility/responsive requirements, and the API authentication model.
**Sources of truth:** [TRANSPORT_SPEC.md](../protocol/TRANSPORT_SPEC.md)
(profiles, display requirements §9.5), [THREAT_MODEL.md](../security/THREAT_MODEL.md)
(profiles §5.2, honesty rules §1, observability §6.3 of
[ARCHITECTURE.md](../architecture/ARCHITECTURE.md)),
[TOKENOMICS.md](../tokenomics/TOKENOMICS.md) /
[ECONOMICS.md](../tokenomics/ECONOMICS.md) (pricing and payment mechanics),
[REPO_LAYOUT.md](../architecture/REPO_LAYOUT.md) (directory homes),
[ARCHITECTURE.md](../architecture/ARCHITECTURE.md) (interfaces per subsystem).

---

## 1. Overview and status

The StarsVPN web ecosystem is six TypeScript applications sharing one design
system, one SDK (`@starsvpn/sdk`), and one non-negotiable rule: **these
surfaces render only real data**. They are the public face of the network's
transparency claims — the explorer must be recomputable by third parties, the
marketplace must never display a location it cannot source, and no surface may
ever imply capability (working VPN, live token, deployed network) that does
not exist. Until Milestone 6's testnet provides live data, none of these
applications has a backend to talk to; they are specified now so their API
requirements shape the Milestone 4–6 interface freeze rather than lag it.

| Surface | Milestone | Package | Plane / authority |
|---|---|---|---|
| Marketplace | M7 | `@starsvpn/marketplace` | Control (UI over settlement actions) |
| Provider dashboard | M7 | `@starsvpn/dashboard` | Control/settlement, provider-scoped |
| Public explorer | M8 | `@starsvpn/explorer` | Control, read-only, no credentials |
| Governance portal | M8 | `@starsvpn/marketplace` (governance module) | Control + settlement execution |
| Docs portal | M8 | `@starsvpn/docs` (tooling) | Control (external-facing) |
| Admin | M8 | `@starsvpn/dashboard` (admin module) | Control, aggregate-only observability |

## 2. Cross-cutting rules (apply to every surface)

### 2.1 Required-real-data rule (no mock data in production)

1. **Production builds must not contain mock data.** Mock modules live in
   `src/mocks/` and are behind an explicit `STV_DEV_FIXTURES=1` build flag;
   the production build configuration fails the build if a mock module is
   imported outside that flag (enforced by lint/import-boundary rules and CI,
   not by convention).
2. **Missing data renders as missing.** If a backend API is unreachable or
   returns an error, the surface renders an explicit "data unavailable" state
   with the last-successful-update timestamp — never a placeholder value, a
   spun-down sample, or an interpolated figure.
3. **Every number is attributable.** Each monetary figure links to the
   settlement batch, quote, or accounting record that produced it; each
   reputation value links to the signed record and its algorithm version.
4. **Honest status language.** Until the corresponding milestone ships, any
   staged demo build must display a persistent banner stating that it runs
   against development fixtures and that no StarsVPN network exists.
5. **Aggregate-only observability.** No surface may render per-user timelines,
   destinations, DNS, or any user-activity field; charts render node/network
   aggregates (bytes, sessions, error counts, pass/fail attestations) per the
   observability contract in [ARCHITECTURE.md §6.3](../architecture/ARCHITECTURE.md).
   The CI privacy serialization checklist applies to every new data field.

### 2.2 Never-fabricate-locations rule

Every geographic field shown to a user must carry exactly one source label,
and the label must come from the backend attestation record — never be
inferred client-side:

| Label | Meaning | Display requirement |
|---|---|---|
| `provider-declared` | Self-declared by the operator, no independent check | Gray/neutral chip; tooltip: "Declared by the provider, not independently verified" |
| `ip-geolocated` | Derived from network-geolocation data sources | Blue chip; verifier and lookup date shown |
| `asn-derived` | Derived from routing/ASN registry data (RIR/route data) | Blue chip; ASN shown; may be coarser than city level — renders region granularity only |
| `independently verified` | Corroborated by multiple independent verifiers per `geo/attest/v1` | Green chip; links to the signed attestation record(s) |

Rules: (a) locations are rendered **only** from attestation records via
`GET /v1/geo/attestations/{node_id}`; a missing record renders "location
unverified", never a guessed value; (b) stale attestations (past expiry)
render visually distinct and sort lower in search; (c) if
`ip-geolocated` and `asn-derived` sources disagree, the surface shows both
with their granularities and does not silently pick one; (d) cities are shown
only when a labeled source supports city granularity — `asn-derived` records
render at region/country granularity; (e) search filters never return a node
whose declared country contradicts its attestation record without the
discrepancy visible in the result row.

### 2.3 Security indicator display contract

All surfaces render the negotiated security profile per
[TRANSPORT_SPEC.md §3.1/§9.5](../protocol/TRANSPORT_SPEC.md) and
[THREAT_MODEL.md §5.2](../security/THREAT_MODEL.md), with fixed color
semantics — and always color **plus text plus icon** (never color alone, per
§2.4):

| Profile | Color semantics | Meaning shown |
|---|---|---|
| `PQ-Secure` | Green | "Post-quantum secure — pure PQ primitives (ML-KEM-768 / ML-DSA-65)" |
| `Hybrid-Secure` | Teal/blue | "Hybrid secure — classical + PQ combined; secure if either holds" |
| `Classical-Compat` | Amber | "Classical only — weaker; shown during migration window only" |
| `Unverified` | Red + persistent warning state | "Identity verification failed — connect only if you accept the risk" |

Non-negotiables: the indicator renders the **weakest profile on the live
path** (multi-hop sessions show the weakest hop); `Unverified` is a warning
state that requires explicit user acknowledgment (modal, keyboard accessible)
before any connect action and can never be de-emphasized or auto-dismissed;
any profile *change* mid-session re-prompts; session surfaces additionally
render node identity verification result, current key epoch, per-hop
latency/cost, and degrade/TCP-fallback status (all per TRANSPORT_SPEC §9.5).

### 2.4 Accessibility and responsive requirements

1. **WCAG 2.1 AA** target for all six surfaces: keyboard-navigable flows, focus
   visible, ARIA live regions announcing security-state changes and price
   confirmations, contrast per AA, color never the sole carrier of meaning
   (hence the color+text+icon rule above).
2. **Responsive from 375 px up**: fluid layouts (`max-width`/flex/grid, no
   fixed page widths), touch targets ≥ 44 px, tables wrapped in
   `overflow-x: auto` containers, multi-column grids collapse to one column
   below 640 px. The connect flow must be completable one-handed on a phone.
3. **Internationalization-ready**: all strings externalized; prices rendered
   in the user's fiat/stablecoin reference with the raw quote available.
4. **Progressive degradation**: surfaces remain readable (static content) if
   JS-supplied data fails; the "data unavailable" state is screen-reader
   announced.

### 2.5 API authentication model (request signing)

Two request classes:

- **Public read-only** (explorer, docs, marketplace browse): no
  authentication, but responses are **signed and versioned** where they are
  directory data (signed node snapshots, manifest, reputation records);
  clients verify signatures and reject beyond-TTL data per the B5 boundary
  rule in [THREAT_MODEL.md §3](../security/THREAT_MODEL.md).
- **Authenticated** (purchases, provider operations, governance, admin):
  **every request is signed with the requester's wallet key (ML-DSA-65
  scheme; hybrid dual-signature during transition)** — no bearer sessions,
  no long-lived server-side session secrets. Flow:

  1. Client fetches a challenge: `POST /v1/auth/challenge` with body
     `{ "key_id": "<base64>" }`; server returns `{ "nonce": "...", "expires_at": "..." }`
     (valid 300 s).
  2. Client signs a canonical request string:
     `STV-v1-request ‖ method ‖ path ‖ sorted-query ‖ sha256(body) ‖ timestamp ‖ nonce`
     and sends headers `STV-Key-ID`, `STV-Timestamp`, `STV-Nonce`,
     `STV-Signature`, `STV-Key-Profile` (`pq` | `hybrid`).
  3. Server verifies signature against `key_id`, rejects timestamp skew
     > 300 s, and replays nonces within the window (challenge nonce is
     single-use; replay cache is the primary control, mirroring TQ-04).
  4. Authorization is key-scoped by role claim bound at registration
     (provider identity key, user wallet, admin attestation); admin keys are
     attested against `node/admin/v1` and must be ML-DSA-65 — no
     classical-only admin keys, ever (per the HNDL rule: nothing long-lived
     is protected by classical-only mechanisms).

  Passwords never exist in the system; there is nothing to phish. Key
  material lives in the platform keystore / wallet integration — never in
  web-app localStorage.

### 2.6 Backend API inventory

Endpoints required to exist (implemented by Rust services through the
versioned interfaces; names here are the HTTP/WS projections the web SDK
pins). Named once, referenced by surface in §3–§8.

**Discovery & directory (control plane)**

| # | Endpoint | Purpose |
|---:|---|---|
| E1 | `GET /v1/nodes?country=ID&city=Jakarta&hop_role=exit&max_price=0.010&min_reputation=0.8&ipv6=true&page=2` | Search node listings (filters: country, city, hop role, max per-GB price, min reputation, IPv6 support) |
| E2 | `GET /v1/nodes/{node_id}` | One listing: identity, capacity, prices, profiles, geo labels, attestation refs |
| E3 | `GET /v1/manifest` | Signed network manifest (node identity keys, supported profiles/versions) |
| E4 | `GET /v1/snapshots/nodes` | Signed discovery snapshot (offline-browse fallback source) |
| E5 | `GET /v1/geo/attestations/{node_id}` | Geo attestation records with source labels + expiry |
| E6 | `GET /v1/providers/{id}/offers` | Provider's price offers (per-GB / per-hour / package) |
| E7 | `GET /v1/providers/{id}/reputation` | Signed reputation record (versioned, replayable) |
| E8 | `GET /v1/providers/{id}` | Public provider profile (operator since, stake tier, capacity) |

**Marketplace & session (control + settlement actions)**

| # | Endpoint | Purpose |
|---:|---|---|
| E9 | `POST /v1/quotes` | Deterministic price quote for a request (inputs hash, expiry) |
| E10 | `POST /v1/orders` | Create purchase order (opens escrow; signed session terms) |
| E11 | `GET /v1/orders/{id}` | Order state (state machine from ARCHITECTURE §3.7) |
| E12 | `POST /v1/orders/{id}/dispute` | Open dispute (asynchronous by design) |
| E13 | `GET /v1/usage/session/{id}` | Session usage to date: bytes up/down, duration, charge vs. escrow cap |
| E14 | `GET /v1/session/{id}/security-state` | Negotiated profile, identity result, epoch, degrade status |
| E15 | `WS /v1/session/{id}/events` | Live session events (profile change, degrade, route rebuild, quota warnings) |
| E16 | `GET /v1/wallet/balance` | Escrow + balance positions (authenticated) |

**Provider dashboard (authenticated, provider key)**

| # | Endpoint | Purpose |
|---:|---|---|
| E17 | `GET /v1/provider/me` | Own listing state, stake tier, attestation status |
| E18 | `PUT /v1/provider/me/listing` | Update capacity/pricing preferences |
| E19 | `POST /v1/provider/me/attestations` | Renew geo/self attestation |
| E20 | `GET /v1/provider/me/sessions` | Aggregate session counters only (no user timelines) |
| E21 | `GET /v1/provider/me/earnings` | Payout batches, revenue share per [ECONOMICS.md §1](../tokenomics/ECONOMICS.md) |
| E22 | `POST /v1/provider/me/stake` | Bond / raise stake tier |
| E23 | `DELETE /v1/provider/me/stake` | Unbond (blocked while a dispute is pending — 4xx with reason) |
| E24 | `GET /v1/provider/me/disputes` | Dispute queue + evidence deadlines |

**Explorer (read-only, recomputable)**

| # | Endpoint | Purpose |
|---:|---|---|
| E25 | `GET /v1/explorer/providers` | Public provider directory for transparency views |
| E26 | `GET /v1/explorer/providers/{id}` | Full public record (stake, reputation version, slashing history) |
| E27 | `GET /v1/explorer/settlement/batches?from=..&to=..` | Settlement batches: G, X, N and split per batch (auditable split basis) |
| E28 | `GET /v1/explorer/settlement/batches/{id}` | One batch with commitment digests |
| E29 | `GET /v1/explorer/slashing` | Slashing history (evidence-linked) |
| E30 | `GET /v1/explorer/stats` | Network aggregates (nodes, sessions, bytes) — counters only |

**Governance (authenticated where marked)**

| # | Endpoint | Purpose |
|---:|---|---|
| E31 | `GET /v1/governance/proposals?state=active` | Proposal list with state |
| E32 | `GET /v1/governance/proposals/{id}` | One proposal: text, impact analysis, vote tallies, timelock state |
| E33 | `POST /v1/governance/proposals` | Submit proposal (auth; impact analysis required pre-vote) |
| E34 | `POST /v1/governance/proposals/{id}/votes` | Cast vote (auth; voting power from token system) |
| E35 | `GET /v1/governance/proposals/{id}/votes` | Public vote record |
| E36 | `GET /v1/governance/parameters` | Adjustable-parameter set, current values, timelock queue; hard caps (21M supply, 8.4M pool) listed as *not adjustable* |

**Docs portal & admin**

| # | Endpoint | Purpose |
|---:|---|---|
| E37 | `GET /v1/docs/versions` | Spec/vector manifest (content-addressed, versioned) |
| E38 | `GET /v1/docs/vectors/{content_hash}` | Fetch a test-vector set by content hash |
| E39 | `GET /v1/admin/nodes/{id}/health` | Node health attestations (pass/fail) — admin key |
| E40 | `POST /v1/admin/advisories` | Publish signed security advisory (mirrored distribution) |
| E41 | `GET /v1/admin/anomalies` | Aggregate anomaly signals (envelope violations, error rates) — no user data |
| E42 | `POST /v1/auth/challenge` | Auth challenge issue (§2.5) |

Total: **42 endpoints** (41 HTTP + 1 WebSocket). Every authenticated endpoint
follows the §2.5 signing model; every directory/record endpoint returns signed,
versioned payloads with a TTL the SDK enforces.

## 3. Marketplace

**Purpose.** The buyer-facing surface where providers, locations, prices, and
reputation are browsed, compared, and purchased: listing search, order
creation, dispute entry — the control-plane front end orchestrating settlement
actions, per [ARCHITECTURE.md §3.7](../architecture/ARCHITECTURE.md).

**Core user journeys.**

- *Browse & select (see §9 for the full selection UX).* (1) Open marketplace;
  (2) filter by country/city (geo-labeled results only), hop role, max price,
  IPv6; (3) open a node card: identity, PQ profiles offered, reputation
  (versioned), attestation labels, per-GB/per-hour/package prices, uptime
  counters; (4) compare up to 5 nodes side by side; (5) request quote (E9) and
  see price + inputs hash + expiry.
- *Purchase & connect.* (1) Choose offer (E6) and create order (E10); (2)
  review the **max-charge-before-connect** screen: the escrow amount as the
  hard ceiling, per-unit pricing and the session cap — both signed into the
  session terms; (3) confirm and open escrow; (4) hand off to the client app
  for tunnel establishment; (5) watch live usage (E13, E15) — bytes,
  duration, spend vs. cap.
- *Dispute.* (1) From an order or session, open dispute (E12); (2) attach the
  client's signed counter-range claims (per TRANSPORT_SPEC §6); (3) track
  asynchronous dispute state; funds frozen during the window per
  [ECONOMICS.md §6](../tokenomics/ECONOMICS.md).

**Data requirements.** E1–E16 plus E42. Browsing must also work from E4
(signed snapshot) when live discovery is degraded — the marketplace being down
never kills active sessions, and purchases (settlement actions) correctly fail
while browse keeps working ([ARCHITECTURE §3.7](../architecture/ARCHITECTURE.md)).

**Surface-specific rules.** Real-data rule applies with prejudice: **no
sample/fictitious nodes, prices, or locations ever** in production builds;
geo labels per §2.2 on every result; security chips per §2.3 on every node
card; the price shown is always the quote's output (E9), never a client-side
estimate.

## 4. Provider dashboard

**Purpose.** The operator surface for onboarding, listing management,
attestation renewal, stake management, and earnings visibility —
authenticated with the provider's identity key against `provider/api/v1` and
`node/admin/v1` ([REPO_LAYOUT.md, `dashboard/`](../architecture/REPO_LAYOUT.md)).

**Core user journeys.**

- *Onboard.* (1) Register provider identity (PQ key); (2) post stake (E22) —
  tier shown with the collateral-not-yield disclaimer text
  ([TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md)); (3) declare capacity and
  pricing preferences (E18); (4) submit geo self-attestation (E19) — the
  surface states plainly that the listing will display
  `provider-declared` until verifiers corroborate it.
- *Operate.* (1) View aggregate session counters (E20): bytes, sessions,
  errors — no user-identifiable rows; (2) monitor attestation expiry and
  renew (E19); (3) track earnings per settlement batch (E21) with the 85%
  provider share and external-fee basis visible; (4) manage stake (E22/E23)
  with the blocked-unbond-during-dispute rule surfaced before the action.
- *Respond.* Handle disputes (E24): evidence deadlines, record-counter
  submission, outcome history.

**Data requirements.** E5, E8, E17–E24, E27 (batch drill-down), E42.

**Surface-specific rules.** Real-data only; stake-tier copy must never imply
traffic entitlement or yield (staking "secures service quality, not traffic");
slashed-stake destination (Security & Insurance Reserve) shown where relevant;
aggregate-only observability enforced at the API layer — the dashboard cannot
request what does not exist.

## 5. Public explorer

**Purpose.** Read-only public transparency: provider listings, reputation
records, settlement batches (aggregate numbers), slashing history, governance
state — everything verifiable against chain data, recomputable by third
parties ([ARCHITECTURE.md §3.19](../architecture/ARCHITECTURE.md)).

**Core user journeys.**

- *Inspect a provider.* (1) Search provider (E25); (2) view stake tier,
  reputation record + algorithm version (E26/E7), slashing history if any
  (E29), geo attestation labels (E5); (3) download the signed record for
  offline verification.
- *Audit settlement.* (1) Browse batches (E27) with G/X/N and the 85/7/3/3/2
  split per [ECONOMICS.md §1](../tokenomics/ECONOMICS.md); (2) open a batch
  (E28): commitment digests, replayability statement; (3) compare against an
  independent node's recomputation.
- *Monitor the network.* Aggregates via E30 (nodes by region, session counts,
  volume envelopes) — counters only, never user-derived series.

**Data requirements.** E3, E5, E7, E8, E25–E30, E35/E36 (governance
transparency views reuse the same read models).

**Surface-specific rules.** **No privileged credentials, by construction**
(config audit in CI, SC-20); a third-party recomputation script runs against
these public endpoints in CI — if the script cannot reproduce a rendered
value, the build fails; real-data rule with the strongest form: the explorer
is the program's public evidence surface, so any gap between rendered data
and chain state is a release-blocking defect.

## 6. Governance portal

**Purpose.** Token-holder governance over protocol parameters: proposal →
discussion → vote → timelocked execution, with the authority scope strictly
limited to parameters and code versions
([ARCHITECTURE.md §3.17](../architecture/ARCHITECTURE.md)).

**Core user journeys.**

- *Follow governance.* (1) Browse proposals by state (E31); (2) open a
  proposal (E32): text, published impact analysis, current tallies, timelock
  countdown; (3) view the adjustable-parameter catalogue (E36) with the
  non-adjustable invariants (21M supply, 8.4M pool cap) rendered as
  immutable, with the source links to
  [TOKENOMICS.md §7](../tokenomics/TOKENOMICS.md).
- *Propose & vote.* (1) Draft proposal with mandatory pre-published impact
  analysis (E33); (2) vote (E34) with wallet-key signing; (3) track execution
  through the timelock, including the cancel window; (4) during any timelock,
  see a prominent "pending parameter change" notice that links to exit
  guidance (close channels, exit stake) — the react-before-execution right
  from [TOKENOMICS.md §6](../tokenomics/TOKENOMICS.md).
- *Emergency actions (view-only).* Paused-mechanism states (e.g. reward
  claiming paused) render with the fail-closed explanation: emergency
  actions can stop mechanisms, never mint beyond caps or move funds to
  private parties.

**Data requirements.** E31–E36, E42; settlement-batch views (E27/E28) when a
proposal concerns revenue splits.

**Surface-specific rules.** The portal is a convenience view: **on-chain
voting remains possible without it** (a governance-frontend outage never
invalidates voting — tested in M8); voting power and quorum math render with
their on-chain sources; no proposal text may be edited after submission
(append-only discussion).

## 7. Docs portal

**Purpose.** The public documentation hub: protocol specifications
(STVP + companions), test-vector distribution, SDK references, runbooks, and
the honesty-critical program status pages ([ARCHITECTURE.md §3.20](../architecture/ARCHITECTURE.md)).

**Core user journeys.**

- *Read specs.* (1) Browse versioned specs (E37); (2) read STVP v1 with
  inline constants linking to the normative table; (3) fetch the exact vector
  corpus for a version by content hash (E38) — content-addressed so tooling
  cannot silently drift.
- *Integrate via SDK.* (1) Read `@starsvpn/sdk` references pinned to
  interface versions; (2) copy examples that declare their pinned versions;
  (3) verify a downloaded artifact against published checksums.
- *Track status.* A prominent program-status page states the current
  milestone and what does **not** exist (no mainnet, no token unless M10 is
  authorized) — kept in lockstep with [README.md](../../README.md) status
  language.

**Data requirements.** E37, E38 (static-hostable mirrors; spec distribution
is mirrored so no single bulletin board is a dependency).

**Surface-specific rules.** Mirrors are first-class; every page carries its
spec version and change date; docs never outclaim the specs they publish (the
open-issues sections of the specs are reproduced, not summarized away).

## 8. Admin surface

**Purpose.** The operator/admin module of the dashboard for security
monitoring and coordinated response: node health attestations, signed
advisory publication, aggregate anomaly review — the narrowest-privileged
surface in the ecosystem.

**Core user journeys.**

- *Health review.* (1) List nodes with pass/fail attestation state (E39);
  (2) drill into a node's attestation history; (3) stage a delisting action
  (which is automatic-and-reversible policy, not a manual kill switch).
- *Advisory publication.* (1) Draft a security advisory; (2) sign and
  publish (E40); (3) verify mirror distribution.
- *Anomaly triage.* (1) Review aggregate anomaly signals (E41): traffic
  volume envelopes, error rates, attestation failures; (2) trigger the
  staged-investigation process; (3) verify that no view exposes user
  activity — the anomaly views are counters and pass/fail states only
  ([ARCHITECTURE.md §3.18](../architecture/ARCHITECTURE.md)).

**Data requirements.** E39–E41, E42.

**Surface-specific rules.** Admin keys must be PQ (§2.5); every admin action
is attributable (signed) and logged; the surface holds no session-unwrapping
capability and no user-traffic access by design — its own views prove the
point (there is no screen that could show a user's traffic, because the API
cannot serve one).

## 9. Country / city / node selection UX and price display

This journey is the marketplace's core loop and gets first-class treatment:

1. **Country-first browse.** The entry control is a country list with
   per-country node counts and honest coverage: a country renders only if
   attestation-backed nodes exist there (no "coming soon" phantom rows);
   counts link to the queries that produced them.
2. **City drill-down with granularity honesty.** Cities appear only where a
   labeled geo source supports city granularity (§2.2): `asn-derived` results
   render at region level with the label visible — the UI never presents an
   `asn-derived` country-level record as a city.
3. **Node list with compare.** Each row shows: geo label chip, security
   profiles offered (chips per §2.3), reputation (versioned, with trend),
   live capacity indicator, IPv6 support, and the three price figures.
4. **Price display — three forms, one quote.** Following
   [ECONOMICS.md §2](../tokenomics/ECONOMICS.md): **per-GB** (metered),
   **per-hour** (time-based), and **package** (fixed bundle), each rendered
   with its exact terms; the marketplace never computes a blended
   "effective price" client-side — it displays the quote (E9) with its inputs
   hash and expiry, so any two users see identical terms for identical quotes.
5. **Max-charge-before-connect guarantee.** Before any connect action, a
   dedicated confirmation screen shows: the escrow amount being locked (the
   hard ceiling — "the protocol can never charge you more than this"), the
   chosen per-unit pricing, the session cap, and the refund rule for unused
   balance ([ECONOMICS.md §2](../tokenomics/ECONOMICS.md) — escrow is the
   ceiling; settlement exceeding it is invalid). This screen is required on
   every purchase flow including re-purchases; it names the signed session
   terms that bind both parties.
6. **In-session spend visibility.** During the session, a persistent strip
   shows spend vs. cap (E13/E15) with a warning at a user-configurable
   threshold; reaching the cap ends the session cleanly (funds exhausted),
   never silently continues on credit.
7. **Fallback honesty.** If live discovery is degraded, the selection UI
   says so and serves the signed snapshot (E4) with its signature date —
   browse continues, purchase correctly degrades.

Selection state (country → city → node → offer) is URL-addressable so
journeys are shareable and testable; every step of the journey is reachable
by keyboard alone, and the confirmation screen's primary action is an
explicit, non-pre-focused button (no accidental connects).

---

## 10. Implementation notes (for the Milestone 7–8 builders)

- One shared design system package; the six surfaces import it — visual
  consistency for security chips and geo labels is a correctness property,
  not a preference.
- One SDK (`@starsvpn/sdk`) pins E1–E42 with generated clients from the
  frozen interface definitions; drift between spec and client fails CI.
- WebSocket (E15) events carry the same schema versioning as the HTTP API;
  clients must tolerate event loss by re-fetching E13/E14 on reconnect.
- Test strategy: contract tests against E1–E42 fixtures in CI (fixtures are
  test-only, never shipped), UI-conformance tests asserting §2.2 label
  presence and §2.3 chip semantics per screen, accessibility checks in the
  pipeline, and the explorer recomputation script (§5) as a release gate.

*This specification is v0.1 and will be revised against interface-freeze
feedback; surfaces ship only per the roadmap gates in
[ROADMAP.md](../../ROADMAP.md), Definition of Done included.*
