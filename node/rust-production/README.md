# StarsVPN Rust production node core — STVP wire workspace

Rust workspace implementing the **STVP v1 wire format** defined in
[`docs/protocol/TRANSPORT_SPEC.md`](../../docs/protocol/TRANSPORT_SPEC.md).
This workspace is the production node core's parsing and validation
foundation; it is built alongside the Rattle research proof-of-concept in
[`../rattle-research`](../rattle-research) (which shares the same vector
corpus, see `TEST_VECTORS_PLAN.md` §7.9).

## Layout

| Crate | Kind | What it holds |
|---|---|---|
| `crates/protocol-wire` | lib | The STVP wire format: header parse/encode, packet types, flags, extensions, replay window, fragmentation and bounded reassembly, TCP fallback framing. Zero external dependencies. |
| `crates/node` | bin | Node entry point: config file (TOML subset), banner, wire self-check. |
| `crates/cli` | bin | `starsvpn-cli` — `encode`, `decode`, `selftest`, `vectors` subcommands. |

## Implemented

- **Common header (TRANSPORT_SPEC §2.1):** cursor-based parse with the
  fail-closed order version → type → flags → sid_len → extension walk →
  size identity; byte-exact encode; round-trip equality.
- **Packet types (§2.4):** all 14 codes `0x01..=0x0E`; unknown dropped;
  `CLIENT_HELLO` tag-less per §2.5; reliable-plane and fragmentable
  predicates.
- **Flags (§2.1):** `FRAG`/`REKEY`/`PATH` with reserved-bit rejection.
- **Extensions (§2.7):** `u8 ext_type + u8 ext_len` records, duplicate
  rejection, unknown types skipped not rejected, `ext_count` 0–8.
- **Size identity (§2.1, §2.2):** `header + payload + tag == packet`,
  `48 ≤ packet ≤ 1400`, validated before any allocation (§9.1).
- **Replay window (§3.5):** 1024-bit sliding window, u64-wrap-safe
  arithmetic, `accept_slide`/`accept_mark`/`reject_replay`/`reject_stale`
  verdicts, side-effect-free `classify`.
- **Fragmentation (§2.6):** `FRAGMENT_INFO` decode and validation
  (`frag_total` 2..=16, `frag_index < frag_total`, `offset == index ×
  1352`), reassembly tracker with 8-group and 128 KiB caps, 10 s GC, and
  an injected timestamp source (no clock dependency).
- **TCP framing (§4.7):** stateful incremental decoder for partial input,
  `frame_len` 1..=1400 and `frame_type` 0x0001 enforcement, encoder.
- **Vector corpus conformance (§7.9):** 27 of the 28 shared vectors pass
  outright; the remaining one (`v08_client_hello_untagged`) is a corpus
  defect — see "Known corpus defect" below. 10/10 replay vectors, 7/8
  valid vectors, 10/10 invalid vectors.
- **Tests:** 6 integration test files plus in-module unit tests: round
  trips, one-test-per-error-variant, replay semantics, framing splits,
  fragment lifecycle, and corpus conformance via a hand-rolled minimal
  JSON reader (no serde, no network access needed to build or test).

## Known corpus defect (spec wins)

Vector `v08_client_hello_untagged` claims `ok: true` with
`header_len: 1000` on a 1024-byte packet, but its own bytes encode a
`PADDING` extension with `ext_len` 198 (header_len 232 under the §2.1
`u8 ext_len` encoding that vector `v05` uses) and `payload_len` 24. The
§2.1 size identity then requires 232 + 24 + 0 = 256 ≠ 1024, so a
spec-conforming parser must reject it. The generator padded the packet
to the §2.5 1024-byte floor but never raised `payload_len`; the expected
`header_len: 1000` matches a `u16 ext_len` draft encoding that the final
spec text (§2.1: "`ext_len` (0–255)") does not use. The vector file is
left untouched; the test suite documents the defect in
`tests/vectors_json.rs` and asserts the spec-correct rejection.

## Planned (not yet in this workspace)

The following are planned engineering work for the production node core;
nothing here is implemented yet and nothing below carries a date:

- Cryptography: ML-KEM-768 / ML-DSA-65, ChaCha20-Poly1305, AES-256-GCM,
  HKDF, and the §3.3 key schedule (the wire crate is deliberately
  crypto-free so it stays auditable and dependency-free).
- Handshake state machines (§3.8) and the session state machine (§4.2).
- Transport I/O: UDP socket loop, TCP fallback listener (§4.7 carrier),
  keepalive and idle timers (§4.5), PLPMTUD probing (§4.6).
- Multi-hop layered encryption (§5) and accounting integration (§6).
- The `starsvpn-node` binary is a research scaffold: it reads its config,
  prints an honest banner ("transport I/O not yet implemented"), and runs
  the wire self-check. It opens no sockets and carries no VPN traffic.

## Building and testing

The workspace pins the stable toolchain via `rust-toolchain.toml` and has
zero external dependencies, so it builds and tests fully offline:

```
cargo build -j1
cargo test -j1
```

`-j1` keeps the linker and rustc memory footprint low on constrained
machines (the development sandbox that bootstrapped this workspace has
4 GiB of RAM). The CLI's corpus runner is also usable by hand:

```
cargo run -p starsvpn-cli -- vectors ../../protocol/test-vectors/wire_vectors_v1.json
cargo run -p starsvpn-cli -- decode <packet-hex>
```
