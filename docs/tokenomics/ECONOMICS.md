# STV Economics

**StarsVPN (STV) — decentralized post-quantum VPN network and bandwidth marketplace**
**Document class:** economic and payment-flow specification. **Status:** initial proposal. **Companion artifacts:** [`TOKENOMICS.md`](TOKENOMICS.md) (supply, allocation, vesting, staking), [`simulation_output.txt`](simulation_output.txt) (machine-generated scenario output).

> **Honesty disclaimer.** This document defines how value flows through the
> StarsVPN marketplace. It does not promise yield, profitability, token
> price appreciation, or any APY. All scenario figures are outputs of a
> labeled model under explicit engineering assumptions — they are not
> forecasts and not market data. Users pay for connectivity and are never
> required to hold or speculate on STV.

## 1. Revenue Split Mechanics

### 1.1 The split

Service revenue is divided as follows (fixed by the master directive;
percentages are governance-adjustable only within the limits stated in
TOKENOMICS.md Section 6):

| Bucket | Share |
|---|---:|
| Provider | 85% |
| Protocol Treasury | 7% |
| Validators | 3% |
| Security & Insurance Reserve | 3% |
| Ecosystem Incentives | 2% |
| **Total** | **100%** |

### 1.2 Calculation basis (precise definition)

The split applies to **Net Settleable Revenue (NSR)**, defined exactly as:

```
G  = Gross Service Revenue    = Σ (billable GB delivered) × (price per GB),
     summed over all settled sessions in the settlement window
X  = External Settlement Cost = fees charged by parties outside the protocol
     (payment processors, stablecoin/on-ramp rails, exchange withdrawal fees,
     acquiring costs for fiat cards) for converting and moving user payments
N  = Net Settleable Revenue   = N = G − X
```

The 85/7/3/3/2 split is applied to **N**, not to G. Rationale: the protocol
must never split money it never received; external payment fees are a cost
of collection, borne proportionally by all buckets rather than silently
deducted only from providers. Native STV or in-escrow stablecoin payments
that incur no external fee have X = 0 for that share of billings, so N = G
for that share and the split applies to the full amount. The settlement
contract computes G, X, and N per settlement batch and publishes all three
on-chain, so the split basis is auditable rather than asserted.

Concretely: if a batch settles $250,000.00 of gross billings (G) and
external rails charged $5,000.00 (X, 2.0% of gross — **assumed**), then
N = $245,000.00 and the buckets receive 85/7/3/3/2 of $245,000.00:
$208,250.00 to providers, $17,150.00 to the treasury, $7,350.00 to
validators, $7,350.00 to the security & insurance reserve, and $4,900.00 to
ecosystem incentives (all printed in `simulation_output.txt`, MODERATE
scenario). The provider share is distributed to the providers who actually
delivered the settled traffic, pro-rata by their verified delivered and
paid-for volume in the batch.

## 2. Payment Flow Architecture

The payment design never places an on-chain transaction per packet. The
flow has four stages:

1. **Escrow (on-chain, once per funding).** The user opens a session
   funding escrow by locking a fixed amount (stablecoin or STV) for a
   specific provider or provider set. **Before service starts, the client
   displays the maximum possible charge** — the escrow amount itself is the
   hard ceiling: the protocol can never charge the user more than what the
   user locked, and any settlement exceeding the escrow is invalid.
   Per-unit pricing and the session cap are signed by both parties into the
   session terms.
2. **Streaming micropayments (off-chain).** During the session, the client
   emits signed payment-channel vouchers at fixed intervals (e.g. every
   N MB delivered), each incrementing the cumulative authorized amount.
   Vouchers are accumulated by the provider and verified against the
   session attestation counters; **no blockchain transaction occurs during
   traffic delivery**.
3. **Batch settlement (on-chain, periodic).** Providers submit accumulated
   voucher chains in batches (target cadence: daily per provider). The
   settlement contract verifies signatures, session attestations, and
   volume accounting, then computes G, X, N for the batch, applies the
   Section 1 split, and moves funds from escrow to the provider's claimable
   balance and to the protocol buckets.
4. **Escrow expiry, refunds, disputes.** Unused escrow **expires back to
   the user automatically** (default: 30 days after session end, parameter
   governed with timelock). Users can dispute a settled batch within a
   dispute window by presenting the attestation trail; disputed amounts are
   frozen in the Security & Insurance Reserve until resolved. Providers
   cannot settle more than the user authorized; users cannot dispute
   amounts they signed vouchers for, except on provable attestation
   mismatch.

**Replay and idempotency requirements.** Every voucher carries
(session_id, provider_id, nonce, cumulative_amount) and is invalid unless
the nonce strictly exceeds the previous accepted nonce for that session —
a replayed or stale voucher cannot increase the authorized amount.
Settlement operations are idempotent by (batch_id, provider_id): resubmitting
the same batch (or a subset of already-settled vouchers) must produce no
additional transfer. Batch settlement is only accepted once; a duplicate
submission with the same batch_id returns the first result rather than
paying twice. Refunds are idempotent by (session_id, user). These rules are
enforced in the settlement contract, not by policy documents.

## 3. Demand Scenarios (All Inputs Are Assumptions)

The three scenarios below are **engineering assumptions chosen to exercise
the model** — they are not market forecasts, not benchmarks, and not claims
about achievable volumes or prices. Prices are assumed to decline as
volume scales (bulk economics); the external settlement cost is assumed at
2.0% of gross in all scenarios. All outputs are printed in
`simulation_output.txt` Section 5.

### 3.1 LOW — assumed 5,000,000 GB/month at an assumed $0.012/GB

| Line | Value |
|---|---:|
| Gross monthly service revenue G (assumption × assumption) | $60,000.00 |
| External settlement cost X (assumed 2.0% of G) | $1,200.00 |
| **Net Settleable Revenue N = G − X** | **$58,800.00** |
| Provider (85% of N) | $49,980.00/month — $599,760.00 annualized |
| Protocol Treasury (7%) | $4,116.00/month — $49,392.00 annualized |
| Validators (3%) | $1,764.00/month — $21,168.00 annualized |
| Security & Insurance Reserve (3%) | $1,764.00/month — $21,168.00 annualized |
| Ecosystem Incentives (2%) | $1,176.00/month — $14,112.00 annualized |

### 3.2 MODERATE — assumed 25,000,000 GB/month at an assumed $0.010/GB

| Line | Value |
|---|---:|
| Gross monthly service revenue G | $250,000.00 |
| External settlement cost X (assumed 2.0% of G) | $5,000.00 |
| **Net Settleable Revenue N = G − X** | **$245,000.00** |
| Provider (85% of N) | $208,250.00/month — $2,499,000.00 annualized |
| Protocol Treasury (7%) | $17,150.00/month — $205,800.00 annualized |
| Validators (3%) | $7,350.00/month — $88,200.00 annualized |
| Security & Insurance Reserve (3%) | $7,350.00/month — $88,200.00 annualized |
| Ecosystem Incentives (2%) | $4,900.00/month — $58,800.00 annualized |

### 3.3 HIGH — assumed 100,000,000 GB/month at an assumed $0.008/GB

| Line | Value |
|---|---:|
| Gross monthly service revenue G | $800,000.00 |
| External settlement cost X (assumed 2.0% of G) | $16,000.00 |
| **Net Settleable Revenue N = G − X** | **$784,000.00** |
| Provider (85% of N) | $666,400.00/month — $7,996,800.00 annualized |
| Protocol Treasury (7%) | $54,880.00/month — $658,560.00 annualized |
| Validators (3%) | $23,520.00/month — $282,240.00 annualized |
| Security & Insurance Reserve (3%) | $23,520.00/month — $282,240.00 annualized |
| Ecosystem Incentives (2%) | $15,680.00/month — $188,160.00 annualized |

Each scenario's bucket sum is verified in code to equal N exactly
(`CHECK: all scenario bucket sums equal NSR exactly -> PASS`).

## 4. Provider Economics View (No Profitability Promise)

The model also computes an illustrative **reference provider** assumed to
deliver 500,000 GB/month with an assumed operating cost (bandwidth plus
hosting) of $0.002/GB. Opex is **entered by the provider**; the protocol
never asserts a provider's true cost or margin. The net figure below is a
formula output under those assumptions, **not a profitability promise**.

| Line (all scenario inputs are assumptions) | LOW | MODERATE | HIGH |
|---|---:|---:|---:|
| Gross billings to its users | $6,000.00 | $5,000.00 | $4,000.00 |
| NSR basis for its traffic (− 2.0% assumed external fees) | $5,880.00 | $4,900.00 | $3,920.00 |
| Provider gross earnings (85% of NSR) | $4,998.00 | $4,165.00 | $3,332.00 |
| Protocol-side fees on its traffic (15% of NSR) | $882.00 | $735.00 | $588.00 |
| Assumed opex entered by provider ($0.002/GB × 500,000 GB) | $1,000.00 | $1,000.00 | $1,000.00 |
| Net estimate (gross − opex) | $3,998.00 | $3,165.00 | $2,332.00 |

Note what the table actually shows: at fixed opex and volume, the
reference provider's gross earnings fall as the assumed market price
declines. Providers must run their own numbers against their own bandwidth
costs; the protocol guarantees settlement mechanics, never margins.

## 5. Stress Cases and Mitigation Design

- **Token price volatility.** Service pricing and settlement run in
  stablecoin or fiat-pegged terms; STV-denominated prices are re-quoted
  from a governance-set feed. Providers' revenue is therefore largely
  decoupled from STV price; emissions are denominated in STV (a fixed,
  capped quantity), so reward *value* varies with price but reward
  *quantity* is bounded by the schedule. No stabilization fund that mints
  or sells tokens is used to defend a price level.
- **Stablecoin settlement.** Escrow, vouchers, and settlement natively
  support stablecoins; STV is used for staking and governance, not forced
  as the payment medium. Risk (depeg, censorship of a rail) is mitigated by
  supporting multiple settlement assets and by the fact that no user is
  required to hold STV to buy connectivity.
- **Reduced liquidity.** Protocol-owned liquidity (735,000 STV deployed at
  TGE, TOKENOMICS.md Section 2.5) provides a baseline; vesting calendars
  avoid concentrated unlock cliffs; the emission schedule declines
  smoothly. No protocol action promises or manufactures liquidity.
- **Provider concentration.** Routing is performance-based, not
  stake-entitlement-based (stakes are collateral, not traffic guarantees);
  per-provider volume caps and reward caps derived from verified capacity
  prevent any single provider from dominating rewards; anomaly detection
  flags concentration growth for governance review.
- **High bandwidth cost.** The reference-provider table above exists to
  make the failure mode explicit: if a provider's $/GB cost exceeds its
  effective $/GB earnings, it operates at a loss and should exit or
  re-price. The protocol's role is transparent unit economics and
  low-overhead settlement (batched, off-chain per-packet), not margin
  support.
- **Market downturn (demand contraction).** Fixed costs (validators,
  settlement) are small by design; the LOW scenario (assumed
  $58,800.00/month NSR) still funds all buckets mechanically — the split
  is proportional, so the protocol scales down without existential cliff.
  Treasury spending caps force reserves to be managed as multi-year
  resources.
- **Treasury shortfall.** The treasury's 7% share is proportional to
  revenue, so it shrinks with demand; its spending is capped at
  131,250 STV/quarter (TOKENOMICS.md Section 2.4), forcing long-horizon
  budgeting. The mitigation is structural: capped spending, declining
  emission obligations, and revenue-based funding rather than reliance on
  token issuance.
- **Reduced emissions (post-schedule decline).** Rewards are supplementary
  to service revenue, never a substitute for it: the provider's primary
  income is the 85% NSR share. As emissions decline (Section 3 of
  TOKENOMICS.md), the model's provider economics do not depend on reward
  value; providers whose business case requires perpetual emissions are
  not a viable participant, and the design states this plainly.

## 6. Disputes, Slashing, and the Insurance Reserve

The Security & Insurance Reserve (3% of NSR, plus the 630,000 STV Security
& Research bucket) holds: (a) frozen disputed amounts during the dispute
window; (b) payouts for provable protocol failures (e.g. settlement bugs
leading to user loss, within a governance-defined coverage policy); and
(c) slashed stake from provable provider misconduct (attestation
falsification, traffic inflation). Slashable events must be objectively
provable on-chain or by published cryptographic evidence; the dispute path
is: user/provider files claim → evidence period → governance or committee
review → payout or rejection, all subject to the same timelock discipline.
The reserve is never a bonus pool for any party.

## 7. Buyback and Burn Policy

Buybacks are **optional, transparent, and revenue-based only**. The
protocol may, by explicit timelocked governance vote per action, use part
of the treasury's NSR-denominated revenue share to purchase STV on the open
market and burn it. Constraints: (a) buybacks are funded **only** from
realized service revenue, never from treasury token sales or new
issuance — issuance is impossible by the max-supply cap; (b) every buyback
is announced before execution with amounts, venues, and budgets published,
and executed after the timelock; (c) buybacks may be paused or abandoned at
any time with no obligation to continue; (d) no buyback is ever used to
support, target, or promise a price level, and no periodic buyback
"commitment" exists — each is a discrete, vote-funded action. Burned tokens
reduce circulating supply only; the 21,000,000 STV maximum supply cap is
unaffected.

---

*Every quantitative figure in this document is printed by
`scripts/tokenomics_model.py` and captured in `simulation_output.txt`.
Scenario inputs are explicit engineering assumptions, not market data.
Nothing here is an APY, yield, price, or profitability promise.*
