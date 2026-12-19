# STV Staking & Slashing Specification

**Status:** v0.1-draft — design documentation for software that does not exist yet. Nothing in this document is deployed, running, or authorized for mainnet. **Date:** 2026-12-19.
**Document:** `docs/protocol/STAKING_SPEC.md`
**Plane:** Settlement plane ([ARCHITECTURE.md §2.3](../architecture/ARCHITECTURE.md), subsystem 3.9 "Staking").
**Companion specs:** [TOKENOMICS.md](../tokenomics/TOKENOMICS.md) (tiers, emission schedule, immutables), [ECONOMICS.md](../tokenomics/ECONOMICS.md) (reward gating, insurance reserve), [THREAT_MODEL.md](../security/THREAT_MODEL.md) (TP-02/TP-03/TP-04/TB-02), [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md) (settlement events feeding slashes), [REPUTATION_SPEC.md](REPUTATION_SPEC.md) (reputation events feeding slashes), [DISCOVERY_SPEC.md](DISCOVERY_SPEC.md) (stake-gated registration).

> **Draft notice.** Every constant (timelocks, penalty percentages, evidence
> requirements) is a normative proposal open to review before v1.0, quoted
> exactly from the tokenomics documents where it comes from them. This is
> design documentation, not deployed software.

---

## 1. The one rule this document exists to state

**Stake is collateral, not a traffic guarantee.** A stake is slashable
collateral backing honest service; it is *not* a queue position, *not* a
yield promise, and *not* an entitlement to a fixed share of user traffic or
rewards ([TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md): "Staking secures
service quality, not traffic"). A higher tier signals capacity commitment and
takes on more collateral risk; routing decisions remain performance- and
policy-based. This statement is normative: no client, explorer, or
marketplace surface may render tier as anything other than "collateral
bound" ([EXPLORER_MARKETPLACE_SPEC.md §2.1](../web/EXPLORER_MARKETPLACE_SPEC.md)
attributability rule; E8 renders stake tier as a fact, never as a rank).

## 2. Tiers and capacity caps

Tier amounts are quoted exactly from [TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md)
(initial proposals, governance-adjustable with timelock):

| Tier | Stake (STV) | % of max supply | % of rewards pool | CAPS: max advertised bandwidth | CAPS: max concurrent sessions |
|---|---:|---:|---:|---:|---:|
| Starter | 100 | 0.000476% | 0.001190% | 100 Mbit/s | 250 |
| Verified | 500 | 0.002381% | 0.005952% | 500 Mbit/s | 1,500 |
| Professional | 2,500 | 0.011905% | 0.029762% | 2,500 Mbit/s | 8,000 |
| Enterprise | 10,000 | 0.047619% | 0.119048% | 10,000 Mbit/s | 32,000 |

Notes on the CAPS columns (this spec's proposals, not tokenomics quotes):

- CAPS are **enforced at the discovery layer**
  ([DISCOVERY_SPEC.md §6.1](DISCOVERY_SPEC.md)): a record declaring above its
  tier's cap is rejected at submission (E18), not merely flagged. Rationale
  for the ratios: advertised bandwidth is capped at 1 Mbit/s per 1 STV and
  concurrent sessions at 2.5 sessions per STV (Starter) tapering to 3.2
  (Enterprise) — proposals chosen so the collateral at risk always scales
  with the blast radius a node can create, while keeping even the largest
  tier a small fraction of supply (sum of one stake at every tier is 13,100
  STV = 0.062381% of max supply, [TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md)).
- CAPS exist so that declarations are *backed*, never so that stake buys
  rank or traffic ([ARCHITECTURE.md §3.8](../architecture/ARCHITECTURE.md)
  routing is performance-based; ECONOMICS.md §5 concentration note).
- Session counts interact with the transport's node resource bound
  (`MAX_SESSIONS_PER_NODE`, TRANSPORT_SPEC §4.1) — the tier cap is the
  *advertised* ceiling; the node's own configured bound may be lower.

## 3. Stake lifecycle

All state transitions execute through `staking/api/v1` (E22/E23 surface the
provider-scoped paths); every transition is on-chain, PQ-signed (ML-DSA-65
wallet scheme per [THREAT_MODEL.md §5.3](../security/THREAT_MODEL.md)), and
governance-parameterized only through the timelock path.

```
UNSTAKED ──stake──► ACTIVE ──top-up──► ACTIVE(+) ──partial unstake──► ACTIVE(−)
   ▲                   │ │
   │  full unstake     │ └──slash──► SLASHED ──► (funds to reserve) …
   └──(exit timelock)──┤
                       └──revocation/evict──► DEREGISTERED
```

| Operation | Rule (v1 proposal) |
|---|---|
| **Stake / register** | Lock ≥ tier amount + register ML-DSA-65 identity key (E22). Minimum stake to list at all: Starter (100 STV) — registration is stake-gated by design (TP-04). |
| **Top-up** | Additional lock; raising tier applies immediately (more collateral is never a risk to buyers). |
| **Partial unstake** | Allowed down to the current tier's floor at any time, **blocked while a dispute is pending** (E23 returns 4xx with reason; [ARCHITECTURE.md §3.9](../architecture/ARCHITECTURE.md)). Dropping a tier re-clamps advertised CAPS at the next record submission. |
| **Full unstake** | Requires a **14-day exit timelock** (proposal; rationale: one settlement batch cadence + the 14-day dispute window means every payable dispute from the provider's last served session can land before funds leave). Unbonding is additionally blocked by any pending dispute inside the window. |
| **Revocation / slash-and-evict** | Identity compromise (TP-03): deregister + slash per §4; re-registration requires a fresh stake and fresh identity key, so revocation has a real re-entry cost. |

Exit-timelock edge case: a dispute filed on day 13 of the exit window blocks
the release until resolved ([ARCHITECTURE.md §3.9](../architecture/ARCHITECTURE.md)
"unbonding during a pending dispute is blocked by design"); resolution
re-starts a fresh 14-day window only for the disputed amount, not the whole
stake.

## 4. Slashing schedule

Slashing is **slow, evidence-gated, and never instant**: every penalty goes
through the challenge period (claim → evidence → review → timelocked
execution, [ECONOMICS.md §6](../tokenomics/ECONOMICS.md)). Slashed stake
flows to the Security & Insurance Reserve — never to any private party
([TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md)). All offenses must be
objectively provable on-chain or by published cryptographic evidence
([ECONOMICS.md §6](../tokenomics/ECONOMICS.md)).

| # | Offense (provable class) | Evidence | Penalty (v1 proposal) |
|---|---|---|---|
| S-1 | **Proven fake bandwidth** (accounting inflation beyond the ±2% tolerance band, [SETTLEMENT_SPEC.md §4.2](SETTLEMENT_SPEC.md)) | Dual-signed divergence claim + provider records vs. client metered counters | **10% of stake + refund** of the disputed amount to affected users from the frozen escrow; repeat doubling (2nd: 20%, 3rd: 40%, then eviction) |
| S-2 | **Route substitution** (violating the manifest-allowed node set / route_id binding, TRANSPORT_SPEC §5.4) | Signed telemetry hash chains + transcript evidence from 2 independent sessions | **25% of stake**; coordinated farm (≥ 3 nodes) → 100% of each |
| S-3 | **Signature forgery** (fake records under a key the node does not control, or forged client vouchers) | Cryptographic proof of forgery (two valid signatures on conflicting content) | **100% of stake + eviction + re-registration ban pending governance review** — forgery is a protocol-integrity attack, not a service quality issue |
| S-4 | **Service withholding after claim** (F5 in [SETTLEMENT_SPEC.md §7](SETTLEMENT_SPEC.md)) | Voucher chain + keepalive failure record | Escalating: 1st proven: 5%, each repeat ×2 up to 40%, then eviction |
| S-5 | **Identity compromise event** (proven, TP-03) | Revocation marker + forensics trail | Slash-and-evict: remaining stake released only after the 14-day exit window with no follow-on claims |
| S-6 | **Proven no-logs violation** (demonstrated logging, e.g. honeypot attribution, TP-01) | Published attribution evidence | 100% + permanent deregistration — the privacy contract is the product |
| S-7 | **Colluding Sybil cohort** (demonstrably colluding farm occupying circuit positions, TP-04) | Coordination signatures (same staking wallet, same hosting, correlated behavior) + diversity-rule violations | Cohort-wide: 25% each + eviction of the farm |

Escalation rule: penalties for repeated violations double per prior offense
of the same class, capped at 100%; different classes compound. The doubling
function and cap live in the staking contract, not in operator judgment.

**False-accusation protection.** A slashing claim requires **signed records
from 2 independent sources** — for accounting offenses: the client's
metered counters *and* the provider's signed records, or two distinct
clients' divergence claims over the same provider record; for identity
offenses: on-chain markers *and* a signed claim from a second party. A
claim failing the evidence bar is rejected in the evidence period; a
demonstrably fabricated accusation (forged evidence) is itself an S-3-class
offense for the accuser. No penalty executes without the full challenge
period; disputes during infra outage pause rather than expire
([ARCHITECTURE.md §3.9](../architecture/ARCHITECTURE.md)).

## 5. Reward eligibility

Provider rewards are paid **only for genuine, verified service** and only
within the capped, declining emission schedule ([TOKENOMICS.md §3](../tokenomics/TOKENOMICS.md);
year 1 releases 1,260,000 STV = 15% of the 8,400,000 STV pool, declining to
252,000 STV in year 10; cumulative 10-year emission 7,560,000 STV). The
gating chain, restated from [TOKENOMICS.md §5](../tokenomics/TOKENOMICS.md)
with the mechanism each clause maps to:

1. **Genuine-service gating:** a session counts only if the client's
   cryptographic attestation and the provider's signed service record agree
   — i.e. the dual-signed voucher chain settles
   ([SETTLEMENT_SPEC.md §4.2](SETTLEMENT_SPEC.md)).
2. **Settlement agreement:** rewarded volume must match volume paid for or
   escrowed through the payment channel (settlement-consistent completion is
   therefore also the reputation primitive, [REPUTATION_SPEC.md §2.1](REPUTATION_SPEC.md)).
3. **Stake + identity attestation:** reward eligibility requires stake, tier-appropriate
   identity attestation, and a per-provider cap derived from verified
   capacity (the §2 CAPS).
4. **Anomaly pause, fail-closed:** reward claiming is rate-limited and
   cross-checked against attestation metrics; detected anomalies pause
   claiming automatically — pausing can stop emissions but never mint beyond
   caps or move funds to private parties ([TOKENOMICS.md §6](../tokenomics/TOKENOMICS.md)).
5. **Density-based distribution:** within a period, the emission distributes
   across verified service volume pro-rata; no provider is guaranteed any
   share ([TOKENOMICS.md §5.4](../tokenomics/TOKENOMICS.md)).

**No APY promises.** The protocol defines no APY, no implied APY, and no
target return on stake ([TOKENOMICS.md §5.3](../tokenomics/TOKENOMICS.md)).
As emissions decline and/or verified supply grows, per-provider reward
density falls. Any third party computing or advertising an APY figure
misrepresents the protocol; the protocol itself never will. A provider whose
business case requires perpetual emissions is not a viable participant
([ECONOMICS.md §5](../tokenomics/ECONOMICS.md) reduced-emissions note).

Unclaimed rewards carry a 12-month claim window from the earning period,
then revert to the Provider Rewards continuation reserve — never to the
team, treasury, or any private party ([TOKENOMICS.md §8](../tokenomics/TOKENOMICS.md)).

## 6. Governance-adjustable vs. immutable

**Governance-adjustable, with timelock** (proposal → impact analysis →
vote → timelock, [TOKENOMICS.md §6](../tokenomics/TOKENOMICS.md)):
staking tier amounts; the §2 CAPS; the §4 penalty percentages (within a
floor of 10% for S-1-class and a ceiling of 100% overall); the 14-day exit
timelock (floor: 7 days, so the dispute window is never bypassable); the
emission schedule shape (only within the 8,400,000 STV cap and a
non-increasing cumulative path); revenue-split percentages (only with the
Provider share never below 85%, no bucket negative).

**Immutable — excluded from governance, enforced fail-closed in contract
code** ([TOKENOMICS.md §1.1/§7](../tokenomics/TOKENOMICS.md)):
the 21,000,000 STV maximum supply; the 8,400,000 STV provider-reward pool
cap. A mint/release that would exceed the cap reverts regardless of who
calls it or with what approval; no mechanism exists to exceed max supply,
and any proposal requiring it is invalid by construction.

## 7. Sybil economics (what N fake nodes cost)

The design's Sybil claim is modest and quantitative: **identities cost
linearly**, not logarithmically (THREAT_MODEL TP-04).

Cost model for running N fake nodes under this spec (all terms per node):
stake S ≥ 100 STV (Starter floor, §2) + identity cost I (registered ML-DSA-65
key + on-chain registration) + hosting H. A farm of N nodes costs `N × (S + I + H)`
before it earns anything. What the farm gets per node: a capacity cap it
cannot exceed (100 Mbit/s / 250 sessions at Starter), a reputation that
starts cold ([REPUTATION_SPEC.md §7](REPUTATION_SPEC.md) cold-start), and
path-selection diversity rules that prevent two farm nodes from occupying
one circuit (TP-04). So N fake nodes do not buy N× routing leverage; they
buy N× *presence* at N× cost.

**When it is still profitable — stated honestly:** a Sybil farm is rational
when (a) the value of correlation leverage (entry+exit positions on one
circuit, TP-06) exceeds the staked cost, or (b) governance voting weight is
worth more than stake opportunity cost (TB-02). The design raises cost three
ways: stake is real collateral slashable as a cohort (S-7); whitewashing a
slashed identity means paying S + I again with reputation reset to cold
([REPUTATION_SPEC.md §5](REPUTATION_SPEC.md)); and a patient attacker with
resources exceeding total honest stake can win any stake-based game by
definition ([THREAT_MODEL.md TB-02 residual](../security/THREAT_MODEL.md) —
economic security is probabilistic; the design makes the attack slow,
visible, and expensive, not impossible). No figure in this section is a
market price; STV has no market and this is design documentation.

## 8. Constants summary (v1 proposals)

| Constant | Value | Source |
|---|---|---|
| Tier stakes | 100 / 500 / 2,500 / 10,000 STV | [TOKENOMICS.md §4](../tokenomics/TOKENOMICS.md) (quote) |
| Max supply / reward pool cap | 21,000,000 / 8,400,000 STV | [TOKENOMICS.md §1.1/§7](../tokenomics/TOKENOMICS.md) (immutable) |
| Exit timelock | 14 days | this spec §3 (proposal) |
| Dispute-window block on unstake | full window | E23 / ARCHITECTURE §3.9 |
| Fake-bandwidth penalty | 10% + refund, doubling | this spec §4 (proposal) |
| Route substitution | 25%; farm 100% | this spec §4 (proposal) |
| Forgery | 100% + eviction | this spec §4 (proposal) |
| Evidence bar | 2 independent signed sources | this spec §4 / [SETTLEMENT_SPEC.md §8](SETTLEMENT_SPEC.md) |
| CAPS ratios | 1 Mbit/s per STV; 2.5–3.2 sessions per STV | this spec §2 (proposal) |
| Reward claim window | 12 months, then reserve reversion | [TOKENOMICS.md §8](../tokenomics/TOKENOMICS.md) (quote) |

---

*Companion documents: [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md) (settlement
events that trigger S-1/S-4), [REPUTATION_SPEC.md](REPUTATION_SPEC.md)
(reputation events that trigger reviews), [DISCOVERY_SPEC.md](DISCOVERY_SPEC.md)
(stake-gated registration and CAPS enforcement). This document is v0.1-draft;
the software it describes does not exist, and nothing here is an APY, yield,
price, or profitability promise.*
