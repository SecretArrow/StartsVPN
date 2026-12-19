# STV Node Discovery Specification

**Status:** v0.1-draft — design documentation for software that does not exist yet. Nothing in this document is deployed, running, or authorized for mainnet. **Date:** 2026-12-19.
**Document:** `docs/protocol/DISCOVERY_SPEC.md`
**Plane:** Control plane ([ARCHITECTURE.md §2.2](../architecture/ARCHITECTURE.md), subsystem 3.5 "Node discovery").
**Companion specs:** [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md) (manifest is the identity floor, §3.4/§7.3), [THREAT_MODEL.md](../security/THREAT_MODEL.md) (TS-02 registry poisoning, TP-04 Sybil, TQ-07 key rotation), [EXPLORER_MARKETPLACE_SPEC.md](../web/EXPLORER_MARKETPLACE_SPEC.md) (query API E1–E8), [REPUTATION_SPEC.md](REPUTATION_SPEC.md), [STAKING_SPEC.md](STAKING_SPEC.md).

> **Draft notice.** Every constant below (TTLs, record versions, rate limits, drill
> cadences) is a normative proposal open to review before v1.0. All values are
> initial engineering choices carrying one-line rationale, consistent with the
> program's status rule: design documentation, not deployed software.

---

## 1. Overview and design goals

Node discovery lets clients and providers find each other without any
single company-operated dependency. It publishes **provider-declared, signed
node records** through **three independent sources** — an on-chain registry,
a DHT/gossip overlay, and signed bootstrap snapshot files — and defines
deterministic resolution rules for when the sources disagree.

Design goals, in priority order:

1. **No single operator dependency.** Any one of the three sources suffices to
   bootstrap ([ARCHITECTURE.md §6.4](../architecture/ARCHITECTURE.md)); the
   testnet's kill-one-source drills are an acceptance criterion, not a
   best-effort test (§3.2).
2. **Signed, versioned, freshness-bounded data.** Clients refuse unsigned or
   beyond-TTL data (boundary B5, [THREAT_MODEL.md §3](../security/THREAT_MODEL.md)).
3. **Honest geo labeling.** Locations are never fabricated; verification level
   is displayed, never inferred client-side
   ([EXPLORER_MARKETPLACE_SPEC.md §2.2](../web/EXPLORER_MARKETPLACE_SPEC.md)).
4. **Sybil-resistant identity.** Registration is stake-gated and
   identity-keyed; a node record costs real collateral
   ([STAKING_SPEC.md §3](STAKING_SPEC.md)).
5. **Fail-closed, never best-effort.** Ambiguous or unverifiable records
   render the node `Unverified`, mirroring the transport rule
   (TRANSPORT_SPEC §1.1.4).

## 2. Node registry model

### 2.1 Node record (`NODE_RECORD` v1)

A node record is **provider-declared**: everything except the signature and
the registry's counters is asserted by the operator. Fields:

| Field | Type | Notes |
|---|---|---|
| `record_version` | u16 | Format version; v1 = `0x0001`. Unknown versions fail closed. |
| `node_id` | 32 B | SHA-512/256 of the ML-DSA-65 identity public key (stable handle) |
| `identity_key` | ML-DSA-65 pubkey | The node's identity key ([THREAT_MODEL.md §5.3](../security/THREAT_MODEL.md)); same key that signs STVP handshakes and accounting records |
| `record_seq` | u64 | Monotonic per node; a record with `record_seq` ≤ last accepted is stale |
| `endpoints` | list ≤ 4 | Each: `proto` (u8: 0x01 UDP, 0x02 TCP-fallback), `addr` (host:port, IPv4/IPv6) |
| `hop_roles` | u8 bitmask | 0x01 entry, 0x02 middle, 0x04 exit |
| `declared_location` | struct | `country_code` (ISO 3166-1 alpha-2), optional `region`, optional `city`, plus `geo_source` label (§5) |
| `capacity` | struct | `max_sessions` (u32), `advertised_mbit` (u32) — a **declaration**, capped by stake tier ([STAKING_SPEC.md §2](STAKING_SPEC.md)) |
| `price_card_ref` | 32 B | SHA-512/256 of the current price card blob (dual-denomination format per [SETTLEMENT_SPEC.md §6](SETTLEMENT_SPEC.md)) |
| `attestation_refs` | list ≤ 8 | Content hashes of geo attestation records (`geo/attest/v1`) |
| `pq_profiles` | u8 bitmask | Offered STVP profiles; subset of the manifest's list for this node |
| `declared_ts` | u64 | Unix seconds of declaration (operator clock) |
| `expires_ts` | u64 | `declared_ts + RECORD_TTL` |

Serialization is canonical (big-endian, no optional fields except explicit
lengths), matching the transport wire conventions (TRANSPORT_SPEC §1.4).

**Signature.** The provider signs
`SHA-512("STV-DISC-v1" ‖ canonical(record without sig))` with its ML-DSA-65
identity key. A record is invalid if the signature fails, `expires_ts` is in
the past, or `record_seq` does not strictly exceed the node's last accepted
sequence. ML-DSA-65 is mandated because node records live in gossip caches
and on-chain where lifetimes are long ([THREAT_MODEL.md §5.4](../security/THREAT_MODEL.md):
no classical-only signatures on long-lived data); the PQ migration path is
transcript-visible suite identifiers (THREAT_MODEL §7).

### 2.2 Freshness and re-attestation

| Constant | Value | Rationale |
|---|---|---|
| `RECORD_TTL` | 24 h | Matches the manifest freshness window (TRANSPORT_SPEC §7.3) and the identity-key epoch scale (90 d, THREAT_MODEL §5.3); long enough to survive a day of source outage, short enough to bound stale-address exposure. |
| `RECORD_SOFT_TTL` | 6 h | After this, the record renders with a staleness warning in UIs before hard expiry. |
| `REATTTESTATION_JITTER` | ±1 h | Operators re-attest uniformly at 23 h ± jitter to avoid a thundering herd at TTL boundary. |

A record is re-attested (re-signed with `record_seq + 1`) at least every 24 h
by a live node. Clients hard-fail beyond TTL: an expired record is dropped,
not "used with a warning" — consistent with the TQ-07 rule that nodes
operating from stale caches fail closed rather than serve stale identity data.

### 2.3 Revocation

Two revocation surfaces, both on-chain:

- **Self-revocation:** the identity key (or its wallet controller) publishes a
  `REVOKE` transaction naming `node_id` and the revoked key. It takes effect
  immediately at the registry height; gossip peers prune within their sync
  interval.
- **Governance revocation** (slash-and-evict, [THREAT_MODEL.md TP-03](../security/THREAT_MODEL.md)):
  a proven identity compromise triggers deregistration plus slashing via the
  [STAKING_SPEC.md §4](STAKING_SPEC.md) path. Re-registration requires a fresh
  stake and a fresh identity key, so revocation cannot be cheaply sidestepped.

A client that observes a revocation marker newer than its last sync MUST drop
the cached record before its next lookup, even mid-TTL (THREAT_MODEL TQ-07).
The revocation-propagation window (bounded by cache sync, not TTL) is an
accepted, monitored residual risk.

## 3. Three independent sources

Per [ARCHITECTURE.md §3.5](../architecture/ARCHITECTURE.md), discovery data
reaches clients through three sources with different trust and failure
profiles. No source is authoritative by itself; all three publish the same
signed records, and a client accepts a record it can verify independently of
where it came from.

| # | Source | What it holds | Trust anchor | Failure mode |
|---|---|---|---|---|
| S1 | **On-chain registry** | Node records, revocation markers, stake-tier bindings (slashed/deregistered records fall out at registry height) | Chain consensus + ML-DSA-65 node signatures (PQ-only on-chain per THREAT_MODEL §5.4) | Chain unavailable → clients fall back to S2/S3 |
| S2 | **DHT/gossip overlay** | Live records flooded among nodes (Kademlia-style, 20-bit key space over `node_id`), plus liveness gossip | Node ML-DSA-65 signatures on every record; records are only relayed if independently verifiable | Partition, eclipse (§8.1) — bounded by S1/S3 |
| S3 | **Signed bootstrap snapshots** | Periodic (target: hourly) full or delta snapshots, SLH-DSA-signed at publication, ML-DSA-65-countersigned per node record, bundled with releases and mirrored | SLH-DSA release-signing ceremony ([THREAT_MODEL.md §5.1](../security/THREAT_MODEL.md)) | Stale mirror → freshness check fails, falls back |

The manifest concept in TRANSPORT_SPEC §3.4 ("SLH-DSA-signed, per-node
ML-DSA-65 countersigned") **is** the S3 snapshot plus pinned policy floors; this
spec treats the two as one artifact so the transport's `manifest_hash` field
(TRANSPORT_SPEC §3.3) binds sessions to a specific discovery snapshot height.

### 3.1 Resolution rules when sources disagree

Because all records are signed by the node itself, most disagreement is a
*staleness* or *poisoning* problem, not a validity problem. Deterministic
resolution, in order:

1. **Validity first.** Drop any record failing signature verification,
   `record_seq` monotonicity, or TTL, regardless of source. A valid record from
   one source and an invalid one from another resolves to the valid one — a
   compromised or buggy source cannot inject unverified data
   (THREAT_MODEL TS-02).
2. **Freshness wins.** Among valid records for the same `node_id`, the one
   with the highest `record_seq` (then highest `declared_ts`) wins. Since
   `record_seq` is signed by the node key, a poisoned source cannot fabricate a
   newer sequence without the key (that is TP-03, handled by revocation).
3. **Quorum.** If two sources present *different, both-valid* records with the
   same `record_seq` (an impossibility under canonical serialization — this
   means key misuse or a serialization fork), the client flags the node
   `Quarantined` (§7.3) and refuses to route until one source shows a strictly
   higher sequence. Two-of-three source agreement is required to un-quarantine.
4. **No source is trusted for content.** Content fields (endpoints, location,
   capacity) are always taken from the record the node itself signed; sources
   are transport mechanisms, not oracles.

These rules mean the client's dependency is the ML-DSA-65 key hierarchy, not
any operator: a lying source can at most suppress or stale-date records
(availability), never forge or silently substitute them (integrity).

### 3.2 Kill-one-source acceptance criteria

The following are **release-gate drills** for the discovery stack (scripted,
repeatable, required by [ROADMAP.md M3](../../ROADMAP.md) exit criteria):

- **AC-1:** a fresh client bootstraps and completes a node lookup with S2 and
  S3 disabled (S1 only), with S1 and S3 disabled (S2 only), and with S1 and S2
  disabled (S3 only). Each drill is run in CI against a 9-node dev topology
  ([ARCHITECTURE.md §5](../architecture/ARCHITECTURE.md)).
- **AC-2:** a snapshot signer outage for 48 h degrades clients to
  "last-known-good within TTL" and to hard-fail past TTL — verified by
  clock-shifted integration tests, never by serving expired data.
- **AC-3:** an injected forged snapshot (invalid SLH-DSA signature, or valid
  signature over records with broken ML-DSA-65 countersignatures) is refused
  byte-for-byte by every client implementation in the conformance matrix.
- **AC-4:** revocation markers propagate to a quarantined client's view within
  one registry sync interval (target ≤ 5 min), verified by fault injection.

## 4. Geo verification levels

Geographic claims are labeled with exactly one level, sourced from the
backend attestation record — **never inferred client-side**, never fabricated
(never-fabricate-locations rule,
[EXPLORER_MARKETPLACE_SPEC.md §2.2](../web/EXPLORER_MARKETPLACE_SPEC.md)):

| Level | Label | Basis | Display |
|---|---|---|---|
| G0 | `provider-declared` | Operator self-declaration only | Neutral chip; tooltip "Declared by the provider, not independently verified" |
| G1 | `ip-geolocated` | Network-geolocation lookup of the node's endpoint | Blue chip; verifier + lookup date shown |
| G2 | `asn-derived` | RIR/route data for the announced prefix | Blue chip; ASN shown; **region/country granularity only** — city never rendered from ASN data |
| G3 | `independently verified` | Corroborated by ≥ 2 independent verifier classes (e.g. G1 + G2 agree, or latency triangulation corroborates within tolerance) | Green chip; links to signed attestation records via `GET /v1/geo/attestations/{node_id}` |

Rules:

1. A record with no attestation refs renders "location unverified" — never a
   guessed value.
2. Stale attestations (past their own expiry) render visually distinct and
   sort lower in search results.
3. If G1 and G2 sources disagree, both are shown with their granularities;
   the surface does not silently pick one. Search filters never hide the
   discrepancy in the result row.
4. `declared_location` in the node record is always G0 unless a
   `geo/attest/v1` record says otherwise; the discovery layer copies the level,
   it does not compute it.
5. Attestation refresh cadence: G1/G2 records carry their own TTL (proposal:
   7 days), re-verified by the verifier service set; verifier outage degrades
   the level to stale-G1/G2 → G0 with visible staleness, matching
   [ARCHITECTURE.md §3.6](../architecture/ARCHITECTURE.md) (degrade honestly,
   do not eject).

## 5. Query API (`discovery/api/v1`)

The marketplace/explorer endpoints E1–E8
([EXPLORER_MARKETPLACE_SPEC.md §5](../web/EXPLORER_MARKETPLACE_SPEC.md)) are
the read surface of this spec; the discovery API serves them from the union of
sources with the §3.1 resolution rules applied:

| Endpoint | Purpose | Notes |
|---|---|---|
| `GET /v1/nodes?country=&city=&hop_role=&max_price=&min_reputation=&ipv6=&page=` | Search listings (E1) | Filters map to record fields; `min_reputation` filters on the **raw signed reputation record** ([REPUTATION_SPEC.md §6](REPUTATION_SPEC.md)), not a derived opinion |
| `GET /v1/nodes/{node_id}` | One listing (E2) | Identity, capacity, price card ref, geo level, attestation refs |
| `GET /v1/manifest` | Signed network manifest (E3) | = S3 snapshot at a height |
| `GET /v1/snapshots/nodes` | Signed snapshot fetch (E4) | Delta form: `since_height` parameter |
| `GET /v1/geo/attestations/{node_id}` | Geo records (E5) | Source labels + expiry, per §4 |
| `GET /v1/providers/{id}/offers` | Price offers (E6) | Resolves `price_card_ref` |
| `GET /v1/providers/{id}/reputation` | Signed reputation record (E7) | Versioned, replayable |
| `GET /v1/providers/{id}` | Public provider profile (E8) | Operator-since, stake tier, capacity |

Mechanics:

- **Pagination:** cursor-based (`page` in E1 is an opaque cursor token);
  page size default 50, max 200. Cursors embed the query hash so a client
  detects filter drift mid-pagination.
- **Caching:** responses carry the source snapshot height and
  `Cache-Control: max-age=300` (5 min) for listings; the manifest endpoint
  inherits the snapshot's own freshness window (24 h hard / 1 h soft,
  TRANSPORT_SPEC §7.3). Caches serve only within TTL; past TTL they return
  `410 StaleData` with the last-successful timestamp rather than stale bodies.
- **Negative answers:** a query with no results returns an **empty, signed**
  result set (not a 404): absence of nodes is a query outcome, and clients must
  distinguish "no such node" from "discovery down". A node lookup for an
  unknown/revoked `node_id` returns `404` with `reason: revoked` when a
  revocation marker exists, `reason: unknown` otherwise.
- **Write path (providers):** `PUT /v1/provider/me/listing` (E18) submits a
  new `NODE_RECORD`; the discovery stack verifies the ML-DSA-65 signature,
  `record_seq` monotonicity, stake-tier binding on `capacity` (enforced, not
  advisory), and TTL arithmetic before gossiping it. Invalid submissions are
  rejected `422` with a reason code — they are never partially applied.

## 6. Abuse handling

### 6.1 Sybil resistance

Node identities are **not free**: registration requires (a) a staked
bond at the Starter tier minimum (100 STV, [TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md))
and (b) a registered ML-DSA-65 identity key, giving every node a linear
identity cost (THREAT_MODEL TP-04). The discovery layer enforces:

- **Stake binding:** `capacity.max_sessions` and `advertised_mbit` are clamped
  to the stake tier's caps at submission (E18), so a 100 STV node cannot
  declare Enterprise capacity. Stake is collateral, **not** a traffic
  guarantee ([STAKING_SPEC.md §1](STAKING_SPEC.md)) — the clamp exists so
  declarations are backed by something slashable, not because stake buys rank.
- **Cluster heuristics:** records sharing a staking wallet, hosting ASN, or
  key-derivation cohort are tagged as an operator cluster; client path
  diversity rules (one operator cluster per circuit position) consume the tag.
  The heuristics are statistical, not perfect (THREAT_MODEL TP-04 residual).
- **Rate limits:** listing submissions are rate-limited per staking wallet
  (proposal: ≤ 5 records/min/wallet, ≤ 1 record per node per 60 s) and per
  source IP (≤ 20/min), mirroring the transport's pre-auth limits
  (TRANSPORT_SPEC §9.4). Exceeding limits drops silently.

### 6.2 Registry poisoning detection

Poisoning (THREAT_MODEL TS-02) manifests as **conflicting signed records**:
two different valid-ML-DSA-65 records for the same `node_id` with colliding
`record_seq` but different content. Detection and response:

1. Any peer that observes the collision gossips a `POISON_ALERT` (signed, by
   the observing node) containing both record digests.
2. Clients receiving an alert re-verify both records independently; if the
   collision is confirmed, the node is **quarantined** (below).
3. Collisions imply either a compromised identity key or a serialization
   fork; both route to the [STAKING_SPEC.md §4](STAKING_SPEC.md) evidence path
   and, if proven, to slash-and-evict.

### 6.3 Quarantine flow

`Quarantined` is a client-side and explorer-visible state, not a deletion:

1. Node record is pinned to last-known-good; new records from it are ignored
   pending resolution (§3.1 rule 3).
2. The node is excluded from path selection; established sessions are allowed
   to finish (their accounting is already escrow-bounded,
   [SETTLEMENT_SPEC.md §2](SETTLEMENT_SPEC.md)).
3. The quarantine clears when 2 of 3 sources agree on a strictly newer valid
   record, or on revocation (which is terminal).

### 6.4 Query-side abuse

Explorers and marketplace fronts apply query rate limits (proposal: ≤ 10
req/s per source address for anonymous queries, higher for authenticated
providers) and never reflect query parameters into signed responses; DHT
lookups enforce a per-peer message budget (proposal: 64 lookups/min) so a
query flood cannot exhaust gossip bandwidth (THREAT_MODEL TN-06).

## 7. Failure modes and fallback behavior

| Failure | Behavior |
|---|---|
| **Partition between sources** (e.g. DHT split, registry indexer lag) | Each source is verified independently; a client in a partitioned view keeps serving the records it can verify, and marks the view's snapshot height in the UI. Partitions heal by `record_seq` convergence — no fork choice is needed because the node's own key is the authority. |
| **Stale caches** | Hard-fail past TTL (never serve expired records); soft-staleness between `RECORD_SOFT_TTL` and `RECORD_TTL` renders visible staleness. The marketplace's "data unavailable" state ([EXPLORER_MARKETPLACE_SPEC.md §2.1](../web/EXPLORER_MARKETPLACE_SPEC.md)) with the last-successful timestamp is the required UX. |
| **Key rotation of registry signers** (SLH-DSA snapshot keys, ML-DSA-65 identity keys) | Identity keys rotate on 90-day epochs with overlap; the snapshot signer key rotates via ceremony with a dual-signing window (two consecutive snapshots signed by both old and new keys) so clients accept either during the window; after the window, only the new key. Nodes re-attest with `record_seq + 1` under the new identity key; a record signed by the old key after its revocation marker is rejected (§2.3). |
| **All three sources down simultaneously** | Client discovery is unavailable: existing sessions continue (they are transport-plane, not discovery-plane); new circuit builds fail with an explicit error. No bypass exists by design. |
| **Malicious mirror serving old snapshots** | Freshness window rejects them (AC-3); the client downgrades to S2/S1. |

### 7.1 What we do NOT solve (honest limits)

1. **Decentralized global consistency.** Discovery is eventually consistent;
   two clients may hold different but individually-valid views for up to one
   TTL. We do not attempt a global consensus on node state — the signed
   record's monotonic sequence is the convergence mechanism, and the residual
   (bounded staleness divergence between views) is accepted.
2. **Hosting-provider collusion.** A provider's hoster can observe that it
   runs a StarsVPN node; discovery cannot hide deployment fingerprints, and a
   colluding hoster + operator pair is out of scope
   ([THREAT_MODEL.md §1](../security/THREAT_MODEL.md) out-of-scope list).
3. **Sybil with sufficient resources.** Stake makes identities linearly
   expensive, not impossible (THREAT_MODEL TP-04 residual; economics in
   [STAKING_SPEC.md §7](STAKING_SPEC.md)).
4. **Geo-truth.** Even G3 verification proves network location, not physical
   location; a VPN-fronted node can pass G1. We label the evidence we have and
   claim nothing more.

## 8. Security analysis summary

- **Integrity:** every record is ML-DSA-65-signed by the node identity; every
  snapshot is SLH-DSA-signed; on-chain data is PQ-only (THREAT_MODEL §5.4). A
  source compromise degrades availability, not authenticity (TS-02 residual:
  a quorum compromise can produce validly-signed malicious data — mitigated
  by multi-source diversity and visible heights, not eliminated).
- **Replay:** `record_seq` monotonicity + TTL + revocation markers replay
  protection, matching TQ-04 discipline: an old record replayed resolves to a
  no-op.
- **Privacy:** discovery traffic leaks that a client is looking for nodes
  (unavoidable; it is pre-session control traffic). Queries contain no user
  identifiers; DHT lookups use per-request derivation, not wallet addresses
  (THREAT_MODEL TN-07).

## 9. Conformance and constants summary

| Constant | Value | Where |
|---|---|---|
| `RECORD_TTL` | 24 h | §2.2 |
| `RECORD_SOFT_TTL` | 6 h | §2.2 |
| Snapshot publication cadence | 1 h (target) | §3 S3 |
| Attestation TTL (G1/G2) | 7 days | §4 |
| Cache max-age (listings) | 300 s | §5 |
| Rate limits (listing writes) | 5/min/wallet, 1/min/node | §6.1 |
| Rate limits (queries) | 10/s anonymous | §6.4 |
| Quarantine un-quorum | 2 of 3 sources | §6.3 |
| Pagination | 50 default, 200 max | §5 |

Conformance: two independent implementations must agree byte-for-byte on
record canonicalization, signature coverage, and resolution outcomes for a
shared test corpus (including a poisoning corpus per AC-3), per the general
test-vector discipline (TRANSPORT_SPEC §7.9, TEST_VECTORS_PLAN.md).

---

*Companion documents: [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md) (price cards,
escrow-bounded sessions), [STAKING_SPEC.md](STAKING_SPEC.md) (identity cost,
tier caps), [REPUTATION_SPEC.md](REPUTATION_SPEC.md) (reputation feeds
consumed by queries). This document is v0.1-draft; the software it describes
does not exist.*
