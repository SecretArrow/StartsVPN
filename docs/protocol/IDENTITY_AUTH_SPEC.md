# STV Privacy-Preserving Identity & Authentication Specification

**Status:** v0.1-draft — design documentation, not deployed software. **Date:** 2026-12-19.
**Document:** `docs/protocol/IDENTITY_AUTH_SPEC.md`
**Plane:** Client authentication at boundary B2 and its bridge to settlement plane B6 ([THREAT_MODEL.md §3](../security/THREAT_MODEL.md)).
**Companion specs:** [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md), [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md), [DISCOVERY_SPEC.md](DISCOVERY_SPEC.md), [STAKING_SPEC.md](STAKING_SPEC.md), [ECONOMICS.md](../tokenomics/ECONOMICS.md), [THREAT_MODEL.md](../security/THREAT_MODEL.md).

> **Draft notice.** New constants here are proposals; TRANSPORT_SPEC constants are quoted, not redefined. `ONION_SPEC.md` and `ZK_SPEC.md` have since been authored: route identifiers cite [ONION_SPEC.md §7](ONION_SPEC.md) as the normative source (TRANSPORT_SPEC §5.2 remains the wire-layer definition), and the ZK composition point (§2) resolves to [ZK_SPEC.md](ZK_SPEC.md) use case U1 (phase C).

**Central prohibition.** No identifier may become a universal join key across wallet ↔ device ↔ sessions ↔ selected nodes ↔ exit IPs ↔ browsing ↔ marketplace activity. Every credential below is scoped to one layer and one lifetime; the linkage audit table (§6) is the review gate, and the CI serialization checklist ([ARCHITECTURE.md §2.4](../architecture/ARCHITECTURE.md)) rejects any field that crosses the stated scopes.

---

## 1. Identity model — three layers

**L0 — node identity (public by design).** One ML-DSA-65 long-term key per node, published in its signed `NODE_RECORD` (`identity_key`, `node_id = SHA-512/256(pk)`, [DISCOVERY_SPEC.md §2.1](DISCOVERY_SPEC.md)), rotated on 90-day epochs with on-chain revocation markers ([DISCOVERY_SPEC.md §2.3](DISCOVERY_SPEC.md); THREAT_MODEL §5.3). L0 keys sign STVP handshakes, accounting records, and voucher counter-signatures. Hiding provider identity is not a goal; verifying it is (B2).

**L1 — account identity (wallet; never on the data plane).** The wallet is used only for marketplace events, staking/slashing ([STAKING_SPEC.md](STAKING_SPEC.md)), and settlement-lifecycle events: escrow funding and dispute filing. Wallet exposure to a provider is "absolutely necessary" only for **dispute escalation**, via the settlement dispute path ([SETTLEMENT_SPEC.md §8](SETTLEMENT_SPEC.md)); escrow funding shows on-chain only as the per-session derived funding address (THREAT_MODEL TN-07). L1 keys never sign session admission and appear in no L2 credential; no L2 value derives from any L1 key.

**L2 — session identity (short-lived, receipt-derived).** At escrow lock the client draws two OS-CSPRNG values (TRANSPORT_SPEC §1.4): a 256-bit `receipt_secret r` and a 128-bit `session_nonce`. Then:

```
receipt_commitment C  = SHA-512/256("STV-receipt-commit-v1" ‖ escrow_id ‖ r)
receipt_leaf       ℓ  = SHA-512/256("STV-receipt-leaf-v1" ‖ C ‖ SHA-512/256("STV-spend-pk-v1" ‖ spend_pk))
session_token        = HKDF-SHA-512(salt = session_nonce, IKM = r,
                                    info = "stv-session" ‖ C, L = 32)
spend_seed           = HKDF-Expand(session_token, "stv-spend-seed", 32)
(spend_sk, spend_pk) = ML-DSA-65.KeyGen(seed = spend_seed)     // FIPS 204
```

Derivation chain: `escrow_receipt → HKDF(label "stv-session", receipt_commitment, session_nonce) → session_token`. One-way (RFC 5869 / SP 800-56C): recovering `r` from `C` is a SHA-512/256 preimage inversion, and HKDF-Extract over secret salt and IKM is not invertible from its output — a provider seeing `C`, `spend_pk`, and all session traffic cannot compute `r`, the token, or anything wallet-related. `ℓ` registers on-chain in the lock transaction (proposal: one new escrow field, `receipt_leaf`). The session-spend key is the "user session-spend key" signing voucher `client_sig` fields (SETTLEMENT_SPEC §3.1); at settlement the contract recomputes `ℓ` from the revealed `(C, spend_pk)`.

**Design delta, flagged for review:** THREAT_MODEL TQ-05 calls accounting signing "a separate derivation from the wallet spend key"; this spec derives it from the receipt secret instead, bounding a leaked signing context to the escrow's remaining ceiling and the token TTL.

## 2. Credential lifecycle

**Issuance — self-issued at escrow lock** (payment-flow step 2, [ECONOMICS.md §2](../tokenomics/ECONOMICS.md)): draw `r` and `session_nonce`, compute `C`, derive the spend keypair, register `ℓ`. No issuer service exists — no third party learns that a credential exists, who requested it, or on what device. No issuer means no identity leak point.

**Presentation — at session start**, once, to the entry hop, inside the already-encrypted STVP channel (§5): `(C, spend_pk, merkle_path, receipt_epoch, client_nonce, σ)`, `σ` an ML-DSA-65 signature under `spend_sk` over the presentation transcript.

- **Phase A (no ZK):** the provider verifies the Merkle path against the batch-registered receipt commitment root (§4), verifies `σ`, recomputes `ℓ` — proof of a live funded escrow without revealing the wallet. Receipt membership is phase A's practical anonymous eligibility proof (funds locked = eligible).
- **Phase B (ZK_SPEC composition point):** per [ZK_SPEC.md](ZK_SPEC.md) use case U1 (phase C) — presentation becomes a zero-knowledge service-authorization credential with nullifier-based revocation: prove membership in the live receipt set, reveal a nullifier instead of `(C, spend_pk)`. The interface fixed here — prove live-escrow eligibility, bind to the STVP `session_id`, single-use — is the composition contract; §5's field table gains a variant type, not a new flow.

**Expiry — session-scoped, ≤ 24 h.** `SESSION_TOKEN_TTL ≤ 24 h` (proposal), aligned with the STVP epoch limit: TRANSPORT_SPEC §4.1 sets `EPOCH_TIME_LIMIT = 24 h` ("key-rotation hygiene even on idle circuits; bounds ciphertext-availability window"), rekeying at "≥ 0.75 × `EPOCH_PACKET_LIMIT` (2^32 packets) or ≥ 20 h epoch age, whichever first" (§4.2/§4.3). A token authorizes exactly one STVP session, survives in-session rekeys (re-presentation would itself be a linkage signal), and dies at session end or TTL, whichever first.

**Renewal — never.** Renewal means a new escrow receipt: fresh `r`, fresh nonce, fresh `C`, fresh spend key, new lock transaction. No mechanism maps an old token to a new one — no cross-session linkage through the credential. The re-establishment timing pattern is a correlation signal (§10).

## 3. Session identifiers and rotation

This spec adds no new traffic-plane identifier:

- **`session_id`** — 128-bit CSPRNG chosen by the initiator (TRANSPORT_SPEC §3.3), one **per hop** (each hop is a full STVP session, §5.1): per-hop identifiers are distinct by construction.
- **`route_id`** — 128-bit CSPRNG generated by the client, carried inside the layer each hop can decrypt (TRANSPORT_SPEC §5.2; normative rotation semantics: [ONION_SPEC.md §7](ONION_SPEC.md)). Circuit correlation handle for rekey coordination, failure signaling, accounting; not secret, not used for routing; drawn fresh on every route build and full route replacement, and rebound on partial-leg rebuilds, per ONION_SPEC.md §7/§10 (TRANSPORT_SPEC §5.6.3).
- **Per-hop keys** — HKDF per epoch from the rekey secret (§3.3/§4.3); rekey rotates key material, not the session_id.
- **Sequence numbers + replay window** — per-direction, per-epoch `seq` under the sliding window "`REPLAY_WINDOW = 1024 pkts`" — "≈ 11 ms reorder tolerance at 1 Gbit/s; 128-byte bitmap; power-of-two masking" (TRANSPORT_SPEC §4.1). This is the STVP-layer defense.

**Added here: application-level nonces for token presentation.** The auth handshake carries its own 128-bit `client_nonce` (fresh CSPRNG per presentation, meeting the TQ-04 96+-bit rule) and a 128-bit provider challenge (§5), independent of the STVP `CLIENT_HELLO` nonce. **A replayed token presentation is dropped and counted** (fail-closed, TRANSPORT_SPEC §1.1.4): a duplicate fails the `σ` transcript check or the provider's consumed-`C` set, increments per-source abuse counters (§7), and repeated attempts close the session. Cross-session replay is cryptographically impossible because `σ` covers this tunnel's `session_id` (§5).

## 4. Revocation — receipt roots, not blacklists

Live receipt leaves accumulate into a Merkle tree in the settlement contract; the root of **live** receipts publishes on-chain every `RECEIPT_ROOT_INTERVAL` (proposal: 15 min — bounds the revocation-propagation window at trivial cost). Validation is membership in the current root: an O(log n) path check (≤ 32 × 32 B for up to 2^32 live receipts).

- **Revocation events:** escrow exhaustion, refund, expiry, or dispute freeze — the `SETTLED | REFUNDING | DISPUTED` terminal states ([SETTLEMENT_SPEC.md §2.1](SETTLEMENT_SPEC.md)) — remove the leaf from the next root. Tokens from that receipt then fail validation; in-flight sessions lose authorization at token TTL or the provider's next root refresh, whichever first.
- **Nothing reveals which session.** Roots and leaves carry no session identifiers, route_ids, or traffic-tied timestamps — only opaque hashes of an `r`-derived commitment and a spend-key hash. The revocation list is never explicit: it is the diff between consecutive roots, unreadable without the receipts' secrets.
- **Parameters:** the interval is governance-set under timelock discipline (THREAT_MODEL TB-03); providers accept roots within `ROOT_FRESHNESS_WINDOW = 2 × RECEIPT_ROOT_INTERVAL` (proposal) and fail closed beyond it, per the TQ-07 stale-data rule. The propagation window (≤ one interval) is an accepted residual, coarser than discovery's ≤ 5 min marker target (DISCOVERY_SPEC §3.2 AC-4), but financially bounded: escrow caps and cumulative vouchers mean a stale root admits at most one session that cannot exceed the lock (SETTLEMENT_SPEC §2.2, §7 F4).

## 5. Auth message flow (session-start handshake)

**Sequence.** (1) Client completes the STVP handshake with the entry node (TRANSPORT_SPEC §3.8): node authenticated, client not yet. This exchange adds client admission, inside the established encrypted epoch-0 channel so `C` is never on-path visible (an on-path ISP seeing `C` could join it with the on-chain leaf's escrow). (2) Client → provider: `AUTH_PRESENT` (below). (3) Provider: rate limits (§7); path against the accepted root for `receipt_epoch`; recompute `ℓ`; verify `σ`; check the `session_id` binding and consumed-`C` set. (4) Provider → client: `AUTH_ACCEPT` with a fresh 128-bit `provider_challenge` (CSPRNG), binding acceptance to this provider instance. Any failure yields a generic `AUTH_REJECT` and close — no partial admission, no failure oracle (TRANSPORT_SPEC §7.8). (5) Traffic flows; vouchers emit per SETTLEMENT_SPEC §3 (`client_sig` under `spend_sk`, counter-signed under the L0 identity key); the provider marks `C` consumed — one receipt, one session per provider. Phase A cannot cryptographically prevent presenting the same receipt to two members of a user-chosen provider set (the escrow's cumulative cap, §7 F4, is the financial backstop); phase B's nullifier closes this globally. Presentation is to the **entry hop only**; downstream hops are authorized by circuit construction (route_id-bound layers, TRANSPORT_SPEC §5.2/§5.3) and paid per-leg through accounting — the cross-hop revenue split is the open v0.2 item (SETTLEMENT_SPEC §9.4), on which this spec takes no position.

**`AUTH_PRESENT` fields (v1, proposal):**

| Field | Size | Notes |
|---|---|---|
| `auth_version` | u16 | `0x0001`; unknown fails closed |
| `session_id` | 16 B | This tunnel's STVP session id — binds payment authorization to THIS tunnel |
| `receipt_epoch` | u64 | Root epoch the path proves against |
| `C` | 32 B | Receipt commitment |
| `merkle_path` | ≤ 32 × 32 B | Membership path against the epoch root |
| `spend_pk` | 1952 B | ML-DSA-65 session-spend key; recomputed `ℓ` binds it to `C` |
| `client_nonce` | 16 B | Fresh 128-bit CSPRNG — application-level anti-replay (§3) |
| `σ` | ~3309 B | ML-DSA-65 under `spend_sk` over `"STV-auth-v1" ‖ C ‖ session_id ‖ client_nonce ‖ provider_node_id ‖ receipt_epoch ‖ auth_version` |
| `padding` | var | Fixed size bucket — no length fingerprinting |

`AUTH_ACCEPT`: `status` (u8), `provider_challenge` (16 B), `receipt_epoch_ack` (u64). Carriage (proposal): new reliable-plane, fragmentable STVP types `0x0F AUTH_PRESENT` / `0x10 AUTH_RESULT` after ESTABLISHED — a TRANSPORT_SPEC follow-up, since `CLIENT_FINISHED`'s optional credential field (§3.2) is not fragmentable and the ~5.3 KB presentation exceeds one packet. Cost: one fragmented exchange per session, comparable to `NODE_HELLO` (~3.5 KB, 3 fragments); pre-auth DoS is bounded upstream by the STVP cookie and rate limits (§3.6, §9.4).

**Replay and reuse.** `σ` covers the tunnel's `session_id`, the fresh `client_nonce`, and the provider's `node_id`. A captured `AUTH_PRESENT` (a) replayed in another session fails — `σ` names a different session_id and rides a different AEAD channel; (b) sent to another node fails the `provider_node_id` binding; (c) resent to the same node and session hits the consumed-`C` set and is counted as abuse. Valid for this tunnel, this provider, once — cross-session replay is impossible.

## 6. Linkage audit table

| Identifier | Scope / lifetime | Legitimately seen by | Must NEVER join with | Enforcement |
|---|---|---|---|---|
| Wallet (L1) | Marketplace, staking, funding, disputes; years | Chain, marketplace, staking contract | Session tokens, session_id, route_id, per-hop keys, exit IPs, browsing | L1 never signs admission; funding via derived addresses (TN-07); no L1-derived value in L2 |
| Per-session funding address | One escrow lifecycle | Chain, contract, provider at funding/dispute | Other sessions' addresses, traffic identifiers | Fresh HKDF derivation per session (TN-07), one-way from wallet |
| Escrow record | One session's payment | Chain, provider set, contract | Browsing, other sessions (beyond public chain analytics) | No activity fields (ARCHITECTURE.md §2.4); single-use per session (TQ-04) |
| Receipt commitment `C` | One receipt = one session | Serving provider (presentation), contract (via leaf) | Other receipts, wallet, any other session | Fresh 256-bit `r` per receipt; presented once, inside the encrypted channel |
| Receipt leaf `ℓ` / root | Live escrow epochs | Chain (root), provider (path), contract | Sessions, tokens, users | Opaque hash; roots carry no session or user fields |
| `session_token` (secret) | Client device only; ≤ 24 h | Nobody — never transmitted | Anything outside the client | HKDF from `r`; memory-only, zeroized (TQ-05 discipline) |
| Session-spend keypair | One session's vouchers + presentation | Serving provider, settlement contract | Wallet keys, other sessions' keys | Receipt-derived, not wallet-derived; fresh per escrow |
| Auth transcript (nonce, `σ`) | One session admission | Entry provider | Other sessions' transcripts | Fresh 128-bit nonce; `σ` over session_id + provider_node_id; single-use `C` |
| STVP `session_id` | One hop; ≤ session life | That hop + client | Other legs' ids (except the client), wallet | 128-bit CSPRNG per hop (TRANSPORT §3.3/§5.1); layered encryption (§5.3) |
| `route_id` | One circuit; fresh per route build/full replacement (ONION_SPEC.md §7) | All hops, client, accounting/settlement | Wallet, other circuits | Client CSPRNG (TRANSPORT §5.2); route-substitution check (§5.4) |
| Per-hop epoch keys | One direction, one epoch | The leg's two endpoints | Other legs, epochs, sessions | HKDF transcript-bound (§3.3); zeroized; 10 s dual-epoch window (§4.3) |
| Voucher chain | One session | Provider, contract, client | Destinations, browsing, payload | Fields limited to bytes/duration/amount/session_id/route_id (SETTLEMENT §3.1) |
| Dispute-case identity | One dispute | Counterparty provider, dispute reviewers | Non-disputed sessions | Dispute path only (SETTLEMENT §8); timelocked; frozen-amount handling |

Any identifier added anywhere in the protocol must gain a row here before merge.

## 7. Anti-abuse without identity

- **Token-scoped counters.** Providers keep per-`C` and per-source counters (presentations, concurrent sessions, bytes); the STVP pre-auth limits apply upstream ("`MAX_HANDSHAKES_PER_IP_PER_SEC = 8`", TRANSPORT_SPEC §4.1, plus cookie mode under load, §3.6). This spec adds `AUTH_PRESENT` limits (proposal: ≤ 2 presentations/s per source, ≤ 32 in flight per source); exceeding any limit drops silently.
- **Escrow caps as the brake.** Every session requires a locked escrow; concurrent abuse requires concurrently locked funds. Abuse costs money — consumed into settlement or burned against the cap — not identity.
- **Sybil resistance inherits stake.** Node-side Sybil cost is [STAKING_SPEC.md §7](STAKING_SPEC.md): stake (≥ 100 STV Starter floor) plus a registered ML-DSA-65 key, linearly per fake node. User-side receipts are not free either: each is an escrow lock with real funds at risk.
- **Honest limit — global per-human bans are impossible.** With no mandatory identity and no universal identifier, there is nothing to ban a person under: revocation is receipt-scoped (killing the escrow kills the current paid session only), and a determined abuser re-enters with fresh receipts and a fresh derived funding address at the cost of one escrow lock per session. The levers are receipt revocation, scoped refusals, egress policy, and economic bounding — never retroactive identification (mirroring the TB-04 posture: architectural refusal to possess the data). This is the accepted trade-off of anonymous authentication, stated rather than papered over.

## 8. Compromise and recovery

- **Stolen session token / spend key.** Worthless after `SESSION_TOKEN_TTL` (≤ 24 h), unusable in any other session (`σ`/voucher session_id binding), single-use at the serving provider (consumed `C`). Worst case — theft before first presentation — the thief steals service up to the escrow ceiling; recovery is wallet-side: the L1 controller freezes or refunds the escrow (SETTLEMENT_SPEC §8), the leaf leaves the next root, the credential dies. L1 is the recovery root precisely because L2 is expendable.
- **Escrow / funding-key compromise.** That escrow's funds are at risk, but **no activity history exists to leak**: the credential carries none, the node stores none by design (TP-01), and the settlement plane holds only byte/duration commitments ([ARCHITECTURE.md §2.4](../architecture/ARCHITECTURE.md)). The wallet master key is unaffected (per-session derivation, TN-07).
- **Node identity key compromise.** Handled by the discovery layer: self-revocation or governance slash-and-evict markers ([DISCOVERY_SPEC.md §2.3](DISCOVERY_SPEC.md); THREAT_MODEL TP-03); clients hard-fail on stale/revoked records (TQ-07). Roots are contract-published under chain consensus (trusted assumption TA-6); parameter changes route through governance timelocks (TB-03).

## 9. Failure handling

- **Token validation failure = session refusal.** Any failed check (bad path, stale root, wrong `ℓ`, failed `σ`, consumed `C`, rate limit) refuses the session and closes with a generic code. Fail-closed; no fallback to unauthenticated or unprotected traffic — the kill switch stays closed (B1), because "fail closed is the only safe interpretation of a failed negotiation" (TRANSPORT_SPEC §7).
- **Root unavailability.** Without a fresh root, admission fails closed for new sessions; existing sessions continue (exposure is escrow-bounded) — mirroring the discovery rule that a control-plane outage degrades new builds without a bypass ([DISCOVERY_SPEC.md §7](DISCOVERY_SPEC.md)).
- **The dispute path is the only identity-escalating route.** All other flows here are receipt-scoped. Disputes go through [SETTLEMENT_SPEC.md §8](SETTLEMENT_SPEC.md) (14-day window, frozen amounts, timelocked review). Phase A honest fallback: without ZK eligibility proofs, filing a dispute reveals the escrow record and its funding address to the counterparty — the raw wallet stays hidden only if the user funded via a per-session derived address (TN-07); funding directly from a known wallet exposes that linkage (TB-05 residual). With phase B's ZK proof, the provider instead sees a dispute-case pseudonym — a per-dispute value bound to the nullifier — never the escrow address. The composition point is the §2 interface; the pseudonym construction belongs to [ZK_SPEC.md](ZK_SPEC.md) (use case U1, phase C).

## 10. What this spec does NOT solve

1. **Cross-session timing correlation by repeatedly selected providers.** Fresh receipts, spend keys, and session identifiers do not hide behavior: a user who repeatedly picks the same entry or exit hands that provider a longitudinal timing profile (THREAT_MODEL TN-01/TN-07 residuals). Rotation guidance and UI warnings mitigate; the signal itself is not removed.
2. **Stablecoin payment metadata.** Escrow and settlement amounts, timing, and provider linkage are public chain data; per-session derived funding addresses break direct address linkage, nothing more ([SETTLEMENT_SPEC.md §9.1](SETTLEMENT_SPEC.md); TB-05).
3. **Cold-start limitations (honest).** A fresh client must reach a published receipt root (chain or snapshot) before its first session — no private bootstrap exists; until then it fails closed. Phase A reveals `C` and `spend_pk` to the serving provider — strictly less than the settlement plane already publishes (provider set, amount), but not zero; full hiding needs phase B. One-receipt-per-session re-funding is deliberate friction: unlinkability is bought with a lock transaction per session. The revocation-propagation window (§4) admits a just-exhausted receipt for at most one interval, financially bounded by the escrow cap. And in phase A the provider cannot verify at admission that the receipt belongs to its provider set — a receipt presented outside its set yields at most one `VOUCHER_INTERVAL` (64 MB or 300 s, SETTLEMENT_SPEC §3.1) of exposure before settlement rejects the vouchers (F4-class rejection).

## 11. Constants summary

| Constant | Value | Status / source |
|---|---|---|
| `SESSION_TOKEN_TTL` | ≤ 24 h | Proposal; aligned with `EPOCH_TIME_LIMIT = 24 h` (TRANSPORT_SPEC §4.1) |
| STVP replay window | 1024 pkts | Quoted: "`REPLAY_WINDOW = 1024 pkts`" (TRANSPORT_SPEC §4.1) |
| STVP rekey trigger | ≥ 0.75 × 2^32 pkts or ≥ 20 h | Quoted: TRANSPORT_SPEC §4.2/§4.3 |
| `RECEIPT_ROOT_INTERVAL` | 15 min | Proposal (§4) |
| `ROOT_FRESHNESS_WINDOW` | 2 × `RECEIPT_ROOT_INTERVAL` | Proposal (§4) |
| Auth `client_nonce` / `provider_challenge` | 128-bit CSPRNG each | Proposal (§5); meets TQ-04 96+-bit rule |
| Auth rate limits | ≤ 2 presentations/s/source; ≤ 32 in flight/source | Proposal (§7) |
| Merkle path cap | 32 × 32 B | Proposal (§4); O(log n), n ≤ 2^32 |
| Voucher exposure bound | `VOUCHER_INTERVAL` = 64 MB or 300 s | Quoted: SETTLEMENT_SPEC §3.1/§10 |

---

*Companion documents: [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md), [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md), [DISCOVERY_SPEC.md](DISCOVERY_SPEC.md), [STAKING_SPEC.md](STAKING_SPEC.md), [ONION_SPEC.md](ONION_SPEC.md), [ZK_SPEC.md](ZK_SPEC.md), [THREAT_MODEL.md](../security/THREAT_MODEL.md). v0.1-draft; the software it describes does not exist.*
