# STV Zero-Knowledge Privacy Architecture Specification

**Status:** v0.1-draft — design documentation, not deployed software; nothing here is deployed, running, or authorized for mainnet. **Date:** 2026-12-19.
**Document:** `docs/protocol/ZK_SPEC.md`

> **Draft notice.** Every performance figure below is a **literature
> estimate, pending on-target measurement** — nothing has been
> benchmarked on STV targets. Covers master directive §12; enforces its
> §23 fail-closed rule: invalid, stale, or unverifiable proofs are
> rejected, never downgraded.

---

## 1. Goals and non-goals

**What ZK buys STV.** Mapped to
[THREAT_MODEL.md §4](../security/THREAT_MODEL.md): a **blockchain
observer** (TB-05) learns batch totals but not per-session granularity,
usage histories, or wallet linkage; a **marketplace operator** learns a
purchase is authorized without learning the buyer's circuit composition.
A **payment processor** — the external rails behind X
([ECONOMICS.md §1.2](../tokenomics/ECONOMICS.md)) — is outside the
protocol: STV cannot hide what a rail sees.

**Non-goals.** ZK is **not network anonymity**. The
master directive's rule applies verbatim: *do not confuse Zero-Knowledge
proofs with network anonymity*; encryption ≠ anonymity ≠ ZK. A proof
that a user paid says nothing about traffic correlation (TN-01),
provider logging (TP-01), exit metadata (TN-02), or endpoint compromise
(TE-01) — all remain as [THREAT_MODEL.md §9](../security/THREAT_MODEL.md)
documents them. ZK is a verification layer, not a routing layer.

**Scope isolation (normative).** Usage proofs operate on byte
counts and durations **only**. No statement, witness, public input, or
nullifier may derive from destination data, DNS, routes, packet
contents, or browsing history — the voucher format
([SETTLEMENT_SPEC.md §3.1](SETTLEMENT_SPEC.md)) has no such fields and
the CI serialization checklist rejects violators
([ARCHITECTURE.md §2.4](../architecture/ARCHITECTURE.md)).

**Single-chain constraint (normative).** STV has one canonical chain
and one STV token ([ARCHITECTURE.md §1](../architecture/ARCHITECTURE.md)).
Proofs verify on-chain via a verifier contract on that chain, or
client-side where no chain decision depends on the result: **no second
chain, no proof-specific sidechain, no ZK settlement layer**; aggregation
happens inside proofs (recursion), not a parallel ledger.

## 2. Proof-system evaluation matrix

**Post-quantum honesty.** Conventional elliptic-curve SNARKs
(Groth16, PLONK-family, KZG-based) rest on pairing-friendly curves and
discrete-log assumptions; a cryptographically relevant quantum computer
breaks them via Shor's algorithm — **they are not post-quantum secure,
full stop**. Since nothing long-lived in STV may be classical-only
([THREAT_MODEL.md §5.4](../security/THREAT_MODEL.md)), any classical ZK
commitment published today is retroactively linkable. Hash-based STARKs
are PQ-credible at the cost of much larger proofs; lattice-based ZK is
the PQ-native path but is research-stage, no production toolchains.

| System | Trusted setup? | Proof size | Prove cost | Verify cost | PQ posture | Maturity | STV fit |
|---|---|---|---|---|---|---|---|
| Groth16 | Per-circuit ceremony | ~0.1–0.2 KB | few–tens of ms | ~1–2 ms | **Not PQ** (pairings) | High | Rejected for settlement; client-side hotspot at most |
| PLONK-family (universal setup) | One universal ceremony, reusable | ~0.4–1 KB | tens of ms | few ms | **Not PQ** (KZG) | High | Same posture as Groth16; classical |
| STARK / transparent (FRI, hash-based) | **None (transparent)** | tens of KB (~45–200 KB) | 100s of ms – seconds | ~10s of ms (hash-heavy) | **PQ-credible** (hash) | Production elsewhere | **Preferred** for on-chain verification: U5, U7, U9 |
| Lattice / PQ-native ZK | Varies; often transparent | tens of KB – MBs | slow (research) | slow (research) | PQ-native | **Research-stage** | Watch; not deployable in any phase here |

All figures are **literature estimates, pending on-target
measurement**; STARK parameters must double for Grover-assisted hash
attacks (standard 2× guidance).

**Where full ZK is NOT needed — engineering honesty beats ZK
theater.** U4, U6, and U2's base case need **no proof system**: plain
ML-DSA-65 signatures over already-minimal objects (random 128-bit
session ids, cumulative counters) achieve the goal — the objects were
designed identity-free. A SNARK there would cost engineering time and
audit surface, buying nothing.

## 3. Per-use-case specifications (U1–U10)

Invalid or stale proofs **fail closed** per the draft notice; each
use case below gives statement, public/private inputs, what it does and
does not establish, trusted inputs, verification venue, cost, and
failure behavior.

### U1 — Service authorization without identity
Open a session without revealing the payer's wallet. *Statement:*
"I know the opening of commitment `com`, a Merkle path to `com` under
credential root `R_e`, `com` unrevoked for epoch `e`; claim nullifier
`N = H(sk, session_id)`." *Public:* `R_e`, `e`, `N`; *private:*
opening, `sk`, path. *Establishes:* escrow-backed entitlement, non-revocation. *Does
NOT establish:* identity, solvency beyond the locked escrow, or relief
from payment-timing correlation (TB-05 remains). *Trusted input:* `R_e`
(chain state, §4). *Verified:* entry node, client-side. *Cost:*
membership proof, tens of KB, prove 100s of ms–s. **System: full-ZK
credential, phase C** (phase A: derived addresses
+ escrow receipts, [THREAT_MODEL.md TN-07](../security/THREAT_MODEL.md);
the entry node sees a funded channel). *Failure:* session refused.

### U2 — Provider eligibility
Eligibility is public data: stake ≥ tier floor (100/500/2,500/10,000
STV, [STAKING_SPEC.md §2](STAKING_SPEC.md)), non-revoked ML-DSA-65 key,
valid node record ([DISCOVERY_SPEC.md §2.1](DISCOVERY_SPEC.md)). *Base case: plain signatures + chain state — no ZK.* The ZK variant (phase C, deferred) hides **which** node: "∃ leaf
under registry root `R` with `node_id x`, `stake(x) ≥ T`, `x`
unrevoked." *Public:* `R`, `T`; *private:* `x`, path. *Establishes:* set membership
at a stake threshold. *Does NOT establish:* behavior (S-1..S-7 are
behavioral, not stake, properties). *Cost:* as U1. Verified client-side.

### U3 — Stake threshold in range
Prove `v ≥ T` for a committed balance without revealing `v` or the wallet.
*Statement:* "I know `(v, r)` with `com = Commit(v, r)` enrolled in
the chain-state set with root `R`, and `v ∈ [T, 2^64)`" (bit-decomposition
in-circuit). *Public:* `com`, `T`, `R`; *private:* `v`, `r`, path.
*Establishes:* threshold held at proof time. *Does NOT establish:* that the stake stays locked during reliance
(the plain exit rules of [STAKING_SPEC.md §3](STAKING_SPEC.md) do that),
nor honest intent. *PQ note:* the commitment must be hash-based (`SHA-512/256`, per
[SETTLEMENT_SPEC.md §3.1](SETTLEMENT_SPEC.md) digest practice), not
Pedersen — commitments become public. *Cost:*
range+membership STARK, tens of KB, ~s. **System: full ZK, phase C** (phase A: plain wallet signature —
providers are public anyway); verified client-side or by a verifier
contract.

### U4 — Payment authorization — **no full ZK needed**
The voucher design already solves this: the session-spend key signs
cumulative vouchers over a random 128-bit `session_id`
([SETTLEMENT_SPEC.md §3.1](SETTLEMENT_SPEC.md)) — no identity — and the
escrow cap plus `max_charge` clamp ([SETTLEMENT_SPEC.md §2.2](SETTLEMENT_SPEC.md))
bounds it. A SNARK here would be theater (§2). *System: commitment + signature (plain).*
*Establishes:* the session-spend key holder authorized cumulative
amount `A` for session `s`. *Does NOT establish:* who holds that key (by
design), or that service was delivered (the provider record's job,
[SETTLEMENT_SPEC.md §4.2](SETTLEMENT_SPEC.md)). *Verified:* settlement contract, in the clear. *Failure:* existing
replay/idempotency rules ([SETTLEMENT_SPEC.md §3.2–3.3](SETTLEMENT_SPEC.md)).

### U5 — Valid usage calculation (the flagship ZK use case)
Prove a batch's usage arithmetic without revealing per-session
granularity. *Statement:* "I hold `m` valid voucher chains for provider
`P` totaling `B_total` bytes and `A_total`, and the batch digest equals
`batch_id`" — concrete form in §5. *Public:* `P`, `batch_id`, window, `A_total`/G/X/N (published
anyway, [ECONOMICS.md §1.2](../tokenomics/ECONOMICS.md) auditability). *Private:*
session ids (replaced by nullifiers), per-chain byte/amount vectors. *Establishes:* aggregate arithmetic and cap compliance, wrapping the
[SETTLEMENT_SPEC.md §3–§5](SETTLEMENT_SPEC.md) objects. *Does NOT
establish:* that traffic was useful, lawful, or delivered anywhere —
byte counts only, per §1. *Trusted inputs:* the voucher chains (off-chain, both parties).
*Verified:* **on-chain verifier contract on the canonical chain**. *Cost:* STARK prove at seconds per daily batch
([SETTLEMENT_SPEC.md §5.3](SETTLEMENT_SPEC.md)); verify ~10s of ms.
**System: full ZK, phase B.** *Failure:* batch rejected, funds stay in
escrow.

### U6 — Reward eligibility — **no full ZK needed**
Rewards are gated on the dual-signed voucher chain settling
([STAKING_SPEC.md §5](STAKING_SPEC.md) clause 1) — a settlement outcome,
public so the split basis is auditable
([ECONOMICS.md §1.2](../tokenomics/ECONOMICS.md)). Providers are public
claimants of public rewards; ZK adds nothing. *System: commitment + signature (plain).* *Does NOT establish:*
service quality or honesty beyond paid-for volume. *Verified:* reward
contract. *Failure:* anomaly pause
([STAKING_SPEC.md §5](STAKING_SPEC.md) clause 4).

### U7 — Duplicate-claim prevention (nullifiers)
The genuinely-ZK *primitive* STV needs: publish `N = H(sk, scope)`
so the chain rejects a second use of an entitlement without learning
who claimed; used in U5 (claim nullifiers) and U9 (one vote per
credential per proposal). *Establishes:* one-time use, unlinkability across scopes. *Does NOT establish:* that `sk` maps to one human (Sybil economics
remain stake-based, [STAKING_SPEC.md §7](STAKING_SPEC.md)). *Honest costs:* a leaked `sk` links **all** past claims
retroactively; nullifier sets grow monotonically (§6); no un-claim. *System: full-ZK nullifiers, phase B* (phase A: `batch_id`
idempotency, [SETTLEMENT_SPEC.md §3.3](SETTLEMENT_SPEC.md), non-anonymous
but sound). Verified on-chain.

### U8 — Spending limits
Prove a period aggregate stays within a committed budget without
revealing per-session spend: "Σ `cumulative_amount` over my
nullifier-tagged claims in window `W` ≤ `Bd`," `Bd` committed at escrow
open. *Public:* `Bd` (or its commitment), `W`, nullifier set.
*Private:* claims, openings. *Establishes:* budget compliance across
sessions without cross-session linkage (helps TN-07). *Does NOT
establish:* funds availability beyond `Bd`. Phase A: **no ZK** — the
escrow lock is already a hard ceiling
([SETTLEMENT_SPEC.md §2.2](SETTLEMENT_SPEC.md)). *System: phase C range proof over a committed running total*
(many-claim aggregation favors recursion, §8). *Verified:* on-chain.
*Cost:* dominated by aggregation.

### U9 — Privacy-preserving governance
Vote on the canonical chain without revealing the voter, at
provable weight. *Statement:* "I hold a governance credential in the
epoch allowlist root `R_e` with committed weight `w` (from STV stake at
enrollment), and `N = H(sk, proposal_id)`." *Public:* `R_e`,
`proposal_id`, `N`, `w` (or its commitment). *Private:* leaf, opening,
`sk`. One nullifier per proposal blocks double voting. *Verified:* governance contract, on-chain
([ARCHITECTURE.md §3.17](../architecture/ARCHITECTURE.md)). *Honest
limits:* weighted anonymous voting is active research;
**coercion- and vote-buying resistance are NOT claimed**.
*Cost:* membership + range proof, seconds prove, tens of KB.
**System: full ZK, phase C.** *Failure:* vote rejected.

### U10 — Marketplace requirement verification
Requirements over public node records (jurisdiction, tier, uptime) are
plain signature + chain-state checks — records are signed and public
([DISCOVERY_SPEC.md §2.1](DISCOVERY_SPEC.md)); **no ZK**. The ZK
variant protects the buyer from the marketplace operator: prove "every
node in my committed set `S` satisfies policy `P` (country ∉ `J`, stake
≥ `T`)" without revealing `S`. *Public:* `P`, epoch root; *private:* the
set, leaf openings. Path selection is client-driven
([THREAT_MODEL.md TN-03](../security/THREAT_MODEL.md)), keeping the
operator out of the loop; ZK matters only when the composition must be
*provably* policy-compliant to a third party without disclosure.
**System: deferred to phase C**; verified client-side; fail-closed.

## 4. Credential system for U1/U2/U9: selective-disclosure tokens

**Issuer: none.** Credentials are **self-certifying facts of chain
state**: `com = SHA-512/256(pk_c || salt)` for a user-generated key
`pk_c`, enrolled in the credential tree when the on-chain fact occurs —
a stake lock ([STAKING_SPEC.md §3](STAKING_SPEC.md)), an escrow lock
([SETTLEMENT_SPEC.md §2](SETTLEMENT_SPEC.md)), or a governance-weight
registration. The root `R_e` is **derived deterministically from chain state** —
no issuer key, recomputable by anyone; the verifier checks the
derivation. Attributes (tier, weight) appear only as predicates inside proofs —
selective disclosure by construction.

**Revocation: epoch-rotated Merkle allowlist — the chosen design.** Each
epoch `e`, the allowlist tree contains all credentials not revoked, not
slashed, not exited. Revocation inputs are existing surfaces:
slash-and-evict ([STAKING_SPEC.md §4](STAKING_SPEC.md)), identity
revocation markers ([DISCOVERY_SPEC.md §2.3](DISCOVERY_SPEC.md)), stake
exit (the [STAKING_SPEC.md §3](STAKING_SPEC.md) 14-day exit timelock). A
proof is valid only against the current epoch's root.

**Honest costs, accepted deliberately.** (1) Revocation latency up to one epoch — proposed 24 h, matching
`RECORD_TTL` ([DISCOVERY_SPEC.md §2.2](DISCOVERY_SPEC.md)); a revoked
credential keeps at most one epoch of usability, negligible against the
multi-day, evidence-gated slashing process ([STAKING_SPEC.md §4](STAKING_SPEC.md)).
(2) Holders refresh Merkle witnesses each epoch — `log₂(N)` hashes
plus a state resync; a stale witness is a **lockout** (fail-closed), an
availability cost paid for privacy. (3) No mid-epoch "kick now" mechanism. Rejected alternative:
revocation accumulators with non-membership proofs — constant-size
proofs, but updates need a trusted/multi-party updater (a new center of
trust, contradicting the no-issuer design), and non-membership proofs
are the least-audited part of the stack. The allowlist buys auditability and issuer-freedom at the cost of
epoch latency and witness refresh — the right v1 trade.

## 5. Integration with settlement (U4/U5/U7/U8)

ZK statements wrap the exact [SETTLEMENT_SPEC.md §3–§5](SETTLEMENT_SPEC.md)
objects — no new accounting fields.
Concretely, over chains `ch_1..ch_m` for window `[ws, we]`: each has
strictly increasing `sequence` and SHA-512/256 `record_digest` hash-chain
links ([SETTLEMENT_SPEC.md §3.2](SETTLEMENT_SPEC.md)),
`cumulative_amount_i` within escrow cap `C_i` (§2.2), a client
session-spend signature on the final state, and a fresh nullifier
`N_i = H(sk_i, "claim", batch_scope)` (U7); the sums give
`B_total`/`A_total`; and `SHA-512/256(P ‖ ws ‖ we ‖ digest(ch_1..ch_m))
= batch_id` (§3.3). The provider submits proof, `batch_id`, window, and `A_total`;
G/X/N publish as today ([SETTLEMENT_SPEC.md §5](SETTLEMENT_SPEC.md)).

**Honest metadata limits — visible even with U5:** batch
timing, the provider's identity (batch submitter; its 85% share is
public revenue, [ECONOMICS.md §1.1](../tokenomics/ECONOMICS.md)),
aggregate amounts (auditability requirement), and the escrow-lock
transactions (TB-05). What U5 hides: per-session byte counts and amounts, session ids
(nullifier-replaced), and cross-batch linkage. **One open engineering problem, stated honestly:** proving an
ML-DSA-65 signature *in-circuit* is not efficiently supported by current
toolchains (in-circuit lattice ops are open research). Phase B proves
hash-chain, arithmetic, and cap compliance in-circuit; each chain's final
client signature is checked in the clear against a per-session nullifier
attestation — it is over a random `session_id`, so the plain check
reveals no identity, only the one-time nullifier. If in-circuit PQ
verification matures, phase C folds it in.

## 6. On-chain verification footprint

Per proof, the chain sees proof bytes, public inputs (roots, totals,
epoch), and nullifier records. Order-of-magnitude sizes
(**literature estimates, pending on-target measurement**): STARK proofs
tens of KB; verification roughly 1–5 million gas on an EVM-equivalent
target (chain choice open, [ARCHITECTURE.md §3.16](../architecture/ARCHITECTURE.md));
a Groth16 verifier is ~0.2 KB / ~200–300k gas but not PQ (§2). Recursive composition (folding many batch statements into one
proof) amortizes per-claim cost — aggregation inside proofs, not a
sidechain. Nullifier storage grows monotonically — a permanent per-claimed-session
cost, unprunable (double-claim sets are safe to forget only when the entitlement
expires; escrow's 30-day refund bounds one class,
[SETTLEMENT_SPEC.md §10](SETTLEMENT_SPEC.md)). **What never goes on chain, in any form:** IPs, routes,
destinations, DNS, packet or flow data, usage histories, or session ids
in the clear — commitments and nullifiers only, per the serialization
checklist ([ARCHITECTURE.md §2.4](../architecture/ARCHITECTURE.md)).

## 7. Trusted-setup and governance posture

**Transparent systems are the default** (§2): STARK-class proofs
need no ceremony or trusted parameters — no "toxic waste" class. **If a trusted-setup system is ever adopted** for a verified
hotspot, the ceremony requires: a multiparty computation with published
participants and full transcripts, and the assumption that at least one
participant was honest and destroyed their share; universal setups may
reuse a public powers-of-tau transcript; per-circuit setups (Groth16)
need a new ceremony per circuit change — recurring and
governance-visible. Proof-system and verifier-contract parameter changes follow the
staking-parameter timelock discipline ([STAKING_SPEC.md §6](STAKING_SPEC.md)):
proposal → impact analysis → vote → timelocked execution; verifier contracts deploy at versioned immutable addresses with a
dual-running migration window
([ARCHITECTURE.md §6.2](../architecture/ARCHITECTURE.md)). A verifier-contract bug is a class risk handled like
settlement-contract risk: audits plus bounded-value design — escrow caps
bound the blast radius ([SETTLEMENT_SPEC.md §9](SETTLEMENT_SPEC.md)).

## 8. Performance and deployment phasing

**Phase A — signatures + commitments only (no proof system in
production).** U1 via derived addresses + escrow receipts; U2/U10 plain chain
checks; U4 plain vouchers; U6 settlement facts; U7 `batch_id`
idempotency; U8 structural escrow caps.
*Rationale:* the objects are already identity-minimal; full ZK
here would be theater. **Phase B — STARK-verified usage/settlement batches.** U5
statements plus in-circuit nullifiers (U7), verified by an on-chain
verifier contract on the canonical chain. *Rationale:* the daily cadence absorbs second-level proving;
transparency and PQ credibility are worth tens-of-KB proofs where the
chain verifies. **Phase C — full credential system.** U1 anonymous authorization,
U3 range proofs, U8 committed budgets, U9 anonymous governance, and
U2/U10 set-predicate variants, on the §4 design. *Gates before phase C:* in-circuit PQ signature maturity (§5),
completed audits, and on-target measurements replacing every literature
estimate here. Nothing implies deployment; each phase is design-only
until a separate go decision
([ARCHITECTURE.md §5](../architecture/ARCHITECTURE.md)).

## 9. Honest limits

1. **Proofs prove what they prove — nothing more.** A stake proof
   does not prove honest behavior; nothing in U1–U10 proves a provider
   is not logging (TP-01), that traffic is not correlated (TN-01), or
   that an endpoint is clean (TE-01). Behavior is covered by slashing
   economics ([STAKING_SPEC.md §4](STAKING_SPEC.md)), not proofs.
2. **The ZK frontier moves fast.** Dated 2026-12-19; the §2 rankings
   (especially the lattice row) may be stale within a year; phase
   promotion must re-benchmark and re-evaluate the matrix.
3. **Classical commitments are retroactively linkable.** Any
   classical-group commitment published today is HNDL-linkable
   ([THREAT_MODEL.md §5.4](../security/THREAT_MODEL.md)); hash-based
   commitments only — the "nothing long-lived classical-only" rule
   extends to the ZK layer.
4. **All performance numbers are literature estimates** (draft
   notice) — no STV target has run any of these systems.
5. **Audit requirement.** Nothing here may reach testnet promotion
   without an external cryptographic audit and published test vectors
   ([TRANSPORT_SPEC.md](TRANSPORT_SPEC.md) §7.9 discipline); "proved in
   a paper" ≠ "safe in a contract".

---

*Companion documents: [SETTLEMENT_SPEC.md](SETTLEMENT_SPEC.md),
[STAKING_SPEC.md](STAKING_SPEC.md), [ECONOMICS.md](../tokenomics/ECONOMICS.md),
[DISCOVERY_SPEC.md](DISCOVERY_SPEC.md),
[THREAT_MODEL.md](../security/THREAT_MODEL.md). v0.1-draft; the software
it describes does not exist; nothing here is a security guarantee.*
