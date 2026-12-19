# Source Guide: What Each Contract Proves

Annotated tour of `stvp_header.rt` and `stvp_replay.rt`. Status of every
contract: WRITTEN, NOT COMPILED — the compiler could not be built in this
sandbox (see the workspace README).

## stvp_header.rt

The model is the verified zlib decoder in the Rattle repository
(`examples/zlib`): a parser that takes from the front of a byte slice,
returns `Option`, and owes the verifier a bounds fact at every index.

### Constants (spec 2.1, 2.2)

`VERSION=0x01`, `SID_LEN=16`, `FIXED_HEADER=32`, `MIN_PACKET=48`,
`MAX_PACKET=1400`, `TAG_LEN=16`, `MAX_EXTS=8`. Constants appear in contracts
as `types.stvp_header-MAX_PACKET` etc. (the compiler's AnTT view of them, per
`rattle/docs/GUIDE.md` "Your types and constants").

### `Header` struct (ghost invariant `well_formed`)

The decoded header. The ghost field states the invariant every value must
carry: version is 1, the walked header length is inside the packet, and the
packet is under the ceiling. Code constructing a `Header` must prove the
invariant; code holding one may assume it — this is the
invariant-and-model mechanism of `GUIDE.md` (there via `Even`, here via the
zlib `Cursor` struct in `blocks/src/sink.rt`). What it does NOT prove: that
the fields match the wire bytes — that is the job of the parse contracts and
the vector corpus.

### `walk_exts(mut exts: &[u8], count: u8) -> Option<usize>`

The extension-area walk (spec 2.7). Each iteration matches the 2-byte record
header with a rest pattern (`[_, ext_len, _value @ ..]`, per
`format/src/bits.rt`), computes `span = 2 + ext_len`, and lets
`split_at_checked` fail to `None` on overrun — so the walk **structurally
cannot index past the input**; that is the whole anti-OOB trick of this crate,
lifted from how the zlib parser consumes its input. The `ensures walked`
clause exports the fact callers need: the returned length is at most the
slice length. It does not interpret extension contents (the size identity at
the caller is the only consumer of the lengths).

### `take_fixed(packet: &[u8]) -> Option<Header>`

The fixed-header parse. The four-element slice pattern (`&[ver, typ, flags,
sid_len, rest @ ..]`, per `format/src/zlib.rt`) makes under-reads impossible
rather than checked. Version and sid_len are rejected before anything else is
touched (fail-closed ordering of spec 2.1). The 12-field pattern on `after_sid`
decodes epoch, seq (via `u64::from_be_bytes`, per
`library/core/src/num/bytes.rt`), payload_len and ext_count in one match.
Then the size identity of spec 2.1 — `header_len + payload_len + tag ==
packet_len` with 48 ≤ len ≤ 1400 and `tag = 0` only for CLIENT_HELLO (spec
2.5) — is checked before any allocation. The session ID is copied into the
owned array so no borrow of the packet survives.

What the `ensures` clauses prove: if `Some(h)` comes back, then
`FIXED_HEADER ≤ h.header_len ≤ h.packet_len ≤ length packet` — the parser's
output is always inside the packet it was given. What they do NOT prove:
cryptographic validity (the AEAD tag is only counted, never checked), or that
the packet came from the network legally.

### `valid(h: &Header) -> bool`

Field rules separate from byte layout: version, reserved flag bits (3–7)
clear, ext_count ≤ 8, size bounds, payload_len headroom. Separate so tests can
build a `Header` directly and reuse the same rules, and so each rule is one
small, checkable fact rather than one big conjunction.

### `parse(packet: &[u8]) -> Option<Header>`

The exported entry point the interop harness calls per vector: `take_fixed`
plus `require(valid(&h))?`. The `?`-protocol helper in `parser.rt` is the
zlib example's own verified `require` (its contract is quoted in
PROOF_OBLIGATIONS.md R1).

### `serialize_fixed(h: &Header) -> Vec<u8>`

The 32-byte encoder. Its `ensures { length result ≡ 32 }` is the encoder-side
memory-safety theorem: the output is always exactly 32 bytes (4 + 16 + 1 + 8 +
2 + 1 pushes), so a caller with a 32-byte buffer can always take it. The
`requires { h.payload_len ≤ 65535 }` is exactly the obligation the inner
`as u16` cast must discharge — the encoder cannot silently truncate a length.
What it does NOT prove: that serialization inverts parsing on every input
(that round-trip theorem is future work once the compiler exists; the
in-crate tests check the length part today).

### Tests

Three `#[test]` oracles (empty packet, 47-byte packet, 32-byte serialization).
Upstream semantics per `tests/runner/README.md`: tests are proved like any
function, run in their own process, and a false `assert!` fails the run.

## stvp_replay.rt

The replay window as a pure decision machine, per spec 3.5: right edge
`highest` (monotonic), 1024-slot bitmap indexed by distance-from-edge, four
disjoint verdicts.

### `ReplayWindow` (ghost invariant `sane`)

The invariant ties the array to its meaning: slot i reflects whether
`highest - i` was seen. Every method must preserve it.

### `contains` / `classify`

Membership is exactly the window: `highest - 1024 < seq ≤ highest`.
`classify` is the accept-or-reject determinism core — the same (window, seq)
pair always yields the same verdict, because the branches are disjoint and
total. The bitmap probe happens only under `contains`, which is the bounds
fact that makes the index legal (obligation L1).

### `slide(seq)` — requires `seq > highest`

The sliding step, guarded by a `requires` so the edge is **monotonic-right**:
the window never moves backward, which is what prevents resurrecting stale
sequence numbers. The copy re-homes every old slot at its new distance; the
`ensures kept` clause states the property the whole design exists for: **the
slide preserves rejected-ness** — a number already seen stays seen (or falls
out left as stale), so no window advance can let a replay through. What it
does NOT prove: tolerance of real-world reordering patterns (that is a
statistical claim; the spec's 11 ms at 1 Gbit/s argument stays in the spec).

### `mark(seq)` — requires in-window

Sets one slot. `ensures marked` + `ensures rest`: exactly one bit flips, so
marking cannot silently change another number's verdict.

### `admit(&mut self, seq) -> bool`

The receive path: classify, then slide or mark. Its key `ensures` —
`result ≡ false → self.new ≡ self.old` — says a rejected packet leaves the
window **untouched**: rejection has no side effects, so verdicts are stable
under attack (an attacker replaying packets cannot mutate the window state
they will be judged against later).

## parser.rt

The 13-line verified precondition helper, in the exact shape of
`examples/zlib/format/src/parser.rt`: `require(holds: bool) -> Option<()>`
with the input-preservation contract. This is what lets `?` fold validation
into the `None` path throughout the crate.

## What this crate does not claim (summary)

1. No cryptographic validity: AEAD, nonces, keys, signatures are out of scope;
   the parser stops at the AAD boundary.
2. No network behavior: reordering statistics, timers, congestion, multi-hop.
3. No spec-formalization proof: "matches TRANSPORT_SPEC.md" is enforced by the
   shared JSON corpus against both implementations, not by a theorem.
4. Nothing is verified yet: every contract above is written, none checked —
   see PROOF_OBLIGATIONS.md for the obligation-by-obligation account.
