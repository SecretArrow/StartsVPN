# STVP Header and Replay Proof Obligations

**Status of every obligation: WRITTEN, UNVERIFIED.** The Rattle compiler could
not be bootstrapped in the 4 GiB development sandbox (OOM during AnTT
compilation; see `docs/feasibility/BUILD_LOG_EXCERPT.txt`), so not one of the
obligations below has been checked by the verifier. This file is the checklist
a future verifier run must discharge, in the order the compiler will raise
them. Numbers in brackets are the count of distinct obligations per function.

**Why this matters for StarsVPN security.** Out-of-bounds reads in packet
parsers are the classic VPN-node exploit class: a crafted length field makes
the parser read past the datagram buffer, leaking adjacent memory (key
material, session tables) or crashing the node. Every obligation below is a
bounds fact that, once checked, removes one way a hostile packet can drive a
read or write outside the packet buffer. What this does NOT prove:
cryptographic validity (AEAD, signatures, key schedule), network behavior
(reordering, timing), or the trusted base itself (see Trusted assumptions).

---

## 1. stvp_header.rt

### 1.1 `walk_exts(exts: &[u8], count: u8) -> Option<usize>` — 5 obligations

| # | Obligation (statement) | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| W1 | `requires { 0 ≤ length exts.now }` holds at every call site (trivially true for slices) | Establishes the base fact all other bounds derive from | Written, unverified | Slice length is a natural number (Rattle prelude) |
| W2 | Pattern `[_, ext_len, _value @ ..]` forces `length exts.now ≥ 2` on each iteration | No under-read of the 2-byte extension header | Written, unverified | Rest-pattern semantics per `bits.rt` |
| W3 | `span = 2 + ext_len as usize ≤ 257`; no overflow | The record size arithmetic cannot wrap and mask a bounds violation | Written, unverified | `u8 → usize` cast is total in Rattle |
| W4 | `split_at_checked(span)` returns None on overrun, so `walked + span ≤ length exts.old` at every iteration | The walk stops at the end of the buffer instead of reading past it — the core anti-OOB guarantee | Written, unverified | `split_at_checked` contract per `library/core/src/slice/ends.rt` |
| W5 | `ensures walked`: result None ⊎ Some at with `at ≤ length exts.old` | Callers can trust the walked length without re-checking | Written, unverified | — |

### 1.2 `take_fixed(packet: &[u8]) -> Option<Header>` — 9 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| T1 | `&[ver, typ, flags, sid_len, rest @ ..]` forces length ≥ 4 | The first four fields never read out of bounds | Written, unverified | Slice-pattern semantics per `zlib.rt` |
| T2 | `ver != VERSION` short-circuits before any other field is read | Fail-closed ordering; a version-0 packet cannot probe deeper layout | Written, unverified | — |
| T3 | `sid_len != 16` rejected before `split_at_checked(SID_LEN)` | The one legal v1 session-ID length is enforced where the spec pins it | Written, unverified | — |
| T4 | `split_at_checked(SID_LEN)` yields exactly 16 sid bytes + rest | Session ID copy loop bounds | Written, unverified | `split_at_checked` contract |
| T5 | 12-element pattern on `after_sid` forces length ≥ 12: epoch, 8 seq bytes, 2 payload_len bytes, ext_count | The fixed header decode never under-reads | Written, unverified | Pattern semantics; same shape as the zlib header pattern the default tactic proves |
| T6 | `payload_len = p_hi * 256 + p_lo ≤ 65535` (no overflow of usize; the multiplication and cast stay in range) | Attacker-controlled u16 arithmetic cannot wrap into a small value | Written, unverified | usize ≥ 32 bits on x86-64 target |
| T7 | `walk_exts` result adds `FIXED_HEADER` without overflow; `header_len ≤ packet_len` after the size identity passes | The AAD length handed to the AEAD layer is within the packet | Written, unverified | — |
| T8 | Size identity `header_len + payload_len + tag == packet_len` with `MIN_PACKET ≤ packet_len ≤ MAX_PACKET` | The single arithmetic identity that defeats length-confusion and truncation attacks (spec 2.1) | Written, unverified | — |
| T9 | Copy loop `'sid` indexes `sid_bytes[i]` only for `i < 16` — both sides in bounds | The copy out of the borrow never reads past the session ID | Written, unverified | `split_at_checked` ensures; loop invariant to be discharged by default tactic |

### 1.3 `valid(h: &Header) -> bool` — 1 obligation

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| V1 | `ensures` chain: ver ≡ 1, flags have bits 3-7 clear, ext_count ≤ 8, header_len ≤ packet_len, payload_len ≤ MAX_PACKET − TAG_LEN | Field-level fail-closed rules are one checkable contract, reusable by tests that build Headers directly | Written, unverified | — |

### 1.4 `parse(packet: &[u8]) -> Option<Header>` — 2 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| P1 | The `ensures` of `take_fixed` carries into `parse`'s ensures (MIN ≤ packet_len ≤ MAX, header_len ≤ packet_len) | The interop harness sees only parse; this is the exported bounds theorem | Written, unverified | — |
| P2 | `require(valid(&h))?` — the Option<()> protocol folds validation into the None path | A false `valid` cannot leak a bad Header out | Written, unverified | `parser.rt` contract (zlib shape) |

### 1.5 `serialize_fixed(h: &Header) -> Vec<u8>` — 6 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| S1 | `requires h.payload_len ≤ 65535` | The u16 cast below is exactly this obligation; the caller (a Header from parse or a test) satisfies it by construction | Written, unverified | — |
| S2 | `'sid` loop: `h.sid[i]` for i < 16, in bounds | Encode-side read stays inside the array | Written, unverified | Fixed-size array indexing |
| S3 | `'seq` loop: `seq_bytes[j]` for j < 8, in bounds | u64 byte serialization | Written, unverified | `to_be_bytes` returns 8 bytes (`library/core/src/num/bytes.rt`) |
| S4 | `h.payload_len as u16` does not truncate, given S1 | No silent truncation of a length field — the encode counterpart of T6 | Written, unverified | — |
| S5 | `'plen` loop: `plen_bytes[k]` for k < 2, in bounds | u16 byte serialization | Written, unverified | `to_be_bytes` returns 2 bytes |
| S6 | `ensures length result ≡ 32` — exactly 4 + 16 + 1 + 8 + 2 + 1 pushes | The encoder-side memory-safety theorem: a caller with a 32-byte buffer can always take the result | Written, unverified | — |

### 1.6 Tests (`#[cfg(test)]`) — 3 obligations
Each `#[test]` fn is proved like any function by a verified build (per
`tests/runner/README.md`); their goals are the same bounds facts above on
fixed literals, plus `assert!` checks that hold at run time. Written, unverified.

**Subtotal: 26 obligations.**

## 2. stvp_replay.rt

### 2.1 `ReplayWindow::new(highest: u64)` — 2 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| N1 | `ensures edge`: result.highest ≡ highest | The right edge starts where the epoch says | Written, unverified | — |
| N2 | `ensures clear`: every slot false | A fresh window rejects nothing inside it | Written, unverified | Array literal `[false; WINDOW]` |

### 2.2 `contains(&self, seq: u64)` — 1 obligation

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| C1 | `ensures` result → highest − WINDOW < seq ≤ highest: membership is exactly the window | Window boundaries are part of the security contract (1024 slots) | Written, unverified | u64 subtraction semantics |

### 2.3 `classify(&self, seq: u64) -> Verdict` — 2 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| L1 | `self.seen[(highest - seq) as usize]` index < WINDOW, guarded by `contains` | The bitmap probe never reads past the array | Written, unverified | `contains` ensures; u64→usize cast on x86-64 |
| L2 | Determinism: same window + same seq → same Verdict (the four branches are disjoint and total) | Accept-or-reject is a function of (window, seq), never of arrival order — the replay-resistance core | Written, unverified | Enum exhaustiveness |

### 2.4 `slide(&mut self, seq: u64)` — 4 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| A1 | `requires seq > self.old.highest` at the call site (in `admit`) | Sliding backward would resurrect stale numbers | Written, unverified | — |
| A2 | `step = seq − highest ≥ 1`; no u64 underflow | Monotonic-right-edge invariant | Written, unverified | u64 semantics |
| A3 | In-loop: `self.seen[d]` for d < WINDOW and `self.seen[from]` only when from < WINDOW — both in bounds | The slide copy never leaves the array | Written, unverified | Loop invariant to be written in `proofs/Invariants.antt` when the compiler exists |
| A4 | `ensures kept`: after the slide, slot d reflects the old state of distance d + step, or false — already-rejected numbers stay rejected or become stale, never accepted | The slide preserves rejected-ness (no window reset lets a replay through) | Written, unverified | — |

### 2.5 `mark(&mut self, seq: u64)` — 3 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| M1 | `requires` seq ≤ highest ∧ highest − seq < WINDOW | Mark can only touch an in-window slot | Written, unverified | — |
| M2 | `self.seen[at]` with at < WINDOW, in bounds | The bitmap write never lands outside the array | Written, unverified | Requires clause |
| M3 | `ensures marked` + `ensures rest`: exactly one bit flips | No collateral state change that could silently accept a later replay | Written, unverified | — |

### 2.6 `admit(&mut self, seq: u64) -> bool` — 2 obligations

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| D1 | The match is exhaustive over Verdict and routes Accept to slide/mark per the seq > highest test | The state machine has no unhandled verdict | Written, unverified | Enum match semantics |
| D2 | `ensures` result ≡ false → self.new ≡ self.old: a rejected packet leaves the window untouched | Rejected-ness is preserved: rejecting a packet can never change future verdicts | Written, unverified | — |

### 2.7 Tests — 4 obligations
The four `#[test]` functions state the replay properties from spec 3.5 as
runnable oracles (duplicate rejected, stale rejected, gap-then-fill accepted
once, determinism). Proved like any function when compiled. Written, unverified.

**Subtotal: 18 obligations.**

## 3. parser.rt — 1 obligation

| # | Obligation | Why it matters | Status | Trusted assumptions |
|---|---|---|---|---|
| R1 | `ensures (input : List ℕ) → result leaving input ≡ twin.require holds input` — the helper never consumes input on None | The `?` protocol used by parse is itself verified (this is the zlib example's exact contract) | Written, unverified | Twin definition in specs/ (to be written when the compiler exists) |

## Grand total: 45 written proof obligations, 0 verified.

Obligations marked `// PROOF:` inside the .rt sources (T5, T6, T7, T9, W3, W4,
S2-S6, A2, A3, M2, L1) are the ones whose AnTT-side lemmas or invariants do
not exist yet, because writing them requires compiler feedback. They are
written as comments at the exact code position, so a future session can turn
each into an `Invariants.antt` entry or a default-tactic goal.

---

## Trusted assumptions (what the obligations do NOT cover)

1. **Rattle/AnTT trusted base.** Rattle is a research preview, explicitly "not
   security audited" and unmaintained (upstream README). The verifier's
   verdicts hold only down to the x86-64/Linux model the compiler targets; the
   model, the compiler, the AnTT kernel and the default tactics are all
   trusted code. This PoC does not verify the toolchain.
2. **Bootstrapping chain unverified.** The compiler is built by
   `./bootstrap.sh`; we do not reproduce or check that the resulting
   `build/rattle` corresponds to the sources in the repository.
3. **No cryptographic claims.** AEAD correctness, nonce construction, key
   schedule, ML-KEM/ML-DSA behavior are outside these obligations; the parser
   stops at the AAD boundary (`header_len`).
4. **No network-behavior claims.** Reordering tolerance in real time, timer
   behavior, congestion and multi-hop forwarding are not modeled; the replay
   window here is the pure per-packet decision function of spec 3.5.
5. **Spec conformance is tested, not proven.** That the byte layout matches
   what StarsVPN actually deploys is the job of the shared JSON corpus
   (`protocol/test-vectors/wire_vectors_v1.json`), run against both the Rust
   core and this parser; a proof of "matches the spec" would need the spec
   formalized, which this PoC does not attempt.
