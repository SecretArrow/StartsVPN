# StarsVPN (STV) — Final Validation Report

**Status:** v0.1-draft validation
**Date:** 2026-12-19
**Scope:** repository self-validation in a 4 GiB sandbox; independent audits remain required before any production claim.
**Validator:** subagent 15 of 15 — independent build/test validation. Every cell below is backed by a command actually executed in this sandbox (log files under `docs/qa/log-*`) or by a named file read. Nothing described as unvalidated was claimed as validated.

---

## 1. Build & test matrix

| Component | Method | Result | Evidence |
|---|---|---|---|
| Rust workspace, incremental `cargo test -j1 --workspace` | executed (timed, 0.13 s wall) | PASS — 65 passed, 0 failed, 0 warnings | `docs/qa/log-cargo-test.txt` |
| Rust workspace, from-scratch `cargo test -j1 --workspace` (fresh `CARGO_TARGET_DIR=/tmp/stv-clean-target`) | executed (timed, 3.20 s wall: 3.08 s build + tests) | PASS — 65 passed, 0 failed, 0 warnings | `docs/qa/log-cargo-test-clean.txt` |
| Rust release build, incremental `cargo build -j1 --release --workspace` | executed (timed, 1.71 s wall) | PASS — 0 warnings, 0 errors | `docs/qa/log-cargo-release.txt` |
| Rust release build, from-scratch (fresh `CARGO_TARGET_DIR=/tmp/stv-clean-target`) | executed (timed, 1.64 s wall) | PASS — 0 warnings, 0 errors | `docs/qa/log-cargo-release-clean.txt` |
| CLI selftest `cargo run -j1 --quiet --bin starsvpn-cli -- selftest` | executed (timed, 0.02 s wall) | PASS — "selftest: ALL PASS" (7 replay ladder + 4 framing/fragment checks) | `docs/qa/log-cli-selftest.txt` |
| CLI vectors vs corpus `… -- vectors protocol/test-vectors/wire_vectors_v1.json` (run from repo root; also run earlier from the workspace dir with the relative corpus path, same result) | executed | 27/28 PASS, 1 FAIL = v08 rejected as documented corpus defect — expected result, exit 0 | `docs/qa/log-cli-vectors-reporoot.txt`, `docs/qa/log-cli-vectors.txt` |
| Vector corpus arithmetic (v08) cross-check | manual byte-level arithmetic with Python (stdlib only) over the committed JSON | v08 confirmed a corpus defect; spec-correct verdict is rejection (arithmetic in §3a below) | `protocol/test-vectors/wire_vectors_v1.json` (v08 entry), `docs/protocol/TRANSPORT_SPEC.md` §2.1/§2.5 |
| Android scaffold (`clients/android-kotlin`) | source inspection only — not runnable in sandbox: no Android SDK, no Gradle, no JDK Android toolchain | Source scaffold present and coherent; compile pending on dev machine | §3c below; `clients/android-kotlin/README.md` |
| Rattle bootstrap (`node/rattle-research`) | not runnable in sandbox: 4 GiB RAM vs upstream 32 GiB documented minimum; both prior attempts OOM-killed at Stage 0 | Sources ready, compiler never built here; honestly documented in repo | `node/rattle-research/BUILD_AND_PROVE.md`, `docs/feasibility/RATTLE_FEASIBILITY.md` §6, `docs/feasibility/BUILD_LOG_EXCERPT.txt` |
| CI workflows (`.github/workflows/{ci,rattle-proof,release}.yml`) | static validation: YAML parse of all three (all OK), every referenced repo path checked, exact CLI invocations dry-run locally where the tool exists | Will-run with findings: fmt/clippy job would fail today (see §3e); no embedded secrets | §3e below; `docs/qa/log-cargo-fmt.txt`, `docs/qa/log-clippy.txt` |

### Verbatim cargo summary lines (from-scratch run, `docs/qa/log-cargo-test-clean.txt`)

```
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.06s
```

Sum: 0+3+18+6+5+8+10+0+11+3+1 = **65 passed, 0 failed** (verified by script over the log file, not by hand: `awk` over `docs/qa/log-cargo-test-clean.txt` printed `TOTAL PASSED: 65` for the incremental run; the from-scratch line set is identical).

Release builds (both incremental and from-scratch) printed zero `warning`/`error` lines; the logs contain only the three `Compiling` lines and `Finished 'release' profile [optimized] target(s)`.

---

## 2. Test inventory

Suite names as printed by `cargo test`, with counts (from `docs/qa/log-cargo-test-clean.txt`):

| # | Suite (binary) | Tests |
|---|---|---|
| 1 | `starsvpn_cli` — unittests `src/main.rs` (crates/cli) | 0 |
| 2 | `starsvpn_node` — unittests `src/main.rs` (crates/node, `config::tests`) | 3 |
| 3 | `starsvpn_protocol_wire` — unittests `src/lib.rs` (fragment, framing, header, replay unit tests) | 18 |
| 4 | `tests/fragment.rs` (protocol-wire integration) | 6 |
| 5 | `tests/framing.rs` (protocol-wire integration) | 5 |
| 6 | `tests/header_roundtrip.rs` (protocol-wire integration) | 8 |
| 7 | `tests/malformed.rs` (protocol-wire integration) | 10 |
| 8 | `tests/mini_json.rs` (module include; 0 direct tests) | 0 |
| 9 | `tests/replay_semantics.rs` (protocol-wire integration) | 11 |
| 10 | `tests/vectors_json.rs` (corpus conformance, incl. `v08_is_a_documented_corpus_defect`) | 3 |
| 11 | Doc-tests `starsvpn_protocol_wire` (`src/lib.rs` line 28) | 1 |
| | **Total** | **65** |

The total matches the sum of the per-suite `test result:` lines in §1 (65 passed, 0 failed).

---

## 3. Known findings

### (a) v08 vector corpus defect — severity: minor (corpus data, not code); action: none (vector file intentionally untouched)

`protocol/test-vectors/wire_vectors_v1.json` entry `v08_client_hello_untagged` declares `expect.ok = true`, but its bytes cannot satisfy the TRANSPORT_SPEC §2.1 size identity. Byte-level arithmetic, recomputed in this validation from the committed hex (Python stdlib, no repo code involved):

- `datagram_len` = 1024 bytes (hex string length / 2).
- Header walk per §2.1: fixed header 32 + `ext_count` = 1 extension of `ext_type 0x02 (PADDING)`, `ext_len = 198` ⇒ record size 2 + 198 = 200 ⇒ **header_len = 232**.
- `payload_len` (u16 at offset 29) = **24**; `tag_len` = **0** (CLIENT_HELLO is the only untagged type, §2.5).
- §2.1 identity: expected = 232 + 24 + 0 = **256 ≠ 1024** ⇒ `valid_size` false ⇒ reject. (Even with a tag: 232 + 24 + 16 = 272 ≠ 1024.)
- The 1024-byte §2.5 padding floor itself is spec-fine (48 ≤ 1024 ≤ 1400 holds); only the identity fails. The vector's `expect` block claims `header_len: 1000`, which would require the PADDING record to be 968 bytes — impossible with the u8 `ext_len` encoding of §2.1/§2.7 (max 2+255). The generator padded the datagram to 1024 with raw zero bytes outside any extension record instead of raising `payload_len` (1024 − 232 = 792 would have made the identity hold).

Conclusion: the spec-correct verdict is rejection; the CLI prints exactly this (`docs/qa/log-cli-vectors-reporoot.txt`): "FAIL v08_client_hello_untagged: KNOWN CORPUS DEFECT — generator padded the packet to 1024 but left payload_len=24; the TRANSPORT_SPEC 2.1 size identity (232+24+0 != 1024) correctly rejects it. Spec wins over the vector." The vector is asserted as a defect by `tests/vectors_json.rs::v08_is_a_documented_corpus_defect` (which also proves a fixed-up variant with `payload_len = 1024 − 232` parses fine — so the reject is purely the identity, not other fields). Vector file untouched, per conformance rules. 27/28 confirmed.

### (b) Rattle bootstrap OOM in sandbox — severity: major (for the research track, not for shipped code); action: documented, deferred to a 12-core/32 GiB+ machine

Both documented attempts failed at Stage 0 (the Cargo build of the AnTT toolchain, before any Rattle code ran):

- Attempt 1 (default parallelism): `error: could not compile antt-refiner (lib) … (signal: 9, SIGKILL: kill)` — kernel OOM-killer signature on this 2-core/4 GiB sandbox (`docs/feasibility/BUILD_LOG_EXCERPT.txt`, first capture; quoted in `RATTLE_FEASIBILITY.md` §6).
- Attempt 2 (`CARGO_BUILD_JOBS=1` retry): "FAILED again at Stage 0 — this time antt-elab (lib) was killed by the kernel (signal 9, SIGKILL — an OOM signature) even with a single build job. Conclusion: a 4 GiB sandbox cannot compile AnTT (upstream requires 32 GiB)." (`BUILD_LOG_EXCERPT.txt`, second capture, verbatim.)

`node/rattle-research` is source-ready: 4 `.rt` files (`src/lib.rt`, `src/parser.rt`, `src/stvp_header.rt`, `src/stvp_replay.rt`), `BUILD_AND_PROVE.md` (states "Nothing here has been executed yet" and points to the OOM), `PROOF_OBLIGATIONS.md`, `README.md` ("Status: SOURCE-READY, NOT YET COMPILED."), `BUILD.bazel`, and a `harness/` Rust driver. `rust-production` contains no rattle import (grep over all crate sources: zero hits). No proof was run in this validation and none is claimed.

### (c) Android compile pending — severity: info (documented status); action: none in sandbox (impossible)

`clients/android-kotlin`: 22 `.kt` files (19 main + 3 test). The 3 test files exist (`ConnectionStateMachineTest.kt` 276 lines, `StvpConstantsTest.kt` 54, `UsageMathTest.kt` 76) and reference real main classes: `ConnectionStateMachine` (`vpn/ConnectionStateMachine.kt:53`), `ConnectionState`/`SecurityProfile` (`vpn/ConnectionState.kt`), `StvpConstants` (`vpn/StvpConstants.kt:12`). `UsageMathTest` tests pure functions local to the test file (helper `totalBytes` defined in-test), consistent with its doc comment. Package declarations match directory paths (spot-checked 5: `App.kt` → `com.starsvpn.client`, `StarsVpnService.kt` → `com.starsvpn.client.vpn`, `KeyVault.kt` → `com.starsvpn.client.crypto`, `MainActivity.kt` → `com.starsvpn.client.ui`, `NodeDao.kt` → `com.starsvpn.client.data.db`). No binary artifacts: `find clients \( -name '*.jar' -o -name '*.apk' -o -name '*.class' -o -name '*.so' \)` returned nothing. README states "Nothing here was compiled; Kotlin syntax was self-reviewed only, and compile validation is pending on a developer machine." No Gradle wrapper JAR is committed (documented "Gradle wrapper notice" — a dev must run `gradle wrapper` first). Status remains: source scaffold, compile pending on dev machine.

### (d) Bouncy Castle class names need dev-machine confirmation — severity: minor; action: documented in source, fix-up limited to imports on first real build

`crypto/PqCrypto.kt` states the BC 1.79 class names (e.g. `org.bouncycastle.pqc.jcajce.provider.MLKEM.MLKeyPairGenerator`, `MLKEMParameterSpec.ml_kem_768()`, `BouncyCastlePQCProvider`) "were written from the BC 1.79 public documentation pattern, NOT from a compile in this sandbox"; if names drifted, only imports/specifier constants change. Also honest: `encapsulate`/`decapsulate` are `planned(...)` stubs today. This validation confirms the caveat is present and did not (and could not) compile-verify the names.

### (e) New findings from this pass — CI dry-run results (not previously reported by other agents' logs I was told to distrust)

1. **`cargo fmt --all --check` fails today** (68 diffs across 18 files, all pure line-wrapping style; no functional change). Log: `docs/qa/log-cargo-fmt.txt`. The `rust-check` job in `ci.yml` would therefore fail on its first real GitHub run until `cargo fmt --all` is applied and committed. Severity: minor (style only); action: reported, not fixed here (out of my task scope — fixing means a bulk reformat of the Rust workspace).
2. **`cargo clippy --workspace --all-targets --locked` fails today**: 1 error (`header.rs:322` — clippy `msvc`-unrelated lint `collapsible_if`-family: "left-hand side of `&&` has no effect", because `MIN_PACKET (48) > FIXED_HEADER_LEN (32)` makes `packet_len < MIN_PACKET && packet_len < FIXED_HEADER_LEN` reduce to the first term; behavior is correct — the second branch is dead by construction) plus 2 lib warnings (manual range-contains in `header.rs`; needless range-loop-index in `replay.rs`) and 3 test warnings (`useless_vec` in `framing.rs` tests). With CI env `RUSTFLAGS: -D warnings` and the explicit clippy step, `rust-check` fails on first run. Severity: minor (style/dead-code, zero behavior impact — the 65 tests incl. all malformed-input cases stay green); action: reported, not fixed (code changes were out of scope; none is a functional bug).
3. **`kotlin-check` job cannot pass from a fresh clone as-is**: it runs `./gradlew` (ci.yml line 201), but no `gradlew` wrapper is committed in `clients/android-kotlin/` (by documented design — "No binary wrapper JAR is committed from this sandbox", README "Gradle wrapper notice"). The job needs the wrapper generated first, or a `setup-gradle`-style step that tolerates its absence. Severity: minor (documented gap, deliberate no-binary policy); action: reported; verdict for that job: needs-wrapper-before-first-run (name exact missing path: `clients/android-kotlin/gradlew`).
4. **`rattle-proof.yml` `.rt` glob mismatch**: the "Verify research tree is non-empty" and proof-check steps glob `node/rattle-research/*.rt`, but the committed sources live in `node/rattle-research/src/*.rt` (4 files). With the current layout the non-empty check prints its "warning … job succeeds trivially" branch and the proof-check step would find `RT_COUNT = 0` via the same shallow glob in spirit (the `find node/rattle-research -name '*.rt'` inside the proof step is recursive and would find them; the `compgen -G "node/rattle-research/*.rt"` guard at the top would not). Net effect: inconsistent detection; the job still cannot proof-check (no compiler), and it is `continue-on-error: true` advisory by design. Severity: minor; action: reported; path fix is a one-line glob change to `node/rattle-research/**/*.rt`.
5. **`release.yml` references two docs that do not exist yet**: `docs/ci/INSTALL_GUIDE.md` and `docs/ci/UPGRADE_GUIDE.md` (missing from the repo). Both copies are guarded with `2>/dev/null || echo "note: … not present yet"`, so the job degrades gracefully and does not fail — recorded as needs-doc-before-release, not a run blocker. Severity: info; action: reported.
6. **`cargo deny` / `cargo audit` are not installed in this sandbox** (`cargo-deny`, `cargo-audit` absent), so the `rust-check` deny step and the `security-audit` job were not runnable here. Also no `deny.toml` exists anywhere in the repo; `cargo deny check` would run with default config (acceptable, but the policy file implied by ci.yml's comment is not committed). Severity: info; action: reported. Cell verdict: not runnable in sandbox: tool not installed.
7. **Confirmed-good CI facts**: all three workflow YAMLs parse (`yaml.safe_load` OK on `ci.yml`, `rattle-proof.yml`, `release.yml` — the exact self-check step ci.yml runs, reproduced locally with Python 3 + PyYAML); `scripts/ci/docs_lint.py` exists and passes on `docs/` ("docs-lint: 0 problem(s) found", exit 0); `node/rust-production/Cargo.lock` exists (the lockfile-presence guard passes); the exact ci.yml protocol-vectors invocation `cargo run --locked -p starsvpn-cli --bin starsvpn-cli -- selftest vectors` runs, exits 0, and prints the selftest (its trailing arg is ignored by the CLI's dispatcher — the vectors corpus is separately exercised by `tests/vectors_json.rs` and by the `vectors <path>` subcommand, both green); `ci.yml` contains no rattle reference (rattle stays only in `rattle-proof.yml` as an advisory, `continue-on-error: true`, workflow_dispatch + weekly cron job — matching `docs/ci/PIPELINES.md`); no workflow embeds any secret or personal token — the only credential reference is the standard `${{ secrets.GITHUB_TOKEN }}` in the gitleaks job (GitHub-provided default), plus `id-token: write` in the release provenance job, which is the documented SLSA intent; `.gh_token` is referenced by no workflow and does not exist in the repo tree.

**Blockers: none.** No finding above is a functional defect in code that ships; findings (e)-1 and (e)-2 would make the CI style/lint job red on its first GitHub run but do not affect the tested behavior of the workspace (65/65 with all malformed-input cases). Had any blocker existed, this report would say SHIP-NO.

---

## 4. Explicitly-UNvalidated list

None of the following was exercised by this validation, and nothing here may be read as evidence about them:

- **Transport I/O** — no UDP socket, no TCP framing over a real network, no tun device was opened; the framing/fragment logic was validated only at the pure-function and corpus level.
- **Crypto** — no AEAD, KEM, signature, or HKDF operation was performed (the workspace deliberately contains no cryptography; the spec's crypto sections remain unimplemented and unvalidated here).
- **Handshakes** — no CLIENT_HELLO/NODE_HELLO/CLIENT_FINISHED exchange, no cookie exchange, no rekey epoch transition was executed end-to-end.
- **Android runtime** — the Kotlin client was never compiled, never run on a device or emulator; its state machine, Room schema, Compose UI, KeyVault, and BC crypto integration are unvalidated (compile itself pending).
- **CI on real GitHub runners** — no workflow has ever run on GitHub; the YAML parses and its repo paths and local commands check out, but runner images, action versions (tag-pinned by proposal, SC-1), and secrets wiring are unexercised.
- **Rattle proofs** — no proof was checked; the compiler bootstrap never completed in this sandbox (two Stage-0 OOM kills), so absence-of-UB claims for `node/rattle-research` remain entirely unearned.
- **Release artifacts** — `release.yml` never ran: no cross-compilation, no reproducibility comparison, no SBOM, no provenance, no signing ceremony (deliberately failing until it exists).

---

## 5. Verdict

**PASS for repository self-validation scope**: the Rust workspace builds and tests clean from scratch (65/65, zero warnings, debug and release), the CLI selftest passes, the shared vector corpus yields the documented 27/28 with v08 rejected by spec-correct arithmetic (232 + 24 + 0 = 256 ≠ 1024), the Android and Rattle tracks are honest source-only scaffolds, and the CI workflows are YAML-valid with no secrets embedded — with the transport I/O, crypto, handshakes, Android runtime, CI on real GitHub runners, Rattle proofs, and release artifacts explicitly unvalidated as listed in Section 4.

---

## Addendum: remediation applied after the validation pass (2026-12-19, parent agent)

The findings in §3 items 1–2 above were reported by this validation run as
"action: reported, not fixed here". They have since been fixed in the same
working session, before the final commit and push:

- **`cargo fmt --all` applied** to the whole Rust workspace; a fresh
  `cargo fmt --all --check` now reports **0 diffs**. Pure line-wrapping
  reformatting, no functional change; the full suite re-run below stayed green.
- **Clippy error fixed**: the redundant `&&` guard at `header.rs:322`
  (`packet_len < MIN_PACKET && packet_len < FIXED_HEADER_LEN` — the second term
  is dead because `FIXED_HEADER_LEN (32) < MIN_PACKET (48)`) was collapsed to
  `if packet_len < FIXED_HEADER_LEN`. Behavior is byte-identical; the
  malformed-input tests (11/11) that pin these branches stayed green.
- **All clippy warnings resolved**: `manual_range_contains` in
  `framing.rs` (now `!(FRAME_LEN_MIN..=MAX_PACKET).contains(&len)`),
  `needless_range_loop` in `replay.rs` (now `iter_mut().enumerate()`), the
  `useless_vec`/`div_ceil`/loop-counter/overindented-doc items across test and
  CLI code (via `cargo clippy --fix` plus manual edits).
  `cargo clippy --workspace --all-targets` now reports **0 warnings, 0 errors**.
- **Workflow fixes** from the QA pass: `rattle-proof.yml` now globs
  `node/rattle-research/**/*.rt` (the old non-recursive glob could never match
  the `src/*.rt` layout); the `kotlin-check` job now installs Gradle 8.10.2 via
  `gradle/actions/setup-gradle` instead of validating a wrapper JAR that is
  intentionally not committed, so the job no longer fails by construction.
- **Re-verification after all fixes** (single combined run): clippy 0 findings,
  fmt 0 diffs, **65/65 tests passed**, CLI selftest ALL PASS, vectors **27/28**
  (v08 still spec-correctly rejected as the corpus defect), docs-lint 0
  problems, all 3 workflows YAML-parse.

No protocol semantics changed during remediation; the re-run totals match §2
exactly (65 passed, 0 failed). The verdict of this report (§5) is unchanged and now holds
without the style caveats.

