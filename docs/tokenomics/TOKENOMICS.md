# STV Tokenomics

**StarsVPN (STV) — decentralized post-quantum VPN network and bandwidth marketplace**
**Document class:** token design specification. **Status:** initial proposal. **Companion artifacts:** [`ECONOMICS.md`](ECONOMICS.md) (revenue and payment mechanics), [`simulation_output.txt`](simulation_output.txt) (machine-generated verification and scenario output).

> **Honesty disclaimer (applies to this entire document).** Nothing in this
> document is an offer, a financial promotion, or a promise of yield,
> profitability, or price appreciation. STV is a utility token used to
> coordinate a bandwidth marketplace. Provider rewards are paid **only** for
> genuine, verified service. No APY is defined, implied, or guaranteed at
> any point. Users can pay for connectivity **without being forced to hold or
> speculate on STV**; every scenario figure in the companion simulation is a
> labeled engineering assumption, not a market forecast.

## 1. Supply and Allocation

### 1.1 Maximum supply

The maximum supply of STV is **exactly 21,000,000 STV**. There is no
inflation mechanism, no mining tail emission, and no discretionary minting
path beyond this cap. The emission and allocation invariants are enforced as
follows, in order of decreasing rigidity:

1. **Protocol-level immutability (where possible).** The total-supply
   constant and the reward-pool cap (8,400,000 STV) are encoded in the
   reward and treasury contracts as hard bounds. Contracts that meter
   provider rewards **fail closed**: a mint/release call that would push
   lifetime emissions above the pool cap reverts, regardless of who calls
   it or with what governance approval. The max-supply constant itself is
   excluded from the set of governance-adjustable parameters (Section 7).
   Where the underlying chain does not support true immutability (e.g. no
   immutable upgrade pattern), the cap is enforced by the most restrictive
   mechanism available: a non-upgradeable reward contract, a hard cap
   constant, and denial of any admin mint function.
2. **Emission cap invariant, continuously tested.** The reference model
   (`scripts/tokenomics_model.py`) asserts after every simulated year that
   cumulative emissions never exceed the 8,400,000 STV pool; the run captured
   in `simulation_output.txt` prints `PASS` for each check.

### 1.2 Initial allocation (verified)

The table below is fixed by the program master directive. Every figure was
computed and verified by code, not by hand: the model prints

```
CHECK: allocation sum = 21,000,000 STV (required 21,000,000) -> PASS
CHECK: allocation percent sum = 100.0% (required 100.0%) -> PASS
```

| Bucket | Share | STV |
|---|---:|---:|
| Provider Rewards | 40.0% | 8,400,000 |
| Ecosystem & Community | 15.0% | 3,150,000 |
| Treasury | 15.0% | 3,150,000 |
| Team & Contributors | 12.0% | 2,520,000 |
| Early Community | 10.0% | 2,100,000 |
| Liquidity | 5.0% | 1,050,000 |
| Security & Research | 3.0% | 630,000 |
| **TOTAL** | **100.0%** | **21,000,000** |

The **Provider Rewards bucket is an emission pool with a hard cap of
8,400,000 STV**, not a schedule of promises. It can only ever be spent on
rewards for genuine verified service (Section 5) and only within the
emission schedule (Section 3); the cap is enforced by contract, and any
long-term reward schedule must sum to ≤ 8,400,000 STV, forever.

## 2. Vesting Policy Design (Initial Proposal)

Vesting parameters are **initial proposals**; they are governance-adjustable
within the constraints of Section 7 (adjustments require a successful vote
plus the timelock). All STV amounts below come from the verified allocation
table above and the printed vesting section of `simulation_output.txt`.

| Group | Amount (STV) | Proposed mechanism |
|---|---:|---|
| Team & Contributors | 2,520,000 | 12-month cliff, then 36-month linear vesting |
| Early Community | 2,100,000 | 50% claimable at TGE via verified claim window, 50% linear over 12 months |
| Ecosystem & Community | 3,150,000 | Grant-based, governance-approved, capped at 1/48 of bucket per month |
| Treasury | 3,150,000 | Governance + timelock, quarterly budget capped at 1/24 of bucket |
| Liquidity | 1,050,000 | 70% at TGE for protocol-owned liquidity, 30% over 12 months |
| Security & Research | 630,000 | 50% milestone-based bounty/audit reserve, 50% linear over 36 months |
| Provider Rewards | 8,400,000 | No vesting; released per emission schedule, gated on genuine verified service |

### 2.1 Team & Contributors — 2,520,000 STV

A 12-month cliff followed by 36-month linear vesting (fully vested at month
48). Monthly vesting after the cliff is 70,000 STV
(2,520,000 / 36 = 70,000 STV per month, exact). Nothing is unlocked at
month 12 other than the first linear tranche; at month 24, cumulative
unlocked is 840,000 STV (33.3% of the bucket). The 12-month cliff means no
insider tokens are liquid during the earliest protocol-support window, and
the long linear tail (36 months) limits quarterly sell-side pressure from
this bucket. Advisors, if added by governance, draw from this bucket by
explicit grant with the same or stricter schedule (no more favorable terms
than the team's).

### 2.2 Early Community — 2,100,000 STV

Fifty percent (1,050,000 STV) is claimable at token generation via an
anti-sybil-verified claim window; the remaining 1,050,000 STV vests linearly
over 12 months at 87,500 STV per month. The claim window runs for 12 months;
unclaimed amounts do not remain callable forever — see Section 8 for the
unclaimed-rewards policy. Early community allocation rewards historical
contributions (testnet participation, early feedback, content) and is **not**
an airdrop promise to future users; it is a fixed-size bucket, fully
enumerated at TGE.

### 2.3 Ecosystem & Community — 3,150,000 STV

Released as governance-approved grants only (developer grants, integrations,
regional community programs, documentation and education). A deployment-pace
cap of 1/48 of the bucket per month (65,625 STV/month average) implies a
minimum 4-year deployment horizon even if governance approves the maximum
every month. The cap is a **rate limiter**, not a target: in any month the
grants program may deploy less or nothing. Unused capacity does not roll
over into faster future spending; the cap applies to each month
independently.

### 2.4 Treasury — 3,150,000 STV

The treasury has **no calendar vesting**; it is governed by the timelocked
budget process in Section 7, with a quarterly spending cap of 1/24 of the
bucket (131,250 STV per quarter), implying a minimum 6-year horizon at the
cap. Treasury STV funds protocol development, audits, and operational costs.
The treasury also receives the 7% protocol share of service revenue
(see ECONOMICS.md); revenue-based funding, not token sale, is the intended
long-term funding model.

### 2.5 Liquidity — 1,050,000 STV

Seventy percent (735,000 STV) is deployed at TGE as protocol-owned liquidity
and for contracted market making on permissionless exchanges; the remaining
315,000 STV is released linearly over 12 months (26,250 STV/month) for
listing operations and liquidity maintenance. Protocol-owned liquidity is
held by the protocol treasury contract, not by any private party; any change
to liquidity venues or market-making counterparties is a timelocked
governance decision with published contracts.

### 2.6 Security & Research — 630,000 STV

Fifty percent (315,000 STV) is a milestone-based reserve for audits, external
security reviews, and bounties — released only when a verified milestone is
delivered (e.g. completed audit report published), never on a calendar.
The other 315,000 STV vests linearly over 36 months (8,750 STV/month) for
ongoing research grants (post-quantum cryptography research, protocol
performance work). This bucket backs the Security & Insurance Reserve
described in ECONOMICS.md.

### 2.7 Provider Rewards — 8,400,000 STV

Provider rewards have no vesting in the ordinary sense; they are **earned,
not granted**. Release is metered by the emission schedule in Section 3 and
gated on genuine verified service (Section 5). The 8,400,000 STV cap is
absolute: no governance action, emergency action, or contract upgrade may
increase it (Section 7 lists what governance can and cannot change).

## 3. Provider Reward Emission Schedule (Initial Proposal)

The schedule is a linearly declining release across 10 years: year 1
releases 15% of the pool (1,260,000 STV), declining by 112,000 STV per year
to 3% of the pool (252,000 STV) in year 10. Cumulative 10-year emissions are
7,560,000 STV (90.0% of the pool); the remaining 840,000 STV (10.0%) is a
**post-year-10 continuation reserve** that can only be activated by
governance vote plus timelock (Section 7), and only for continued
genuine-service rewards.

| Year | Emission (STV) | % of pool | Monthly avg (STV) | Cumulative (STV) | Cum. % of pool |
|---:|---:|---:|---:|---:|---:|
| 1 | 1,260,000 | 15.00% | 105,000 | 1,260,000 | 15.00% |
| 2 | 1,148,000 | 13.67% | 95,666 | 2,408,000 | 28.67% |
| 3 | 1,036,000 | 12.33% | 86,333 | 3,444,000 | 41.00% |
| 4 | 924,000 | 11.00% | 77,000 | 4,368,000 | 52.00% |
| 5 | 812,000 | 9.67% | 67,666 | 5,180,000 | 61.67% |
| 6 | 700,000 | 8.33% | 58,333 | 5,880,000 | 70.00% |
| 7 | 588,000 | 7.00% | 49,000 | 6,468,000 | 77.00% |
| 8 | 476,000 | 5.67% | 39,666 | 6,944,000 | 82.67% |
| 9 | 364,000 | 4.33% | 30,333 | 7,308,000 | 87.00% |
| 10 | 252,000 | 3.00% | 21,000 | 7,560,000 | 90.00% |
| — | **Total** | **90.00%** | — | **7,560,000** | — |
| — | Post-year-10 reserve | 10.00% | — | 840,000 | — |

Key figures from the run: year 1 emission 1,260,000 STV (cumulative
1,260,000); year 5 emission 812,000 STV (cumulative 5,180,000); year 10
emission 252,000 STV (cumulative 7,560,000). Monthly figures are simple
averages (annual emission divided by 12); actual within-year distribution
follows the reward formula in Section 5, not a fixed monthly drip.

The model verifies two invariants every year and prints:

```
CHECK: cumulative 10-yr emission 7,560,000 <= pool 8,400,000 -> PASS
CHECK: max cumulative at any year (7,560,000) never exceeds 8,400,000 -> PASS
```

The declining shape is deliberate: it front-loads bootstrapping liquidity
for the provider side while strictly bounding lifetime supply growth. The
schedule is an **initial proposal** and is governance-adjustable within
these non-negotiable constraints: (a) the cumulative cap of 8,400,000 STV
cannot change; (b) any amended schedule must still never exceed the cap at
any year boundary; (c) amendments take effect only after the timelock.

## 4. Staking Tiers (Initial Proposal)

Staking secures **service quality, not traffic**. A stake is collateral
that can be slashed for provable misconduct; it is **not** a traffic
guarantee, not a queue position, and not a yield promise. A higher tier
signals capacity commitment and takes on more collateral risk; it does not
entitle the holder to a fixed share of user traffic or rewards. Routing
decisions remain performance- and policy-based.

| Tier | Stake (STV) | % of max supply | % of rewards pool |
|---|---:|---:|---:|
| Starter | 100 | 0.000476% | 0.001190% |
| Verified | 500 | 0.002381% | 0.005952% |
| Professional | 2,500 | 0.011905% | 0.029762% |
| Enterprise | 10,000 | 0.047619% | 0.119048% |

The sum of one stake at every tier is 13,100 STV (0.062381% of max supply) —
i.e. even the largest tier is a small fraction of supply, so tier thresholds
do not by themselves create supply concentration. Tier amounts are initial
proposals, adjustable via governance with timelock. Slashable events and
the dispute path that governs them are defined in ECONOMICS.md Section 6;
slashed stake flows to the Security & Insurance Reserve, not to any private
party.

## 5. Reward Model Principles

1. **Genuine verified service only.** Provider rewards are payable only
   against service that the protocol can verify end-to-end: user sessions
   attested by the client, relayed traffic accounted for by the settlement
   layer (payment-channel accounting per ECONOMICS.md), and replay-protected
   (idempotent settlement records). Traffic that cannot be attributed to a
   paying, active session earns nothing.
2. **Anti-fraud dependencies.** The reward formula depends on: (a) session
   attestation — a session counts only if a user client cryptographic
   attestation and the provider's signed service record agree; (b)
   settlement accounting — rewarded volume must match volume paid for or
   escrowed through the payment channel; (c) Sybil resistance — reward
   eligibility requires stake, identity attestation appropriate to tier, and
   a per-provider cap derived from verified capacity; (d) anomaly detection
   — reward claiming is rate-limited and cross-checked against attestation
   metrics, with claims pausing automatically on detected anomalies
   (fail-closed).
3. **No APY promises, ever.** The protocol defines no APY, no implied APY,
   and no target return on stake. Reward amounts depend on verified service
   within a capped, declining emission schedule (Section 3); as emissions
   decline and/or verified supply grows, per-provider reward density falls.
   Any third party computing or advertising an APY figure misrepresents
   the protocol; the protocol itself never will.
4. **Rewards are density-based, not entitlement-based.** Within a period,
   the emission for that period is distributed across verified service
   volume; no provider is guaranteed any share, and the existence of a
   stake tier does not guarantee rewards.
5. **No fabricated profitability.** All published provider economics are
   formula outputs under labeled assumptions (ECONOMICS.md Section 4), with
   the explicit statement that they are not profitability promises.

## 6. Governance-Adjustable Parameters (With Timelock)

Governance may adjust: staking tier amounts; emission schedule shape
**within the 8,400,000 STV cap and a non-increasing cumulative path**;
vesting schedules of unvested tranches of Section 2 (never retroactively
accelerating already-vested tokens); ecosystem grant and treasury spending
within their caps; revenue split percentages (Section 7 of ECONOMICS.md)
within the constraint that the Provider share may not be decreased below
85% nor any bucket made negative; and fees for protocol services.

Every adjustment requires: an on-chain proposal with a written impact
analysis published before the vote; a successful governance vote; and a
timelock delay before execution, during which users and providers can
react (exit stake, close channels, migrate). Emergency actions
(e.g. pausing reward claiming on detected exploits) are limited to
**pausing** mechanisms that fail closed — they can stop emissions but never
mint beyond caps or move funds to private parties.

## 7. Immutability of Max Supply

The 21,000,000 STV maximum supply and the 8,400,000 STV provider-reward
pool cap are **excluded from governance-adjustable parameters**. They are
enforced in contract code as hard bounds with fail-closed checks, and the
reference implementation tests them as invariants in CI
(`simulation_output.txt`, Section 6 — all `PASS`). The docs, the model, and
the contracts all state: **no mechanism exists, or will ever be introduced,
to exceed the 21,000,000 STV maximum supply.** Any proposal that would
require exceeding it is invalid by construction and cannot be executed by
the timelocked governance executor.

## 8. Unclaimed Rewards and Unclaimed Allocations

- **Provider rewards, unclaimed within a period:** remain the property of
  the earning provider (tracked in the settlement layer) with a 12-month
  claim window from the period in which they were earned; after 12 months,
  unclaimed amounts **revert to the Provider Rewards continuation reserve**
  (the same 840,000 STV post-year-10 envelope) for future genuine-service
  rewards — never to the team, treasury, or any private party.
- **Early Community, unclaimed after the 12-month claim window:** reverts
  to the Ecosystem & Community bucket for future community programs, with
  the reversion publicly logged.
- **Ecosystem/Treasury/Security budget, unspent:** remains in its bucket
  under its existing caps; caps never roll over.
- **Dormant channel balances and expired escrows** follow the payment rules
  in ECONOMICS.md (user refunds on expiry; no silent capture).

All reversions are mechanical, logged, and capped by the original 21,000,000
STV supply; nothing in this section creates new tokens.

---

*Every number in this document is either a fixed directive parameter or a
figure printed by `scripts/tokenomics_model.py` and captured in
`simulation_output.txt`. All schedules and tiers are initial proposals
subject to timelocked governance within the stated hard caps. No APY, yield,
price, or profitability is promised anywhere in this document.*
