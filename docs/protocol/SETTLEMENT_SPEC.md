# STV Settlement & Accounting Specification

**Status:** v0.1-draft — design documentation for software that does not exist yet. Nothing in this document is deployed, running, or authorized for mainnet. **Date:** 2026-12-19.
**Document:** `docs/protocol/SETTLEMENT_SPEC.md`
**Plane:** Settlement plane ([ARCHITECTURE.md §2.3](../architecture/ARCHITECTURE.md), subsystems 3.8/3.11/3.12/3.13).
**Companion specs:** [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md) §6/§7 (signed usage records — formats kept consistent here), [THREAT_MODEL.md](../security/THREAT_MODEL.md) (TB-01 settlement fraud, TB-05 on-chain privacy, TQ-04 replay, TP-02 accounting fraud), [ECONOMICS.md](../tokenomics/ECONOMICS.md) (NSR split, escrow→voucher→batch flow), [TOKENOMICS.md](../tokenomics/TOKENOMICS.md) (caps, unclaimed-rewards policy), [STAKING_SPEC.md](STAKING_SPEC.md) (slash triggers).

> **Draft notice.** Every constant (voucher cadence, tolerance bands, timelocks,
> batch cadence) is a normative proposal open to review before v1.0. This
> document is design documentation, not deployed software, and it defines no
> APY, yield, or profitability anywhere.

---

## 1. Overview and payment-flow architecture

Settlement moves money without ever placing an on-chain transaction per
packet ([ECONOMICS.md §2](../tokenomics/ECONOMICS.md)): escrow once, stream
signed vouchers off-chain during the session, batch-settle periodically,
then expire, refund, or dispute. The design rule inherited from the
architecture is that the settlement plane sees only byte/duration commitments
and session ids — never DNS, destinations, or any user-activity field
([ARCHITECTURE.md §2.4](../architecture/ARCHITECTURE.md)); the CI
serialization checklist rejects any field that violates this.

End-to-end flow:

```
 1. QUOTE        client fetches price card (dual denomination, §6) + opens escrow intent
 2. LOCK         user locks escrow; client displays MAX POSSIBLE CHARGE (§2.2) BEFORE connecting
 3. SESSION      STVP session starts; both sides meter (TRANSPORT_SPEC §6)
 4. VOUCHERS     client emits signed incremental vouchers off-chain (§3)
 5. BATCH        provider submits voucher chains in daily batches (§4)
 6. SPLIT        batch computes G, X, N; 85/7/3/3/2 applied to N (§5)
 7. EXPIRY       unused escrow refunds automatically (30-day default)
 8. DISPUTE      either party freezes disputed amounts → insurance reserve (§8)
```

## 2. Escrow, session terms, and the max-charge rule

### 2.1 Escrow lock

The user locks a fixed amount (stablecoin or STV) for a specific provider or
provider set (E10 `POST /v1/orders` opens escrow with signed session terms).
Escrow state machine: `OPEN → LOCKED → SETTLING → SETTLED | REFUNDING |
DISPUTED`. All escrow operations are idempotent: refunds by
`(session_id, user)` ([ECONOMICS.md §2](../tokenomics/ECONOMICS.md)).

Escrow records carry the per-session derived funding address
(THREAT_MODEL TN-07) — wallet-level linkage across sessions is the user's
exposure to manage and is documented honestly (§9).

### 2.2 Max possible charge — shown BEFORE connect

The user sees and approves the **maximum possible charge** before the session
starts. The escrow amount itself is the hard ceiling
([ECONOMICS.md §2](../tokenomics/ECONOMICS.md)): the protocol can never
charge more than was locked, and any settlement exceeding escrow is invalid
by contract rule, not policy.

```
max_charge = min(escrow_amount,
                 price_per_GB × GB_cap + price_per_hour × hour_cap + base_fee)
```

where `price_per_GB`, `price_per_hour`, `base_fee`, `GB_cap`, `hour_cap` come
from the **node's price card** (the signed offer fetched via E6), pinned by
hash into the signed session terms. The client computes and displays
`max_charge` locally from the pinned card — the display is a client-side
computation over signed inputs, never a server-asserted number. Session
terms additionally record `price_card_version` and the card's SHA-512/256 so
any later dispute can replay the exact arithmetic
([ARCHITECTURE.md §3.8](../architecture/ARCHITECTURE.md) quote-replayability).

Client-side max-charge enforcement is continuous, not just at approval: the
client refuses to emit a voucher whose cumulative authorized amount would
exceed `max_charge`, and the settlement contract independently rejects any
voucher chain exceeding the locked amount (§7 escrow underflow row). There is
no configuration in which a user owes more than they locked.

## 3. Streaming micropayment vouchers (off-chain)

### 3.1 Voucher format (`VOUCHER` v1)

During the session the client emits signed incremental claims. A voucher is a
statement of *cumulative* authorization, consistent with the transport's
accounting record model (TRANSPORT_SPEC §6: cumulative counters at fixed
intervals, dual-signed):

| Field | Type | Notes |
|---|---|---|
| `voucher_version` | u16 | `0x0001`; unknown fails closed |
| `session_id` | 16 B | The STVP session id (128-bit, TRANSPORT_SPEC §1.3) — unique scope for replay protection |
| `provider_id` | 32 B | Per [ECONOMICS.md §2](../tokenomics/ECONOMICS.md), every voucher carries `(session_id, provider_id, ...)`; binds the claim to the serving provider's identity |
| `route_id` | 16 B | Circuit correlation handle (TRANSPORT_SPEC §5.2) — binds the voucher to the metered legs |
| `sequence` | u64 | Strictly increasing per session; replay protection (§3.2) |
| `cumulative_bytes` | u64 | Sum of up+down metered bytes covered by this claim |
| `cumulative_duration_ms` | u64 | Session-seconds covered |
| `cumulative_amount` | u128 | Smallest-unit total authorized (denomination per §6) |
| `price_card_version` | u32 | The card under which `cumulative_amount` was computed |
| `record_digest` | 32 B | SHA-512/256 of the covered `ACCOUNTING_RECORD` set (§4.1) |
| `client_sig` | ML-DSA-65 | User session-spend key signature over all above fields |
| `provider_countersig` | ML-DSA-65 (optional at emit; required at settle) | Provider identity-key counter-signature (§4.2) |

Emission cadence: one voucher per `VOUCHER_INTERVAL` — every 64 MB delivered
or 300 s, whichever first (proposal; rationale: bounds the provider's
unrecoverable exposure to one interval of service, while keeping signature
overhead negligible — ML-DSA-65 signatures are multi-KB, so per-packet signing
is out of the question and even per-MB signing is wasteful).

### 3.2 Replay protection

- **Strictly increasing `sequence`:** a voucher is valid only if `sequence`
  strictly exceeds the last accepted sequence for its `session_id`
  ([ECONOMICS.md §2](../tokenomics/ECONOMICS.md) replay rule). Since amounts
  are cumulative, a replayed or stale voucher can never *increase* the
  authorized total — replay resolves to a no-op (THREAT_MODEL TQ-04).
- **Unique `session_id` scope:** session ids are 128-bit CSPRNG per session
  (TRANSPORT_SPEC §4.2 rule 1), single-use; escrow channels are single-use
  per session (THREAT_MODEL TQ-04).
- **Cumulative-only amounts:** the settlement contract stores only the
  highest-sequence voucher per session; lower-sequence submissions are
  accepted as information and never trigger transfer.
- **Vouchers are not transferable:** the client signature covers
  `session_id` and both parties' keys; presenting a voucher from another
  session fails the session-scope check.

### 3.3 Idempotency keys for batch settlement

Batch settlement is idempotent by `(batch_id, provider_id)`
([ECONOMICS.md §2](../tokenomics/ECONOMICS.md)): resubmitting the same batch,
or a subset of already-settled vouchers, produces no additional transfer; a
duplicate `batch_id` returns the first result. `batch_id` is
`SHA-512/256(provider_id ‖ window_start ‖ window_end ‖ voucher_set_digest)` —
content-derived so accidental double-submission with a regenerated id still
collides with the same digest rule at the contract (digest equality ⇒ same
id ⇒ idempotent no-op).

## 4. Usage records and consistency with the transport spec

### 4.1 Accounting records (transport side, restated for settlement)

TRANSPORT_SPEC §6 defines the data→settlement bridge; settlement consumes
exactly that shape and nothing more. Each hop emits an `ACCOUNTING_RECORD`
every 60 s of active traffic and at close: `u64 epoch_counter, u64 bytes_up,
u64 bytes_down, u32 packets_up, u32 packets_down, u32 duration_ms, u8
flags`, signed by the node's ML-DSA-65 key over record fields + `session_id`
+ `route_id` + `epoch_counter`, with a monotonic per-node `record_counter`
that settlement rejects on regression or duplication — replay is
cryptographically impossible at settlement, not policy-checked. What
settlement sees: aggregate bytes/packets/duration per session per hop, node
identity, record counter, route_id. What settlement never sees: user
identity (unless opted-in), packet content, destinations, client IP,
per-packet timing.

### 4.2 Dual signatures and divergence handling

Both parties sign the usage state:

- **Provider** signs each `ACCOUNTING_RECORD` (identity key) — the service
  evidence.
- **Client** counter-signs the voucher chain (session-spend key) — the
  payment authorization. At settlement, a voucher is payable only when both
  exist: provider record + client counter-signature (the "user client
  cryptographic attestation and the provider's signed service record agree"
  gate, [TOKENOMICS.md §5.1](../tokenomics/TOKENOMICS.md)).

Divergence handling, aligned with TP-02's tolerance-band design:

1. **Tolerance band:** the client meters independently at the TUN
   (TRANSPORT_SPEC §6) and refuses to sign any voucher whose
   `cumulative_bytes`/`cumulative_duration` disagree with its own counters by
   more than **±2%** (proposal; rationale: absorbs retransmit-counting and
   AEAD-framing overhead differences without inviting systematic inflation).
   Inside the band, the client's own metered values are what it signs — the
   authorized amount is computed from the client's numbers, so small-scale
   inflation inside the band earns the provider nothing.
2. **Beyond tolerance:** the client aborts the voucher chain, closes the
   session (transport-level close), and files a signed divergence claim
   carrying both counter sets. This feeds the dispute path (§8) and the
   reputation signal ([REPUTATION_SPEC.md §2](REPUTATION_SPEC.md)).
3. **No double-charge:** settlement consumes the *minimum* of
   provider-claimed and client-authorized cumulative amounts (the last valid
   voucher's `cumulative_amount`); since vouchers are cumulative and
   client-signed, the provider cannot settle anything the client did not
   authorize. Combined with §2.2's max-charge clamp, double-charging is
   structurally excluded, not merely forbidden (THREAT_MODEL TB-01).

### 4.3 Crash and loss behavior

Transport sessions are crash-only (TRANSPORT_SPEC §5.6 rule 3): a dead leg
settles from signed partial records. If a voucher chain ends at sequence n
with provider records continuing past it, the provider may settle only
through voucher n — service delivered after the last counter-signed voucher
is the provider's bounded risk (the `VOUCHER_INTERVAL` exposure cap). If the
client vanishes entirely, the last dual-signed state settles after the
dispute-timeout fallback (TB-01: escrow releases per the last dual-signed
state, else refunds).

## 5. Settlement math

### 5.1 Net Settleable Revenue

Quoting [ECONOMICS.md §1.2](../tokenomics/ECONOMICS.md) exactly:

```
G  = Gross Service Revenue    = Σ (billable GB delivered) × (price per GB),
     summed over all settled sessions in the settlement window
X  = External Settlement Cost = fees charged by parties outside the protocol
     (payment processors, stablecoin/on-ramp rails, exchange withdrawal fees,
     acquiring costs for fiat cards) for converting and moving user payments
N  = Net Settleable Revenue   = N = G − X
```

The 85/7/3/3/2 split (Provider 85 / Protocol Treasury 7 / Validators 3 /
Security & Insurance Reserve 3 / Ecosystem Incentives 2) is applied to **N,
not G** ([ECONOMICS.md §1.1–1.2](../tokenomics/ECONOMICS.md)). The
settlement contract computes G, X, N per batch and publishes all three
on-chain so the split basis is auditable (explorer endpoints E27/E28 expose
exactly these).

### 5.2 Rounding rules

- All amounts are integers in the **smallest unit** of the settlement asset
  (e.g. micro-USDC, or 10⁻⁶ STV "micro-STV" for STV batches); no float
  arithmetic anywhere in the batch pipeline.
- Bucket computation: `bucket_i = floor(N × share_i)` with shares
  8500/700/300/300/200 per 10⁴ (exact basis points).
- **Remainder to treasury:** `remainder = N − Σ bucket_i` (at most 4 smallest
  units per batch, since the basis points sum to 10⁴) is credited to the
  Protocol Treasury bucket. Rationale: deterministic, order-independent, and
  no party can be advantaged by rounding order.
- Provider-share distribution within a batch is pro-rata by verified
  delivered and paid-for volume ([ECONOMICS.md §1.2](../tokenomics/ECONOMICS.md)),
  computed in 128-bit intermediates, floored to smallest units, remainders to
  the treasury by the same rule.
- Worked check (from the ECONOMICS.md MODERATE scenario): G = $250,000.00,
  X = $5,000.00 (2.0% assumed), N = $245,000.00 → 208,250.00 / 17,150.00 /
  7,350.00 / 7,350.00 / 4,900.00 — the batch computation must reproduce these
  bucket sums exactly in CI.

### 5.3 On-chain batch attestation

Cadence: daily per provider (target, [ECONOMICS.md §2](../tokenomics/ECONOMICS.md)).
A batch attestation on chain contains: `batch_id`, `provider_id`,
`window_start/window_end`, voucher-set digest, per-session count, G/X/N in
smallest units, bucket amounts, `record_counter` high-water marks, and the
provider's ML-DSA-65 signature over the batch body. Batches are replayable:
any batch recomputes identically from its commitments (idempotent,
[ARCHITECTURE.md §3.13](../architecture/ARCHITECTURE.md)); chain
unavailability queues batches within a bounded staleness window with
deterministic ordering, and later replay converges to the same state. All
on-chain signatures are PQ (ML-DSA-65) — no classical-only signatures
on-chain ever (THREAT_MODEL §5.4); the PQ migration path is
suite-identifier-labeled throughout.

## 6. Stablecoin option and dual-denomination price cards

Users are never forced to hold or speculate on STV
([ECONOMICS.md §5](../tokenomics/ECONOMICS.md), honesty disclaimer): escrow,
vouchers, and settlement natively support stablecoins. Price cards therefore
quote **dual denominations**:

| Field | Meaning |
|---|---|
| `price_card_version` | u32, monotonic per provider |
| `quote_stable` | Per-GB and per-hour prices in a named stablecoin's smallest unit |
| `quote_stv` | STV-denominated re-quote of the same prices, derived from a governance-set feed (THREAT_MODEL §5 stress note: STV prices are re-quoted from a feed, never used as the primary peg) |
| `feed_ref` | Feed version/height used for the STV re-quote — disputes replay the derivation |
| `base_fee`, `GB_cap`, `hour_cap` | Inputs to `max_charge` (§2.2) |
| `card_sig` | Provider ML-DSA-65 signature over the card |

Rules: a session's denomination is fixed at escrow lock (mixed-denomination
chaining inside one session is forbidden); a batch is single-denomination and
states its asset; X is computed in the batch asset so N is honest per asset;
STV-batch bucket splits follow §5.2 in micro-STV. Risk mitigations
(depeg, rail censorship) are the multi-asset support itself — no user is
required to hold STV to buy connectivity ([ECONOMICS.md §5](../tokenomics/ECONOMICS.md)).

## 7. Failure, replay, and dispute matrix

| # | Event | System behavior |
|---|---|---|
| F1 | **Voucher loss** (client crash, network drop) | Provider settles through last received voucher; post-voucher service is provider-bounded risk (§4.3). Client-side: unsent vouchers are void (cumulative-only), no partial liability. |
| F2 | **Batch replay attempt** (same `batch_id` resubmitted) | Idempotent no-op: first result returned, zero additional transfer (§3.3). Subset replay of already-settled vouchers: same — highest-state rule (§3.2). |
| F3 | **Double-settlement attempt** (regenerated `batch_id`, same vouchers) | Content-derived `batch_id` (§3.3) collides; contract checks voucher-set digest per session, rejects double-crediting. Vouchers already settled at another batch are rejected by `record_counter` high-water marks. |
| F4 | **Escrow underflow** (claims > locked) | Contract rejects any voucher chain whose `cumulative_amount` > escrow lock; `max_charge` clamp (§2.2) makes the honest path never reach it; attempts flag the provider for abuse review (TP-02 signal). |
| F5 | **Provider withholds service after claim** (took vouchers, stops relaying) | Client stops emitting further vouchers at the next interval; divergence/keepalive failure closes the session; refund of unvouchered escrow; pattern feeds [STAKING_SPEC.md §4](STAKING_SPEC.md) slashing (service-withholding is an offense class) and reputation. |
| F6 | **Client refuses to counter-sign** (stops signing vouchers but keeps traffic flowing) | Provider MAY terminate the session after `GRACE_INTERVAL` = 2 × `VOUCHER_INTERVAL` of unsigned traffic; settlement pays through the last counter-signed voucher; policy is symmetric: neither party can be bound by unsigned service. The client's max-charge enforcement (§2.2) means refusal never creates debt. |
| F7 | **Accounting divergence beyond band** | Signed divergence claim, session close, dispute path (§8); in-band: client numbers win (§4.2). |
| F8 | **Settlement infrastructure outage** | Batches queue, bounded staleness window, deterministic ordering, idempotent replay converges ([ARCHITECTURE.md §3.13](../architecture/ARCHITECTURE.md)); escrow timelocks return funds if outage exceeds the window (TB-01 fallback). |
| F9 | **Dispute filed in window** | Disputed amount frozen in the Security & Insurance Reserve until resolved ([ECONOMICS.md §2 §6](../tokenomics/ECONOMICS.md)); unbonding of the provider's stake is blocked while pending (E23 4xx rule). |

## 8. Disputes and the insurance reserve

Dispute window: a settled batch is disputable for **14 days** (proposal;
governance-adjustable with timelock). Users cannot dispute amounts they
signed vouchers for, except on provable attestation mismatch
([ECONOMICS.md §2](../tokenomics/ECONOMICS.md)). Path: claim filed → evidence
period (signed records from both parties; divergence claims require evidence
from 2 independent sources per [STAKING_SPEC.md §4.4](STAKING_SPEC.md) false-accusation
protection) → review → payout or rejection, all under timelock discipline
([ECONOMICS.md §6](../tokenomics/ECONOMICS.md)). Frozen amounts live in the
Security & Insurance Reserve (3% of NSR plus the 630,000 STV Security &
Research bucket, [TOKENOMICS.md §2.6](../tokenomics/TOKENOMICS.md)); the
reserve is never a bonus pool for any party. Disputes during infrastructure
outage pause rather than expire ([ARCHITECTURE.md §3.9](../architecture/ARCHITECTURE.md)).

## 9. Honest limits — what is NOT solved

1. **On-chain payment privacy (TB-05).** Settlement is public: amounts,
   timing, frequency, and provider linkage are visible to any observer;
   per-session derived funding addresses (TN-07) break direct address
   linkage but payment timing remains public data. We minimize what goes
   on-chain (amounts, not activity) — we do not and cannot make settlement
   invisible. This is an accepted residual ([THREAT_MODEL.md §9](../security/THREAT_MODEL.md)).
2. **Smart-contract bug risk.** Protocol-level replay/idempotency rules are
   enforced in contract code; a contract bug is a class risk covered by
   audits and bounded-value designs (escrow caps), not by this document
   (TB-01 residual).
3. **Fee-oracle honesty.** X is attested by the batch submitter from real
   rail fees; the contract checks X ≤ X_CAP (proposal: 5% of G) and flags
   outliers, but external fee truth is not cryptographically provable —
   outlier batches route to governance review rather than auto-rejection.
4. **Cross-hop revenue splitting.** How a provider internally shares relay-leg
   revenue among circuit hops is a v0.2 question; v1 settles each hop's
   records against the escrow of the session that consumed them.

## 10. Constants summary (v1 proposals)

| Constant | Value | Rationale |
|---|---|---|
| `VOUCHER_INTERVAL` | 64 MB or 300 s, whichever first | Bounds provider exposure to one interval; signature overhead negligible |
| Divergence tolerance band | ±2% | Absorbs retransmit/framing overhead deltas without inviting systematic inflation |
| Batch cadence | Daily per provider | ECONOMICS.md §2 target |
| Escrow expiry (unused refund) | 30 days after session end | ECONOMICS.md §2 default, governance-timelocked |
| Dispute window | 14 days | Long enough for evidence assembly, short enough to bound provider payout latency |
| `GRACE_INTERVAL` (F6) | 2 × `VOUCHER_INTERVAL` | Symmetric termination policy |
| `X_CAP` | 5% of G | Outlier rail fees route to review |
| Rounding | Smallest unit, floor, remainder→treasury | Deterministic, order-independent |

---

*Companion documents: [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md) (accounting
records, session semantics), [STAKING_SPEC.md](STAKING_SPEC.md) (slash
triggers fed by F5/F7 events), [REPUTATION_SPEC.md](REPUTATION_SPEC.md)
(settlement-consistent outcomes as reputation signals),
[DISCOVERY_SPEC.md](DISCOVERY_SPEC.md) (price-card publication). This document
is v0.1-draft; the software it describes does not exist, and nothing here is
an APY, yield, or profitability promise.*
