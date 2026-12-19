# STV Node Visibility Matrix (NODE_VISIBILITY_MATRIX)

**Status:** v0.1-draft / 2026-12-19 / design documentation — not deployed software / synthesizes `docs/protocol/ONION_SPEC.md` §6 (per-node visibility contract) + `docs/protocol/IDENTITY_AUTH_SPEC.md` §6 (linkage audit table).

Companions: `docs/security/THREAT_MODEL.md` (AD1–AD8, register TN/TQ/TP/TB), `docs/protocol/SETTLEMENT_SPEC.md`, `docs/protocol/DNS_PRIVACY_SPEC.md`, `docs/protocol/STAKING_SPEC.md` (S-1..S-7), `docs/qa/ANONYMITY_TEST_PROGRAM.md` (forthcoming — the verification authority for every hook named here).

---

## 1. Purpose

This is the one-page answer to "what does each party learn about me when I use STV?" It restates in one cross-cutting view what the specs commit to separately: per-node visibility tables (ONION_SPEC §6), the identifier linkage audit (IDENTITY_AUTH_SPEC §6), DNS resolver modes (DNS_PRIVACY_SPEC §3), and settlement exposure (SETTLEMENT_SPEC §5.3, §9). It is honest and verifiable, never absolute: each "must not" names its enforcement mechanism and test hook, and inherent leaks (source IP at entry, destination at exit, payment timing on chain) are stated, not papered over.

Cell values: **sees (what exactly)** — legitimately received in role; **partial (name what)** — degraded/indirect form; **must not (by design)** — never transmitted, enforced as named below; — means not applicable. Position caveat: a relay can often infer its own position (first hop sees a direct client connection; last hop sees plaintext egress) — an accepted property (ONION_SPEC §6) that does not by itself reveal endpoints.

## 2. THE MATRIX

| Information category | Client itself | ISP / local net (AD2) | Entry node (h₁) | Middle node | Exit node (hₙ) | Other relays on route | Discovery service | Provider accounting | Marketplace | Chain / settlement observer | Destination (AD8) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| Client IP (transport address) | sees (own) | sees (client↔entry leg source) | sees (its leg) | must not (by design) | must not (by design) | must not (by design) | sees (node addresses only) | must not (by design) | must not (by design) | must not (by design) | sees (exit egress IP only) |
| Wallet address (L1) | sees (own) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (except dispute escalation) | sees (staking, marketplace events) | sees (public chain data) | must not (by design) |
| Per-session funding address | sees (derived per session) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees at funding/dispute only | sees (escrow events) | sees (escrow lock, funding tx) | must not (by design) |
| Escrow record | sees (own) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (amounts, leaf, epoch) | sees (aggregate escrow events) | sees (lock, amounts, timing, provider linkage) | must not (by design) |
| Session token (secret) | sees (device-only, ≤ 24 h) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) | must not (never transmitted) |
| STVP session_id (per hop) | sees (all its sessions) | sees (entry-leg id) | sees (own hop id) | sees (own hop id) | sees (own hop id) | sees (own id only) | must not (by design) | sees (voucher session_id) | must not (by design) | partial (batch digest, not per-user) | must not (by design) |
| route_id (circuit handle) | sees (own circuits) | sees (entry-leg control frames) | sees (inside own layer) | sees (inside own layer) | sees (inside own layer) | sees (inside own layer) | must not (by design) | sees (voucher field) | must not (by design) | partial (batch commitments) | must not (by design) |
| Per-hop epoch keys | sees (keys of legs it initiates) | must not (by design) | sees (its leg, both directions) | sees (its leg) | sees (its leg) | sees (own leg only) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) |
| Receipt commitment C / spend_pk | sees (own credentials) | must not (inside epoch-0 AEAD) | sees (phase A presentation) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (once; consumed-C set) | must not (by design) | sees (leaf ℓ at lock; C, spend_pk at settle) | must not (by design) |
| Auth transcript (nonce, σ) | sees (own) | must not (encrypted channel) | sees (its session's) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | partial (counters only) | must not (by design) | must not (by design) | must not (by design) |
| Destinations / browsing content | sees (own) | must not (by design) | must not (by design) | must not (by design) | sees (by role — egress point) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (own traffic; exit IP as peer) |
| DNS query names | sees (own queries) | must not (TUN-captured, TN-04) | must not (encrypted in tunnel) | must not (by design) | sees in Mode A; not in B/C | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | partial (if upstream resolver) |
| SNI | sees (own TLS) | must not (by design) | must not (by design) | must not (by design) | sees (unless ECH) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (terminates TLS) |
| Traffic volume / timing | sees (own counters) | sees (client↔entry leg) | sees (its leg) | sees (its leg) | sees (egress) | sees (own leg) | must not (not on data plane) | sees (aggregate byte/duration counters) | must not (by design) | partial (tx timing) | sees (its flow) |
| Voucher / billing records | sees (own vouchers) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (bytes, duration, amount, session_id, route_id) | must not (by design) | sees (batch totals: G/X/N, per-session count) | must not (by design) |
| Node identity keys (L0) | sees (verified registry copies) | sees (public records) | sees (own; adjacent hops) | sees (own; adjacent hops) | sees (own; adjacent hops) | sees (own; adjacent only) | sees (publishes them) | sees (own; counterparty keys) | sees (public registry, stake) | sees (registry roots, revocations) | sees (exit address, not key) |
| Marketplace activity (node-side) | sees (own choices) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | must not (by design) | sees (registry, reputation) | sees (own node's events) | sees (all staking/reputation) | sees (staking, slashing, batches) | must not (by design) |

Row semantics inherit from the linkage audit table (IDENTITY_AUTH_SPEC §6), which stays normative: any new identifier must gain a row there before merge. This matrix is the cross-party restatement, not a replacement.

## 3. Per-observer narrative

Verification hooks (ANON-T1..T6, ONION_SPEC §12; LEAK-DNS-1..7, DNS_PRIVACY_SPEC §8; TA-C1..C6, TRAFFIC_ANALYSIS_SPEC §7) all live in `docs/qa/ANONYMITY_TEST_PROGRAM.md` (forthcoming).

**Client itself.** Holds the union of all user-side secrets: wallet (L1), per-session funding addresses, session token (memory-only, ≤ 24 h, zeroized), receipt material, and the leg keys of every nested STVP session it initiates. No other party holds this union — which is why a compromised endpoint (AD5, THREAT_MODEL TE-01) defeats everything and is explicitly not mitigable by STV. No test hook applies; the boundary is the device.

**ISP / local network (AD2).** Learns: the client talks to one entry node, with bytes, timing and handshake shape visible on that leg (volume/timing is visible-by-design here). Must not receive: DNS names — all DNS is TUN-captured and fail-closed (TN-04; `LEAK-DNS-1`..`-5`, `-7`); browsing content (PQ-AEAD); wallet or account fields; and the receipt commitment C, which is presented only inside the established epoch-0 channel because an on-path ISP seeing C could join it to the on-chain leaf's escrow (IDENTITY_AUTH_SPEC §5).

**Entry node (h₁).** Learns: client transport address, its leg's bytes/timing, its own session keys, the h₂ address token, and in phase A the receipt presentation (C, spend_pk, σ) — strictly less than the settlement plane already publishes. Must not receive: wallet/account identity (anonymous `accounting_prefs`, STVP §3.2), any h₃+ address or destination (next-hop rides only inside its AEAD layer, STVP §5.3), DNS names, content. Verified by ANON-T1 (entry asserts zero knowledge of h₃/destination) and ANON-T2 (no wallet/account field on the entry leg).

**Middle node (h₂..hₙ₋₁).** Learns: adjacent hop address tokens, its leg's byte count and timing, its own session_id, leg keys, and the route_id inside its own layer. Must not receive: client IP, client identity, final destination, exit-side plaintext, or any layer's content but its own — a middle strips exactly one layer (STVP §5.1). Verified by ANON-T3 (memory dump + capture show no endpoint addresses) and ANON-T4 (telemetry hash-chain consistency).

**Exit node (hₙ).** Learns: previous hop address, destination, egress plaintext (by role), egress volume/timing, and DNS names in Mode A — the default; Mode B/C blind the exit to names at the cost of trusting an unstaked third party (`LEAK-DNS-6` checks the blinding). Must not receive: original client IP (it lives on a different STVP session with different keys), user identity, entry identity, route composition, wallet; accounting carries byte totals only (TRANSPORT_SPEC §6). Verified by ANON-T5 and ANON-T6 (no client-IP-bearing field; no route-composition data in exit accounting).

**Other relays on route.** A relay sees adjacent hops only; no relay learns non-adjacent hops, and middle positions are position-private (a middle cannot tell "h₂ of 3" from "h₂ of 4" beyond its own `CIRCUIT_ROLE` index, STVP §5.2). Per-leg session_ids are distinct 128-bit CSPRNG values (TRANSPORT_SPEC §3.3), so relay-side views do not join.

**Discovery service.** Publishes signed node records, handshake suites, revocation markers, geo levels — L0 node identity is public by design so it can be verified (B2). It holds no user-plane data: no client IPs, sessions, or browsing; data is gossip-distributed, signed, and fails closed beyond TTL (TS-02, B5).

**Provider accounting.** Holds voucher-chain fields only — bytes, duration, amount, session_id, route_id, price card (SETTLEMENT_SPEC §3.1) — plus dual-signed counters (TRANSPORT_SPEC §6). No payload data exists in settlement records, so abuse response cannot become a logging backdoor (TP-05). No-logs-by-design is architecture + attestation + stake, not a proof (TP-01 residual): demonstrated logging is S-6 (100% slash + permanent deregistration).

**Marketplace.** Sees staking, reputation and provider-level events tied to node identities, plus the wallet's own marketplace actions — the one place L1 is public. It never sees session traffic; that is the central prohibition (L1 must never join the data plane, IDENTITY_AUTH_SPEC §1).

**Blockchain / settlement observer.** Sees escrow locks, per-session funding addresses, batch attestations (batch_id, provider_id, windows, per-session count, G/X/N, bucket amounts — SETTLEMENT_SPEC §5.3), staking/slashing events, and payment timing and frequency. This is public and not solvable (TB-05, SETTLEMENT_SPEC §9): derived funding addresses break direct address linkage, nothing more. The observer learns a payment happened and its size — never what it carried.

**Destination (AD8).** Sees the exit's egress IP, its own traffic, the SNI/TLS it terminates, and flow volume/timing. Must not receive: client IP or any STV identifier. Active probing of exits is an accepted surface (TP-05); the attribution target is the exit, not the user.

## 4. Collusion deltas

Collusion does not break new cryptography; it pools partial views. The honest statement: technical protections collapse to economics — stake, diversity rules, and slashing (STAKING_SPEC §4, S-1..S-7) make collusion expensive, not impossible. THREAT_MODEL TP-06 treats collusion as its own register entry precisely because the economics differ from single-party attacks.

**Entry + exit (TP-06, TN-01).** Delta: the two inherently observable ends join. The pair correlates the client IP (entry's row) with destination and egress metadata (exit's row) via timing/size correlation — "full linkability" for the targeted user, severe per the register. What does not change: no content beyond the exit's role view, no wallet (funding stays a per-session derived address), no other sessions, no cross-session identifier (route_id and session_id rotate — ONION_SPEC §7). The middle hop still stands: the pair must correlate through an independent node's timing behavior, adding cost and noise. Diversity rules (distinct operator, ASN, hosting signature, staking cohort per position — TP-04/TP-06) make the pairing costly; demonstrated colluding cohorts are S-7 (25% each + farm eviction), demonstrated logging is S-6 (100% + deregistration). Residual accepted: correlation remains possible for a determined pair; TA-C1 measures classifier accuracy, not prevention.

**Provider + marketplace/governance (AD3+AD7, TB-02/TB-03).** Delta: public marketplace rows (wallet L1 events, staking, batch attestations) join with a colluding provider's leg metadata (bytes/timing, and in Mode A its DNS log). This adds no endpoint visibility — the marketplace has no destination or client-IP rows — but it can bias registry placement or reputation toward attacker-influenced nodes (TS-02 survivorship) and link a user's payment pattern to a provider's service record when the same provider sees both. Governance capture needs a large, slow, visible stake acquisition: timelocks plus supermajority make flash-loan capture infeasible (TB-03), and economic Sybil resistance is explicitly probabilistic — "an attacker with resources exceeding total honest stake can win any stake-based game by definition" (TB-02 residual). What does not change: the data plane never carries L1, so marketplace collusion cannot read traffic, only bias who carries it.

**All hops on a route (ONION_SPEC §11.3).** Delta: the composite is the full route — entry contributes the client address, each middle its adjacent links and leg metadata, the exit the destination, and timing links the ends. Layering no longer hides anything between the colluding set. What does not change: even full-route collusion recovers no wallet (funding stays per-session derived; L1 never signs admission), no other sessions (fresh receipts, keys, ids), and no content the route never carried. The defense is economic and statistical: diversity rules make a farm occupying two-plus positions low-probability, cohort signatures (same staking wallet, same hosting, correlated behavior) are themselves observable and trigger S-7 cohort slashing, and stake is linearly expensive per fake node (STAKING_SPEC §7). Honest bottom line: expensive, not impossible.

## 5. Design-goals disclaimer

Every cell above is a **protocol-design goal verified by testing, not an automatic guarantee of onion routing** (ONION_SPEC §6). Layering removes a node's cryptographic access to other layers; it does not prevent implementation bugs, side channels, or a malicious node inferring from timing and volume what it cannot decrypt. Before any release claim, the hooks named here must pass against the implemented protocol in `docs/qa/ANONYMITY_TEST_PROGRAM.md`: ANON-T1..T6 (per-node visibility), LEAK-DNS-1..7 (DNS fail-closed and mode isolation), TA-C1..C6 (correlation, fingerprinting, volume/timing leakage — reported as adversary cost, never one number). "No leaks" is false in general; the correct scoped form is "by design, X; verified only by the test program." Two implementations that disagree on a requirement are not conformant.

## 6. Public-by-design vs private-by-design

**Public by design (node records + chain events):**

- Node identity keys, `NODE_RECORD`s, handshake suites, geo levels, revocation markers (L0; DISCOVERY_SPEC §2).
- Staking, slashing, reputation, and registry governance events (node-side marketplace activity).
- Escrow locks, per-session funding addresses, receipt leaves, settlement batches with G/X/N and per-session counts (SETTLEMENT_SPEC §5.3).
- Everything a chain observer can read: amounts, timing, frequency, provider linkage (TB-05 — minimized, not hidden).

**Private by design (everything about user activity):**

- Browsing content and destinations, from every party except the exit's role-view and the destination itself.
- DNS query names — from the ISP (fail-closed TUN capture) and, in Modes B/C, from the exit.
- Client IP, from every party except the ISP and the current entry.
- Wallet-to-session linkage: per-session derived funding addresses, receipt-scoped credentials, never-transmitted session tokens, L1 never signing admission.
- Cross-session linkage: rotating route_id and per-hop session_ids, fresh receipts and spend keys, one-time auth transcripts.

The split is the honest architecture: provider identity is public *so it can be verified* (B2); user activity is private *because nothing linking the two is ever constructed*.
