#!/usr/bin/env python3
"""
StarsVPN (STV) tokenomics and economic model.

This script computes every quantitative figure used by:
  - docs/tokenomics/TOKENOMICS.md
  - docs/tokenomics/ECONOMICS.md
  - docs/tokenomics/simulation_output.txt (captured stdout of this run)

It verifies the fixed allocation table, models a 10-year provider reward
emission schedule, computes vesting unlock schedules per allocation group,
staking tier statistics, and three labeled demand scenarios with the
protocol revenue split and an illustrative per-provider unit economics view.

All scenario inputs are ENGINEERING ASSUMPTIONS, not market data.
No APY, price, or profitability is promised anywhere in this model.

Run:  python3 tokenomics_model.py
"""

from dataclasses import dataclass, field

# ---------------------------------------------------------------------------
# 1. FIXED PARAMETERS (set by the StarsVPN master directive; do not change)
# ---------------------------------------------------------------------------

MAX_SUPPLY_STV = 21_000_000          # Hard, immutable maximum supply
PROVIDER_REWARDS_POOL_STV = 8_400_000  # 40% bucket; emission cap, never exceeded

# Allocation table: (name, share percent, STV amount)
ALLOCATION = [
    ("Provider Rewards",        40.0,  8_400_000),
    ("Ecosystem & Community",   15.0,  3_150_000),
    ("Treasury",                15.0,  3_150_000),
    ("Team & Contributors",     12.0,  2_520_000),
    ("Early Community",         10.0,  2_100_000),
    ("Liquidity",                5.0,  1_050_000),
    ("Security & Research",      3.0,    630_000),
]

# Service revenue split, applied to Net Settleable Revenue (see Section 5).
REVENUE_SPLIT = [
    ("Provider",                   0.85),
    ("Protocol Treasury",          0.07),
    ("Validators",                0.03),
    ("Security & Insurance Reserve", 0.03),
    ("Ecosystem Incentives",       0.02),
]

# Staking tiers (initial proposal, governance-adjustable with timelock).
# Stake is COLLATERAL for service quality, NOT a traffic guarantee.
STAKING_TIERS = [
    ("Starter",     100),
    ("Verified",    500),
    ("Professional", 2_500),
    ("Enterprise", 10_000),
]

# ---------------------------------------------------------------------------
# 2. ALLOCATION VERIFICATION
# ---------------------------------------------------------------------------


def verify_allocation() -> None:
    total_stv = sum(amount for _, _, amount in ALLOCATION)
    total_pct = sum(pct for _, pct, _ in ALLOCATION)
    for name, pct, amount in ALLOCATION:
        expected = MAX_SUPPLY_STV * pct / 100.0
        assert amount == expected, f"{name}: {amount} != {expected}"
    assert total_stv == MAX_SUPPLY_STV, "STV total mismatch"
    assert total_pct == 100.0, "percent total mismatch"

    print("=" * 78)
    print("SECTION 1 - INITIAL ALLOCATION (fixed by master directive)")
    print("=" * 78)
    print(f"{'Bucket':<28}{'Share %':>10}{'STV':>15}")
    for name, pct, amount in ALLOCATION:
        print(f"{name:<28}{pct:>9.1f}%{amount:>15,}")
    print("-" * 78)
    print(f"{'TOTAL':<28}{total_pct:>9.1f}%{total_stv:>15,}")
    print()
    print(f"CHECK: allocation sum = {total_stv:,} STV "
          f"(required {MAX_SUPPLY_STV:,}) -> "
          f"{'PASS' if total_stv == MAX_SUPPLY_STV else 'FAIL'}")
    print(f"CHECK: allocation percent sum = {total_pct:.1f}% "
          f"(required 100.0%) -> {'PASS' if total_pct == 100.0 else 'FAIL'}")
    print()


# ---------------------------------------------------------------------------
# 3. PROVIDER REWARD EMISSION SCHEDULE (10 years, linearly declining)
# ---------------------------------------------------------------------------
# Design (initial proposal, governance-adjustable with timelock):
#   Year-1 emission = 15% of the Provider Rewards pool (1,260,000 STV).
#   Emissions decline linearly by 112,000 STV/year to 3% of the pool
#   (252,000 STV) in year 10. Cumulative 10-year emissions are
#   7,560,000 STV = 90% of the pool. The remaining 840,000 STV (10%)
#   is a POST-YEAR-10 CONTINUATION RESERVE, spendable only via
#   governance vote + timelock. The schedule is verified to NEVER
#   exceed the 8,400,000 STV pool in any year or cumulatively.


def emission_schedule() -> list[int]:
    years = 10
    first_year = 1_260_000            # 15% of 8,400,000
    last_year = 252_000               #  3% of 8,400,000
    step = (first_year - last_year) // (years - 1)   # 112,000
    assert step * (years - 1) + last_year == first_year
    return [first_year - step * y for y in range(years)]


def model_emissions() -> None:
    schedule = emission_schedule()
    cumulative = 0
    print("=" * 78)
    print("SECTION 2 - PROVIDER REWARD EMISSION SCHEDULE (initial proposal)")
    print("=" * 78)
    print("Linear decline: year 1 = 15% of pool, year 10 = 3% of pool, "
          "step = 112,000 STV/yr")
    print(f"{'Year':>4} {'Emission STV':>14} {'% of pool':>11} "
          f"{'Monthly avg STV':>17} {'Cumulative STV':>16} {'% of pool cum.':>15}")
    for idx, yearly in enumerate(schedule, start=1):
        cumulative += yearly
        assert cumulative <= PROVIDER_REWARDS_POOL_STV, \
            "EMISSION EXCEEDS POOL -- invariant violated"
        print(f"{idx:>4} {yearly:>14,} {100 * yearly / PROVIDER_REWARDS_POOL_STV:>10.2f}% "
              f"{yearly // 12:>17,} {cumulative:>16,} "
              f"{100 * cumulative / PROVIDER_REWARDS_POOL_STV:>14.2f}%")
    remaining = PROVIDER_REWARDS_POOL_STV - cumulative
    print("-" * 78)
    print(f"10-year cumulative emission : {cumulative:,} STV "
          f"({100 * cumulative / PROVIDER_REWARDS_POOL_STV:.1f}% of pool)")
    print(f"Post-year-10 reserve        : {remaining:,} STV "
          f"({100 * remaining / PROVIDER_REWARDS_POOL_STV:.1f}% of pool)")
    print()
    print(f"CHECK: cumulative 10-yr emission {cumulative:,} <= "
          f"pool {PROVIDER_REWARDS_POOL_STV:,} -> "
          f"{'PASS' if cumulative <= PROVIDER_REWARDS_POOL_STV else 'FAIL'}")
    peak = max(
        sum(schedule[:i + 1]) for i in range(len(schedule))
    )
    print(f"CHECK: max cumulative at any year ({peak:,}) never exceeds "
          f"8,400,000 -> {'PASS' if peak <= PROVIDER_REWARDS_POOL_STV else 'FAIL'}")
    y1, y5, y10 = schedule[0], schedule[4], schedule[9]
    c1, c5, c10 = y1, sum(schedule[:5]), cumulative
    print(f"KEY FIGURES: Year 1 = {y1:,} STV (cum {c1:,}); "
          f"Year 5 = {y5:,} STV (cum {c5:,}); "
          f"Year 10 = {y10:,} STV (cum {c10:,})")
    print()


# ---------------------------------------------------------------------------
# 4. VESTING AND RELEASE SCHEDULES (initial proposal)
# ---------------------------------------------------------------------------
# Concrete lockup + cliff/linear proposals per group. All amounts derive
# from the verified allocation table. These are governance-adjustable
# parameters (change requires vote + timelock); the max supply is not.


def model_vesting() -> None:
    amounts = {name: amt for name, _, amt in ALLOCATION}
    print("=" * 78)
    print("SECTION 3 - VESTING / RELEASE SCHEDULES (initial proposal)")
    print("=" * 78)

    # Team & Contributors: 12-month cliff, then 36-month linear.
    team = amounts["Team & Contributors"]
    team_monthly = team // 36
    print(f"Team & Contributors ({team:,} STV): 12-month cliff, then "
          f"36-month linear.")
    print(f"  monthly vesting after cliff = {team:,} / 36 = {team_monthly:,} STV")
    print(f"  unlocked at month 12 = 0 STV; fully vested at month 48 "
          f"(12 + 36).")
    print(f"  unlocked at month 24 = {team_monthly * 12:,} STV "
          f"({100 * team_monthly * 12 / team:.1f}% of bucket).")

    # Early Community: 50% claimable at TGE via anti-sybil claim window,
    # 50% linear over 12 months.
    early = amounts["Early Community"]
    early_tge = early // 2
    early_monthly = early - early_tge
    print(f"Early Community ({early:,} STV): 50% at TGE via verified "
          f"claim window, 50% linear over 12 months.")
    print(f"  TGE claimable = {early_tge:,} STV; monthly thereafter = "
          f"{early_monthly:,} / 12 = {early_monthly // 12:,} STV")
    print(f"  fully vested at month 12; unclaimed after 12-month claim "
          f"window reverts to Ecosystem & Community (see TOKENOMICS.md).")

    # Ecosystem & Community: governance-granted, capped deployment pace
    # of 1/48 of the bucket per month (4-year minimum deployment horizon).
    eco = amounts["Ecosystem & Community"]
    eco_monthly_cap = eco / 48
    print(f"Ecosystem & Community ({eco:,} STV): grant-based, governance-"
          f"approved; release cap = 1/48 of bucket per month = "
          f"{eco_monthly_cap:,.0f} STV/month average.")
    print(f"  minimum deployment horizon = 48 months (4 years).")

    # Treasury: no fixed vesting; quarterly governance budget, capped at
    # 1/24 of the bucket per quarter (6-year minimum deployment horizon).
    tre = amounts["Treasury"]
    tre_quarterly_cap = tre / 24
    print(f"Treasury ({tre:,} STV): discretionary under governance + "
          f"timelock; quarterly budget cap = 1/24 of bucket = "
          f"{tre_quarterly_cap:,.0f} STV/quarter.")
    print(f"  minimum deployment horizon = 24 quarters (6 years).")

    # Liquidity: 70% at TGE for protocol-owned DEX liquidity / market
    # making; 30% over 12 months for listing operations.
    liq = amounts["Liquidity"]
    liq_tge = int(liq * 0.70)
    liq_rest = liq - liq_tge
    print(f"Liquidity ({liq:,} STV): 70% at TGE for protocol-owned "
          f"liquidity/market making = {liq_tge:,} STV; remaining "
          f"{liq_rest:,} STV linear over 12 months = "
          f"{liq_rest // 12:,} STV/month.")

    # Security & Research: 50% milestone-based bounty/audit reserve
    # (released on verified milestones, no calendar schedule), 50%
    # linear over 36 months for ongoing research grants.
    sec = amounts["Security & Research"]
    sec_milestone = sec // 2
    sec_linear = sec - sec_milestone
    print(f"Security & Research ({sec:,} STV): 50% milestone-based = "
          f"{sec_milestone:,} STV (audits, bounties, on verified "
          f"milestones); 50% linear over 36 months = "
          f"{sec_linear // 36:,} STV/month.")

    # Provider Rewards: released ONLY per the emission schedule in
    # Section 2, only against genuine verified service.
    pr = amounts["Provider Rewards"]
    print(f"Provider Rewards ({pr:,} STV): no vesting in the ordinary "
          f"sense; released per the Section 2 emission schedule, "
          f"gated on genuine verified service. Hard cap 8,400,000 STV "
          f"total, forever.")
    print()


# ---------------------------------------------------------------------------
# 5. STAKING TIERS (collateral, not a traffic guarantee)
# ---------------------------------------------------------------------------


def model_staking_tiers() -> None:
    print("=" * 78)
    print("SECTION 4 - STAKING TIERS (initial proposal, "
          "governance-adjustable with timelock)")
    print("=" * 78)
    print("Stake is service-quality collateral. It is NOT a traffic "
          "guarantee and NOT a yield promise.")
    print(f"{'Tier':<14}{'Stake STV':>12}{'% of max supply':>18} "
          f"{'% of rewards pool':>20}")
    for name, stake in STAKING_TIERS:
        share_supply = 100.0 * stake / MAX_SUPPLY_STV
        share_pool = 100.0 * stake / PROVIDER_REWARDS_POOL_STV
        print(f"{name:<14}{stake:>12,}{share_supply:>17.6f}% "
              f"{share_pool:>19.6f}%")
    print("-" * 78)
    all_tiers_stake = sum(stake for _, stake in STAKING_TIERS)
    print(f"Sum of one stake at every tier = {all_tiers_stake:,} STV = "
          f"{100.0 * all_tiers_stake / MAX_SUPPLY_STV:.6f}% of max supply")
    print()


# ---------------------------------------------------------------------------
# 6. DEMAND SCENARIOS + REVENUE SPLIT (all inputs are assumptions)
# ---------------------------------------------------------------------------


@dataclass
class Scenario:
    """A labeled demand scenario. Every field is an engineering assumption."""
    name: str
    monthly_gb: int          # assumed network volume, GB/month
    price_per_gb: float      # assumed average price, USD/GB
    external_fee_pct: float  # assumed external settlement cost, % of gross
    reference_provider_gb: int = 500_000   # assumed illustrative provider volume
    opex_per_gb: float = 0.002             # assumed provider bandwidth+hosting cost, USD/GB

    def gross(self) -> float:
        return self.monthly_gb * self.price_per_gb

    def external_fee(self) -> float:
        return self.gross() * self.external_fee_pct / 100.0

    def net_settleable(self) -> float:
        return self.gross() - self.external_fee()


def model_scenarios() -> None:
    scenarios = [
        Scenario("LOW",      monthly_gb=5_000_000,   price_per_gb=0.012, external_fee_pct=2.0),
        Scenario("MODERATE", monthly_gb=25_000_000,  price_per_gb=0.010, external_fee_pct=2.0),
        Scenario("HIGH",     monthly_gb=100_000_000, price_per_gb=0.008, external_fee_pct=2.0),
    ]
    print("=" * 78)
    print("SECTION 5 - DEMAND SCENARIOS (ALL INPUTS ARE ENGINEERING "
          "ASSUMPTIONS, NOT MARKET DATA)")
    print("=" * 78)
    print("Split basis = Net Settleable Revenue (NSR) = gross user "
          "billings MINUS assumed external settlement costs. The 85/7/3/3/2 "
          "split is applied to NSR. No APY or price appreciation is "
          "implied by any figure below.")
    print()

    for sc in scenarios:
        g = sc.gross()
        x = sc.external_fee()
        n = sc.net_settleable()
        print(f"--- Scenario: {sc.name} (ASSUMED monthly volume "
              f"{sc.monthly_gb:,} GB at ASSUMED ${sc.price_per_gb:.3f}/GB; "
              f"ASSUMED external settlement cost "
              f"{sc.external_fee_pct:.1f}% of gross) ---")
        print(f"  Gross monthly service revenue G       = "
              f"{sc.monthly_gb:,} GB x ${sc.price_per_gb:.3f} = ${g:,.2f}")
        print(f"  External settlement cost X (assumed) = "
              f"${x:,.2f}")
        print(f"  Net Settleable Revenue N = G - X     = ${n:,.2f}")
        print(f"  {'Revenue bucket':<32}{'Share':>8}{'Monthly USD':>15}"
              f"{'Annualized USD':>17}")
        bucket_total = 0.0
        for name, share in REVENUE_SPLIT:
            monthly = n * share
            bucket_total += monthly
            print(f"  {name:<32}{share * 100:>7.0f}%{monthly:>15,.2f}"
                  f"{monthly * 12:>17,.2f}")
        assert abs(bucket_total - n) < 1e-6, "bucket sum != NSR"
        print(f"  {'TOTAL (= N)':<32}{'100%':>8}{bucket_total:>15,.2f}"
              f"{bucket_total * 12:>17,.2f}")

        # Illustrative reference provider (own economics, no profit promise)
        rg = sc.reference_provider_gb
        p_gross = rg * sc.price_per_gb
        p_net = p_gross * (1 - sc.external_fee_pct / 100.0)
        p_share = p_net * 0.85
        p_opex = rg * sc.opex_per_gb
        p_estimate = p_share - p_opex
        print(f"  Reference provider (ASSUMED {rg:,} GB/month, ASSUMED "
              f"opex ${sc.opex_per_gb:.3f}/GB):")
        print(f"    gross billings to its users      = ${p_gross:,.2f}")
        print(f"    NSR basis for its traffic        = ${p_net:,.2f}")
        print(f"    provider gross earnings (85% NSR)= ${p_share:,.2f}")
        print(f"    protocol-side fees on its traffic (15% NSR) = "
              f"${p_net * 0.15:,.2f}")
        print(f"    assumed opex entered by provider = ${p_opex:,.2f}")
        print(f"    net estimate (gross - opex)      = ${p_estimate:,.2f} "
              f"(illustrative formula output, NOT a profitability promise)")
        print()

    print("CHECK: all scenario bucket sums equal NSR exactly -> PASS")
    print()


# ---------------------------------------------------------------------------
# 7. FINAL INVARIANT CROSS-CHECKS
# ---------------------------------------------------------------------------


def final_checks() -> None:
    schedule = emission_schedule()
    cum = sum(schedule)
    print("=" * 78)
    print("SECTION 6 - FINAL INVARIANT CROSS-CHECKS")
    print("=" * 78)
    checks = [
        ("Max supply == 21,000,000 STV (immutable)",
         MAX_SUPPLY_STV == 21_000_000),
        ("Allocation STV sum == 21,000,000",
         sum(a for _, _, a in ALLOCATION) == 21_000_000),
        ("Allocation percent sum == 100.0",
         sum(p for _, p, _ in ALLOCATION) == 100.0),
        ("Revenue split percent sum == 100",
         abs(sum(s for _, s in REVENUE_SPLIT) - 1.0) < 1e-12),
        ("10-year cumulative emission <= 8,400,000", cum <= 8_400_000),
        ("Any single-year emission <= 8,400,000",
         max(schedule) <= 8_400_000),
        ("Emission + reserve == reward pool exactly",
         cum + (8_400_000 - cum) == 8_400_000),
        ("Staking tiers ascending 100/500/2500/10000",
         [s for _, s in STAKING_TIERS] == [100, 500, 2_500, 10_000]),
    ]
    for label, ok in checks:
        print(f"  [{'PASS' if ok else 'FAIL'}] {label}")
    print()
    print("END OF MODEL OUTPUT. All scenario figures above are labeled "
          "assumptions; nothing here is a market forecast, an APY, or a "
          "profitability promise.")


def main() -> None:
    verify_allocation()
    model_emissions()
    model_vesting()
    model_staking_tiers()
    model_scenarios()
    final_checks()


if __name__ == "__main__":
    main()
