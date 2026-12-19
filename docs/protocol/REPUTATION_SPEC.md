# STV Reputation Specification

**Status:** v0.1-draft — design documentation for software that does not exist yet. Nothing in this document is deployed, running, or authorized for mainnet. **Date:** 2026-12-19.
**Document:** `docs/protocol/REPUTATION_SPEC.md`
**Plane:** Control plane (publication) over settlement facts ([ARCHITECTURE.md §3.14](../architecture/ARCHITECTURE.md), subsystem "Reputation"; feed `reputation/feed/v1`, endpoint E7).
**Companion specs:** [ARCHITECTURE.md](../architecture/ARCHITECTURE.md) §6.3 (aggregate-only observability), [THREAT_MODEL.md](../security/THREAT_MODEL.md) (TP-04 Sybil, TB-02 reputation farming), [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md) (verified session outcomes), [STAKING_SPEC.md](STAKING_SPEC.md) (slashing history, stake weighting), [TRANSPORT_SPEC.md](TRANSPORT_SPEC.md) (attestation/telemetry sources).

> **Draft notice.** The score model in §3 is an **initial proposal**; every
> parameter (weights, half-life, window sizes) is governance-adjustable with
> timelock. This document is design documentation, not deployed software, and
> it contains no fabricated scores — no reputation value exists anywhere in
> the program today.

---

## 1. Principles

1. **Real signals only.** Every input to reputation is a verifiable artifact
   from another plane: settlement-consistent session outcomes, slashing
   events, uptime attestations, dispute outcomes. No signal is invented,
   sampled, or simulated; before Milestone 6's testnet there is no data at
   all, and every consuming surface must render that absence honestly
   ([EXPLORER_MARKETPLACE_SPEC.md §2.1](../web/EXPLORER_MARKETPLACE_SPEC.md)
   required-real-data rule).
2. **Transparent, not secret.** The score model is public, versioned, and
   replayable over the same underlying facts
   ([ARCHITECTURE.md §3.14](../architecture/ARCHITECTURE.md)); it is
   explicitly **not** a secret algorithm. Anyone can recompute a provider's
   score from the published record set and get the same number.
3. **Raw metrics first.** The client UI shows raw, attributable metrics
   before any composite; a single opaque number is forbidden (§6).
4. **Privacy by construction.** No browsing behavior, destination, DNS, or
   user-activity field may enter any reputation signal — enforced by the CI
   serialization checklist ([ARCHITECTURE.md §2.4/§6.3](../architecture/ARCHITECTURE.md));
   security monitoring is aggregate-only and may trigger delisting or
   staged investigation, never packet inspection.

## 2. Signal sources

Each signal is signed, versioned, and carries its own abuse model. None is
trusted alone; the point of the taxonomy is that every input has a known
attack and a known cost.

### 2.1 Verified session outcomes (primary signal)

A session outcome is **settlement-consistent completion**: the dual-signed
voucher chain settled without divergence dispute
([SETTLEMENT_SPEC.md §3–4](SETTLEMENT_SPEC.md)) and the provider's service
records match the client's attested counters within the ±2% tolerance band.
Outcomes are counters only — {completed, diverged, disputed, refunded} per
provider per period — derived from settlement batches, never from traffic
content.

*Abuse model:* forging outcomes requires forging the client attestation and
the provider record to agree — i.e. a self-dealing pair (§4.1). Cost: real
escrowed money must move through the settlement split (85/7/3/3/2), so each
fake "successful" session burns 15% of its notional value into protocol
buckets. This is the fee-floor that makes farming cost more than it earns
(§4.1).

### 2.2 Client latency samples (opt-in, aggregated)

Clients MAY attach round-trip latency samples (from `PATH_PROBE` RTTs,
TRANSPORT_SPEC §4.4) to their session-close attestation. Opt-in at the
client, sampled at most 1 per 10 s, aggregated per provider into median and
p95 per region per week. No per-user timeline exists in the aggregate — a
sample is {provider_id, region, week, median_ms, p95_ms, n}, with a k-anonymity
floor (samples only aggregate once n ≥ 20 for the region-week bucket).

*Abuse model:* review bombing by coordinated low-sample flooding. Defense:
weighting — a client's sample weight scales with its session's settled value
and its own history length; region-week buckets with n below the floor are
not published at all (absence renders as "insufficient data", never as bad
or good). Sybil clients face the same stake/identity cost asymmetry as
nodes ([STAKING_SPEC.md §7](STAKING_SPEC.md)): a fresh wallet has near-zero
sample weight, and manufacturing a history of real sessions costs real escrow flow.

### 2.3 Dispute outcomes

Each resolved dispute contributes {filed, upheld, rejected} per provider,
linked to the published settlement/dispute record
([SETTLEMENT_SPEC.md §8](SETTLEMENT_SPEC.md)). Upheld disputes against the
provider are the strongest negative signal in the model; upheld *against the
claimant* (fabricated accusation, [STAKING_SPEC.md §4](STAKING_SPEC.md))
count toward the claimant's weight decay, not the provider's score.

*Abuse model:* malicious mass-filing. Defense: the same evidence bar as
slashing (signed records from 2 independent sources) plus a filing rate
limit per wallet per provider per period (proposal: 1 open dispute per
wallet-provider pair).

### 2.4 Slashing history

Slashing events are imported verbatim from the staking plane (E29 publishes
the evidence-linked history). A slash is a settled fact, not an opinion;
the reputation record stores {offense class, date, penalty, evidence ref}
and never re-litigates it.

*Abuse model:* none at the reputation layer — the attack surface is in the
slashing path itself, which is evidence-gated and timelocked
([STAKING_SPEC.md §4](STAKING_SPEC.md)); reputation merely mirrors it.

### 2.5 Uptime attestations

Nodes self-report liveness counters (sessions admitted, keepalive pass/fail,
error counters — the aggregate-only telemetry of
[ARCHITECTURE.md §6.3](../architecture/ARCHITECTURE.md)), signed per
attestation interval by the node's ML-DSA-65 identity key (PQ per
[THREAT_MODEL.md §5.1](../security/THREAT_MODEL.md); hybrid
Ed25519+ML-DSA-65 countersignatures are accepted during the classical→PQ
transition window, THREAT_MODEL §7) and corroborated
by DHT liveness gossip ([DISCOVERY_SPEC.md §3](DISCOVERY_SPEC.md) S2) and
client-side session failure reports. Uptime % is computed over declared
service windows; a node that declares no window gets "uptime: no data",
not 100%.

*Abuse model:* faked self-attestation. Defense: corroboration weight —
self-reports count at reduced weight (0.25) unless matched by client-side
failure reports and gossip absence; a node claiming uptime during a window
where clients recorded path-death events gets flagged, feeding the §4.3
persistent-failure pattern detector.

## 3. Score model v0.1 (initial proposal)

The composite is a **transparent weighted exponential moving average** over
the last **N = 500 verified sessions** (or the trailing 90 days, whichever
binds first), with a **decay half-life of 30 days**. It is deliberately
simple, published, and replayable — anyone can recompute it from the signed
record set. This is an initial proposal; all parameters are
governance-adjustable with timelock.

```
score_v0.1 = clamp01( 0.40·S_outcome + 0.20·S_latency
                    + 0.15·S_dispute + 0.15·S_slash + 0.10·S_uptime )

S_outcome = EMA_weighted(success rate over last N settlement-consistent sessions,
                        half-life = 30 d, weight per session ∝ settled value,
                        capped at 3× median session value)
S_latency = per-region percentile rank of the provider's median RTT
            vs. providers in the same region bucket (0.5 = median)
S_dispute = 1 − upheld_dispute_rate, EMA half-life 30 d
S_slash   = 1 − (slashed_stake fraction, weighted by offense severity:
            S-3/S-6 forgery/logging = full weight, S-1 fake bandwidth = 0.5)
S_uptime  = corroborated uptime fraction (self-reports at 0.25 weight, §2.5)
```

Properties, stated honestly:

- The EMA with 30-day half-life means one bad week out of a long history
  moves a mature provider's score modestly (transient-failure forgiveness,
  §4.3), while a persistent pattern converges downward within ~2 half-lives.
- A **new provider with zero sessions has score = null**, rendered as "no
  reputation data" — never 0, never 0.5, and never a default that silently
  competes with earned scores (§7 cold-start).
- Weight-by-settled-value with a 3× cap prevents both dust-session flooding
  (tiny sessions barely move the EMA) and single-whale capture (one huge
  session cannot outweigh a history by more than the cap).
- Versioning: every published record carries `algorithm_version` (v0.1), the
  input record digests, and the parameters used; a bad algorithm iteration
  is audited and superseded by recompute, not patched in place
  ([ARCHITECTURE.md §3.14](../architecture/ARCHITECTURE.md)).

## 4. Anti-gaming

### 4.1 Self-dealing (user = provider collusion to farm score)

A provider that runs its own client wallets to farm successful-session
outcomes faces three stacked costs: (a) **stake-weighted acceptance** —
outcome weight scales with settled session value, so farming at scale moves
real money; (b) **fee-floor burn** — every fake session routes 15% of its
notional through the protocol split (85/7/3/3/2,
[SETTLEMENT_SPEC.md §5](SETTLEMENT_SPEC.md)), so a farm's gross cost is
0.15 × farmed notional plus double-counted rail fees X, while the reward is
only a higher score, which buys routing selection but no guaranteed traffic
(stake is not a traffic guarantee, [STAKING_SPEC.md §1](STAKING_SPEC.md));
(c) **diversity rules** — farmed self-sessions do not earn rewards
eligibility for third-party traffic they never carried and are visible as
operator-cluster correlations ([DISCOVERY_SPEC.md §6.1](DISCOVERY_SPEC.md)),
the same coordination-signature monitoring as THREAT_MODEL TB-02. Net:
farming costs more than it earns at any scale where the score matters.

### 4.2 Whitewashing (new identity after a bad record)

A slashed or reputation-ruined operator re-registering a fresh identity
loses the entire history (scores are non-transferable and keyed to the
identity), re-pays the full stake and identity cost
([STAKING_SPEC.md §3](STAKING_SPEC.md) re-registration rule), starts at
score = null with the §7 cold-start penalties (reduced routing exposure,
unverifiable tier history), and carries the operator-cluster tag: if the
new node fingerprints to the same staking wallet/ASN/host as the evicted
one, the tag — and optionally the prior record linkage via governance
review — follows it (THREAT_MODEL TP-04). The economics: whitewashing is
paying the entire Sybil entry cost again to reset a number that only recovers
at ~30-day half-life anyway.

### 4.3 Transient failure forgiveness vs. persistent failure patterns

The model distinguishes *event* from *pattern*: a divergence dispute, an
uptime gap, or a latency spike enters as a single decayed event; the same
event recurring above a threshold rate (proposal: ≥ 3 same-class events
within 2 half-lives) is additionally published as a **pattern flag** — a raw
metric displayed as-is ("3 accounting-divergence disputes in 45 days") that
consumers (clients' path-selection policies, explorers) may treat more
harshily than the raw EMA implies. Rationale: EMAs forgive transients well
but can under-respond to slow-burn degradation; the pattern flag makes
persistence visible without inventing a second secret score.

## 5. Publication and verifiability

The reputation feed (`reputation/feed/v1`, marketplace/explorer endpoints
E7/E26) publishes **signed, versioned records**: {provider_id,
algorithm_version, period, raw signal counters (§2), composite score,
parameters_used, input_record_digests, ML-DSA-65 feed signature}. Records are
replayable: any third party recomputes score from the input digests and
published algorithm version and must get the identical value — the
explorer's verifiability statement ([ARCHITECTURE.md §3.19](../architecture/ARCHITECTURE.md))
applies to reputation exactly as to settlement. Feed outage degrades
consumers to last-known cached records with explicit staleness display
([ARCHITECTURE.md §3.14](../architecture/ARCHITECTURE.md)); there is no
"compute a fresh score on the fly" fallback, because an unsignable
fresh-looking number is indistinguishable from a fabricated one.

## 6. Display contract (what the client UI shows)

Raw metrics **first**, composite optional and always explained — never a
single opaque number:

| Display element | Source | Rendering rule |
|---|---|---|
| Uptime % (trailing 30 d, with window note) | §2.5 | "no data" when no declared window; corroboration status shown |
| Median / p95 latency per region (trailing 7 d) | §2.2 | Only region-week buckets above the k-anonymity floor |
| Dispute rate (filed / upheld, trailing 90 d) | §2.3 | Linked to dispute records |
| Slash count (by offense class) | §2.4 | Linked to evidence refs (E29) |
| Verified-session count (trailing 90 d) | §2.1 | Counter only |
| Composite score (optional) | §3 | Only alongside the raw metrics, the algorithm version, and a plain-language explanation of what the number is and is not |

`min_reputation` filtering in search (E1) operates on the signed record's
composite (or raw counters where a surface chooses raw-only mode), and any
reputation value rendered anywhere must link to the signed record and its
algorithm version ([EXPLORER_MARKETPLACE_SPEC.md §2.1](../web/EXPLORER_MARKETPLACE_SPEC.md)).
A provider with null score appears in results with "no reputation data",
not filtered out by default — hiding new providers would make the
cold-start problem invisible rather than solved.

## 7. Honest limits — what is NOT solved

1. **Cold-start problem.** New providers have no reputation, and no design
   makes unverifiable history appear. The v0.1 posture is honest absence
   (null score, visible "new provider" state) plus structural help: stake
   tier and CAPS ([STAKING_SPEC.md §2](STAKING_SPEC.md)) are verifiable
   from day one, and low-stakes early traffic (the client's own policy)
   lets honest providers bootstrap. We do not claim this "solves"
   cold-start; it makes it survivable and honest.
2. **Cross-provider correlation.** A provider that is bad *together with*
   its operator cluster (shared hosting, shared wallet) is only partially
   captured by cluster tags; rigorous cross-provider collusion scoring
   (beyond the TP-04 heuristics) is out of scope for v0.1 and tracked as an
   open research question ([THREAT_MODEL.md TP-06](../security/THREAT_MODEL.md)
   accepted residual).
3. **Score migration across formula changes.** When the algorithm version
   changes (governance-adjusted weights, half-life), the feed recomputes
   from the **raw signals** and publishes both old-version and new-version
   records for at least one full half-life overlap (30 days), so consumers
   can compare and no provider's score silently jumps. This bounds — but
   does not eliminate — the transitional gaming window (an operator may
   time behavior to the formula it prefers).
4. **Privacy of reputation inputs.** Settlement-derived counters are public
   by nature (TB-05, [SETTLEMENT_SPEC.md §9](SETTLEMENT_SPEC.md)): a
   provider's session counts and dispute counts are visible on-chain in
   aggregate. Reputation does not add user-level data, but it cannot subtract
   what settlement already exposes.
5. **Adversarial latency sampling.** A provider with good peering can look
   fast to in-region probes while degrading selected traffic (TN-03:
   selective dropping cannot be distinguished from congestion with
   certainty); the latency signal is statistical evidence, never proof.

## 8. Constants summary (v1 proposals, governance-adjustable)

| Constant | Value | Rationale |
|---|---|---|
| EMA window | last 500 verified sessions or 90 d | Binds both volume-heavy and quiet providers |
| Decay half-life | 30 days | Forgives transients within ~2 weeks; punishes persistence within ~2 half-lives |
| Composite weights | 0.40 / 0.20 / 0.15 / 0.15 / 0.10 | Outcome is primary; no signal class dominates |
| Latency sample cadence | 1 per 10 s, opt-in | Negligible overhead; k-anonymity floor does the privacy work |
| k-anonymity floor (latency buckets) | n ≥ 20 per region-week | No per-user timeline derivable |
| Self-report corroboration weight | 0.25 | Self-attestation alone is weak evidence |
| Session-value weight cap | 3× median | Anti-dust and anti-whale |
| Pattern-flag threshold | ≥ 3 same-class events / 2 half-lives | Persistence visible without a second secret score |
| Dispute filing limit | 1 open per wallet-provider pair | Anti mass-filing |
| Formula-change overlap | ≥ 30 days dual publication | Auditable migration |

---

*Companion documents: [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md) (outcome
signals), [STAKING_SPEC.md](STAKING_SPEC.md) (slashing history and stake
weighting), [DISCOVERY_SPEC.md](DISCOVERY_SPEC.md) (liveness corroboration
and cluster tags). This document is v0.1-draft; the software it describes
does not exist, and no reputation value in it is real data.*
