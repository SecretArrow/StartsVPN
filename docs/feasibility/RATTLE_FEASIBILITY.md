# Rattle / AnTT Technical Feasibility Assessment for the StarsVPN (STV) Node Core

**Program:** StarsVPN decentralized post-quantum VPN — node core engineering
**Scope:** Rattle/AnTT adoption feasibility for the node core, per the StarsVPN master directive
**Evidence base:** Anthropic Rattle repository, cloned read-only at `/home/z/my-project/rattle-study/rattle`; all citations are paths in that tree
**Date:** 2026-12-19
**Prepared by:** Subagent 1/15, Rattle/AnTT feasibility track

---

## 1. Executive summary

Rattle is a real, working, dependently-typed systems language whose marquee demonstrations — a verified zlib codec, a verified expression-language compiler proved down to x86 bytes, and a verified ray tracer with SIMD and threads — are directly relevant in *shape* to what the StarsVPN node core does: parse untrusted binary input, transition state machines, and account for resources. The language's contracts (`requires`/`ensures`), its verified O3 backend, and its proof-of-absence-of-undefined-behavior down to an x86-64 Linux executable are genuine and documented in the repository (`rattle/README.md`, `rattle/examples/zlib/README.md`, `rattle/examples/exprc/README.md`).

Rattle is nevertheless **not deployable for StarsVPN production today**, for five independent reasons, each of which is stated by the project itself:

1. **Project status.** "Research preview. Not maintained and not accepting contributions" (`README.md`, line 3), with an explicit warning that it "is not security audited, so it should not be used for deployment or verification of untrusted or malicious code" (`README.md`, lines 5-6). StarsVPN node cores process exactly the untrusted, malicious-input class that warning names.
2. **Single target.** Only x86-64 Linux, freestanding, "no glibc" (`rattle/README.md`, Limitations; root `README.md`, Open questions: "We currently only support x86-64 Linux with no glibc"). No ARM deployment path, no Windows/macOS/Android/iOS clients.
3. **Verification scope is one userspace Linux process.** "Rattle currently verifies a single userspace Linux process" (root `README.md`, Open questions). A decentralized VPN protocol's correctness claims are mostly *distributed* (consensus, payment ledgers, identity), which Rattle cannot even express today.
4. **No cryptographic library.** The standard library ships no crypto primitives and no TLS. The only randomness is the raw `getrandom` syscall wrapper (`rattle/library/std/src/os/linux.rt`, line 2584), and the library's own hasher is documented as "isn't cryptographic" (`rattle/library/core/README.md`, line 160). Post-quantum cryptography would have to be written, specified, and proven from scratch.
5. **Known soundness holes and unproven trusted base.** `rattle/docs/THREAT_MODEL.md` lists open holes (stale AnTT caches that "have accepted false statements", custom-axiom inference hazards, misleading contracts), states that the kernel of AnTT is new and "no person has read the kernel line by line", and that the front end "silently miscompiles some programs" with bugs "still open and unlisted".

Our own build attempt corroborates the resource problem: the documented bootstrap requires **4-6 hours on 12 cores / 32 GiB** (`rattle/README.md`, Building from source), while our 2-core / 4 GiB sandbox failed at **Stage 0** — the Cargo build of AnTT itself — with `antt-refiner` killed by SIGKILL, the classic out-of-memory signature (see `BUILD_LOG_EXCERPT.txt` in this directory).

**Recommendation (aligned with the master directive):** Rattle is a credible *research* vehicle for the highest-value, pure-function parts of the node core — the wire-format packet parser and the handshake state machine — where its verification story is strongest and the stdlib suffices. The production node core stays in stable Rust with identical protocol specs, API contracts, and test vectors, so a verified Rattle implementation can be swapped in later if, and only if, the long-term adoption triggers in Section 9 are met. Proofs in Rattle must never be described as "security" guarantees: they cover absence of undefined behavior and functional correctness against contracts, not cryptographic strength, side channels, liveness, or distributed-systems properties.

---

## 2. What Rattle is: architecture

Rattle ("Rust-like, dependently-typed language", root `README.md`) is a three-artifact research program:

- **`rattle/`** — the language: compiler, program logic, standard library, examples (`rattle/README.md`, Layout table).
- **`antt/`** — AnTT, the proof assistant (a predicative Cartesian cubical type theory, "most directly inspired by (Cubical) Agda and cooltt", `antt/README.md`) in which Rattle contracts and proofs are written.
- **`x86-model/`** — a formal model of x86-64 processors and Linux user-space processes, in both Lean and AnTT (`x86-model/README.md`), against which compiled executables are proved.

The verification pipeline, as documented:

1. **Surface language → MIR.** Rattle source is lowered to MIR, the compiler's intermediate representation, which has "fully defined formal semantics" (root `README.md`, Overview). Caveat: "Because the surface language does not currently have defined semantics, the frontend's compilation of Rattle source to MIR is trusted" (root `README.md`, line 38).
2. **Contracts → proof obligations.** `requires`/`ensures` clauses are AnTT propositions attached to functions; the compiler "turns each function into proof obligations, discharges the routine ones from the borrow checker, and leaves the rest to a tactic or handwritten proof" (`rattle/README.md`, How it works). Most goals go to a default tactic (`rattle/docs/GUIDE.md`, Proofs); remaining goals are AnTT proof terms the developer writes (`rattle/docs/BY_HAND.md`).
3. **MIR → x86 via verified backends.** "the compiler then lowers MIR into an x86 Linux executable via its verified backends, and each backend has to prove that it preserves the original program's semantics" (root `README.md`, line 38). The backend's theorem carries proofs down to the executable for programs without foreign code (`rattle/README.md`, How it works).
4. **Machine model.** Theorems bottom out in the x86/`UserMachine` model ("a formal model of x86 processors and Linux processes", root `README.md`), which is *tested* against real hardware, not proven equivalent ("That real systems behave as the model says is tested, not proved", `x86-model/README.md`, Validation).

**Bootstrap chain** (`rattle/README.md`, Bootstrapping): the Rattle compiler is written in Rattle, so AnTT (built by Cargo in Rust) first runs "a small Rattle compiler that is itself written in AnTT, with a reference front end and a simple, verified backend"; that builds the real compiler, which "then rebuilds itself multiple times, ending with two O3 builds that must match byte for byte". The final `rattle` executable is *not* verified — it statically links AnTT and musl and is built without checking proofs — so the backend's proofs are additionally rechecked with AnTT alone (`rattle/bootstrap/recheck/README.md`, referenced from `rattle/README.md`).

**Trusted base** (`rattle/docs/THREAT_MODEL.md`, What is trusted): AnTT's kernel, elaborator and cache; the front end; the semantics definitions and library contracts; the machine model; the driver; the `rattle` executable itself; and the build (Bazel, caches, SHA-256). The borrow checker and proof generator are *not* trusted because AnTT checks their output.

---

## 3. Verified capability inventory (what Rattle has actually demonstrated)

| Capability | Evidence |
|---|---|
| End-to-end verified decompression/compression (binary format parsing) | `rattle/examples/zlib/README.md`: zlib (RFC 1950/1951) with a ~500-line reference decoder as the spec; three implementations prove the same theorem, including inline AVX-512 assembly; `#![total]` proven to terminate and never panic |
| Verified compiler to x86 executables | `rattle/examples/exprc/README.md`: "when Linux loads and runs the bytes it emits, they print what the interpreter returns", proved through `Prints`/`Correct` against the user-level x86 model |
| Verified floating-point/SIMD/threaded code | `rattle/examples/ray_tracer/README.md`: proved "from the physics over real numbers down to floating point, SIMD and threads" |
| Memory safety by default, including `unsafe` blocks | Root `README.md`, Correctness; `rattle/README.md`: "verified unsafe code: `unsafe` blocks are verified along with everything else, so a verified program without foreign code has no undefined behavior" |
| Termination and deadlock-freedom machinery | `rattle/docs/GUIDE.md`, Threads: `Mutex<T, Leveled>` with lock levels; `#[total]` requires termination measures; proofs only under a fair run assumption |
| IO contracts | `rattle/tests/programs/cat/src/main.rt`: `requires io` / `always io` / `ensures io` clauses over the process's system-call log, proven for a stdin→stdout copier |
| TCP/UDP sockets, DNS, files, threads in stdlib | `rattle/library/std/src/net/{tcp,udp,socket,dns}.rt`, `rattle/library/std/src/fs/`, `rattle/library/std/src/thread/` — present and mostly proven *safe*, with contracts stating which syscalls each call makes (`rattle/library/std/README.md`) |
| Agent workflow for writing proofs | `skills/rattle/SKILL.md` and `skills/antt/SKILL.md`: instruct models to iterate with `bazel run //PACKAGE:NAME.dev`, copy goal text verbatim, write loop invariants, and never weaken contracts to pass |

What the library *lacks* is equally documented: `os::linux` "only has some system calls, and it doesn't have `mmap` or `io_uring`" (`rattle/docs/GUIDE.md`, What is missing); no process spawning; most modules "don't have functional contracts yet" (same section); the only hashing is non-cryptographic (`rattle/library/core/README.md`, line 160); no crypto crate exists anywhere in `rattle/library/` (directory listing: `access, alloc, arena, bump, core, global, heap, os, std, third_party`).

---

## 4. Capability matrix for the 12 StarsVPN node-core items

Verdicts: **SUPPORTED** (mechanism exists today and is demonstrated), **PARTIAL** (exists but with material gaps), **UNSUPPORTED** (no mechanism today).

| # | Node-core capability | Verdict | Evidence and reasoning |
|---|---|---|---|
| 1 | Network protocol parsing | **PARTIAL** | Byte-level parsing is proven practice: `rattle/library/std/src/net/{parse,encoding,ipv4,ipv6,socket_addr}.rt` ship address parsing; `rattle/examples/zlib/format/src/zlib.rt` and `bits.rt` show verified binary-stream parsing with slice patterns (`let &[cmf, flg, ..] = stream else { return None }`). But a *VPN* protocol runs over UDP/TCP with async timing, retransmission, and fragmentation; stdlib sockets exist (`std/src/net/tcp.rt`, `udp.rt`, proven safe, `#[unconfined]`), yet the Guide notes no `io_uring`/`mmap` (`rattle/docs/GUIDE.md`, line 278), and the ray tracer is the only threaded+SIMD exemplar. Handshake-protocol-scale parsing (like TLS) has no demonstrated equivalent; zlib is single-stream, request/response-free. |
| 2 | Binary packet parsing | **SUPPORTED** | This is Rattle's strongest suit. The zlib example proves a decoder against a reference implementation, including bounds discipline (`require(distance <= out.len())?` in `rattle/examples/zlib/README.md` code sample; `format/src/bits.rt` `next`/`number`/`expect` with `ensures fits` bounds contracts). Bit-level and byte-level parsing with proof-level length discipline is directly transferable to STV wire formats. Caveat: the examples target well-formed-format definitions; adversarial-input verification is explicitly outside the project's own security claim (`README.md` warning). |
| 3 | Serialization / deserialization | **PARTIAL** | Proven *deserialization* is demonstrated (zlib `decode`, exprc's `assemble`/`encode`). Serialization is proven in the sense that `compress`/`deflate` have `ensures` tying output to a reference (`rattle/examples/zlib/README.md`, contracts of `compress`). But there is no general serde framework, no derived binary codecs, and no JSON/protobuf-style infrastructure; `serde_json` appears only inside the *AnTT toolchain itself* (bootstrap log, Cargo deps of `antt`), not in the Rattle stdlib. Every STV codec would be hand-specified with a `twin` in AnTT, which the exprc README admits "is a little ugly" (`rattle/examples/exprc/README.md`). |
| 4 | Bounds checking | **SUPPORTED** | Core language mechanic: "`a[i]` → you prove `i` is in bounds" (`rattle/docs/GUIDE.md`, operator table); no run-time checks; out-of-bounds is a proof obligation, and `wrapping_add` etc. exist for opting out. The `Vec::at` example in root `README.md` shows an accessor with *no* run-time check whose callers prove `index < length self.now`. This is precisely the discipline a VPN packet parser wants. |
| 5 | Resource accounting (memory, fds, threads) | **PARTIAL** | Allocation is a first-class proof object: `Allocator` "lends each block and issues one right to free it", with proofs ruling out use-after-free/double-free (`rattle/library/core/README.md`, line 9); `try_` methods give `Err` on exhaustion (`rattle/library/std/README.md`). **But**: "A verified program can still abort by running out of a resource, such as stack, heap or threads, and the backend's theorem allows a stack overflow at any call" (`rattle/docs/THREAT_MODEL.md`, lines 14-15); the Guide confirms no mechanism to rule out stack/heap overflow exists ("currently don't provide a mechanism to rule them out", root `README.md`, Open questions). Per-peer quota enforcement would be ordinary verified `u128` arithmetic (types exist: `rattle/library/core/src/num/endian.rt` line 90) — supported — but *total* resource-bounds guarantees are not available. |
| 6 | State transitions (handshake, connection FSMs) | **SUPPORTED** (as a modeling capability) | Enums with contracts, pattern matching, ghost invariants on structs (`ghost even: { n % 2 ≡ 0 }`, `rattle/docs/GUIDE.md`, Invariants and models), and model types (`impl Model`) map an FSM to a mathematical value and prove each transition preserves the invariant. Nothing in the repo demonstrates a network FSM specifically, so the verdict rests on demonstrated primitives rather than a precedent example; the ray tracer's claim decomposition and zlib's `loop` invariants (`ensures { result leaving input.new ≡ ... }`) show the pattern works at this scale. |
| 7 | Payment accounting (channel balances, ledgers) | **PARTIAL** (mechanism yes, precedent no) | Exact integer arithmetic (`u128` exists per `core/src/num/endian.rt`; `ℤ` in contracts, `rattle/docs/REFERENCE.md` line 113), sorted maps with contracts (`std/src/collections`, `BTreeMap` specs in `std/README.md`), and `#[total]` termination make a local ledger provable against a spec. But payment correctness in a *decentralized* system is a multi-party property; Rattle "currently verifies a single userspace Linux process" (root `README.md`, Open questions) and the project itself names "theorems for large distributed systems" as an open question. Only single-process, single-node accounting is even expressible. |
| 8 | Cryptographic protocol orchestration | **UNSUPPORTED** | No cryptographic primitives in the library (grep across `rattle/library/` finds only the note that `FoldHasher` "isn't cryptographic", `core/README.md` line 160; no AES/ChaCha/SHA-2/X25519/ML-KEM modules exist). Randomness is only the raw `getrandom` syscall wrapper with an IO-contract saying "such a call *could* give this result" (`std/src/os/linux.rt` lines 2584-2592; `std/README.md` line 14: "`Made` … says that such a call could give this result, and not that one happened"). No constant-time guarantees: "We can prove termination but can't show liveness or security properties around timing or side channels" (root `README.md`, Open questions). A post-quantum VPN's core function is therefore unbuildable-in-Rattle today without writing the entire PQC stack from scratch as verified code — and even then, Rattle could not prove the properties that matter most (indistinguishability, timing resistance). |
| 9 | Node identity validation (signatures, attestation) | **UNSUPPORTED** | Depends entirely on crypto primitives (signature verification) that the library does not have (see #8). Parsing and policy logic *around* identity (e.g., verifying a cert's structure, checking expiry against `std::time`) would be plain verified code, but the cryptographic validation step has no building blocks and FFI to a C crypto library voids the guarantees: each foreign function's contract "becomes an axiom, and one false axiom voids every guarantee, including memory safety" (`rattle/docs/THREAT_MODEL.md`, With foreign code); such programs are "only verified down to MIR" (same section). |
| 10 | Configuration validation | **PARTIAL** | All the parsing machinery exists: `&str`/`String` with proven methods, `env::var` and argument access (`std/src/env/strings.rt`: `args_os` with `ensures` over the argument list), `fs` for reading files, `path` for path handling. A config validator is exactly the kind of small pure-function crate Rattle handles well (cf. `tests/first_programs/word_frequency`, cited in `rattle/docs/GUIDE.md`, proven safe with zero contracts). The gap is ecosystem (no serde-based config, no TOML/YAML parsers in stdlib; `library/third_party/` ports are mostly data structures and math, not config formats). |
| 11 | Memory safety | **SUPPORTED** (with stated scope) | The headline property: "Has no undefined behavior, for any input and any thread schedule" for every run of a verified executable (`rattle/docs/THREAT_MODEL.md`, lines 10-11); unsafe code verified too; the O3 backend is fully verified and self-hosted (root `README.md`, Fast binaries). Scope limits: only for programs without foreign code; the `rattle` executable used to produce binaries is itself unverified; stack-overflow aborts at any call are permitted by the backend theorem; the machine model match is tested, not proved (`rattle/docs/THREAT_MODEL.md`, The machine). Per the master directive we record: memory-safety proofs ≠ full security — they do not cover side channels, timing, or a malicious kernel. |
| 12 | Error handling | **SUPPORTED** (with a termination caveat) | `Result`/`Option` with contracts, `?` operator, and `#[never_panics]`/`#[total]` tiers give a graded, provable failure story (`rattle/docs/GUIDE.md`, contract-clause table). Panics abort with SIGILL and run no destructors — "There is no unwinding" (`rattle/docs/GUIDE.md`, Panics abort) — which is acceptable for a node core that treats a panic as a crash-and-restart. The zlib `decompress` contract shows exhaustive error semantics: `Ok n`, `Err Error.Invalid` (stream malformed), `Err Error.TooSmall` (buffer bound), each tied to the reference decoder (`rattle/examples/zlib/README.md`). Caveat: aborts by resource exhaustion remain outside contracts (see #5). |

**Summary:** 4 SUPPORTED, 5 PARTIAL, 3 UNSUPPORTED. The three UNSUPPORTED items — cryptographic orchestration, identity validation, and (at any level beyond a single process) distributed payment correctness — are the defining functions of a VPN node core, which is why the production decision below keeps production in Rust.

---

## 5. Hard limitations

1. **Target matrix.** "Rattle only supports x86-64 Linux" (`rattle/README.md`, Limitations); "We currently only support x86-64 Linux with no glibc" (root `README.md`, Open questions). Binaries are freestanding/musl-linked. No cross-compilation story, no package registry ("doesn't provide any package registry", root `README.md`, Open questions), Bazel-monorepo-driven ("assumes a monorepo-like setup driven by Bazel", same section). StarsVPN's ARM servers, edge gateways, and client platforms are out of reach.
2. **Stdlib gaps.** No process spawning; `os::linux` lacks `mmap` and `io_uring` (`rattle/docs/GUIDE.md`, line 278); no async runtime (a `Future` trait exists in `core/src/future.rt` but there is no executor, reactor, or tokio — `library/third_party/tokio` contains only a LICENSE file); most library modules lack functional contracts (`rattle/docs/GUIDE.md`, What is missing).
3. **Verification scope.** One userspace Linux process; no story for distributed systems, kernels ("needs a freestanding target, model of the hardware, and assembly stubs", root `README.md`, Open questions), or multi-language composition ("Calls to C take their declared contract as an axiom, and no theorem covers the resulting executable", same section).
4. **Research-preview status.** Not maintained, no security audit, hostile-input verification explicitly disclaimed (`README.md` warning), front end known to "silently miscompile some programs" with "some still open and unlisted" bugs (`rattle/docs/THREAT_MODEL.md`, Known bugs / Testing).
5. **Known holes from THREAT_MODEL.md** (all cited from that file): stale AnTT caches have produced accepted false statements; custom axioms whose meaning depends on build order "can verify a false contract, including under Bazel"; editing during a build can verify earlier text; contracts can mislead (a `Some LIMIT` pattern "binds a new variable and matches any `Some`"); unlinked libraries can carry false contracts; the machine model "is known to miss some rare executions".
6. **No side-channel or liveness story.** "Rattle makes no claims about time, memory usage or side channels" (`rattle/docs/THREAT_MODEL.md`, line 17) and cannot prove liveness (`README.md`, Open questions) — both central to VPN security reviews.
7. **Missing language features** that a porting effort would hit: no `static mut`, `union`, `repr(packed)`, `asm!`, `core::arch`, `include_bytes!`, no procedural macros or build scripts (`rattle/docs/GUIDE.md`, What is missing; `rattle/docs/REFERENCE.md` line 520).

---

## 6. Build feasibility in constrained environments

**Documented requirement.** "Bootstrapping the compiler takes four to six hours on 12 cores with 32 GiB of memory. You will need rustup, network access, Bash 4.4 or later … and the x86 model in `../x86-model`" (`rattle/README.md`, Building from source). Merely *using* a built compiler needs "x86-64 Linux with AVX2, 16 GiB of memory, about 10 GB of disk" (`rattle/README.md`, Getting started). Testing wants "32 GiB of memory and 100 GB of disk" (`rattle/README.md`, Testing). AnTT alone "takes about 15 minutes and 9 GiB of memory" (`antt/README.md`, Getting started).

**Our sandbox.** 2 CPU cores, 4 GiB RAM. We started `./bootstrap.sh` in the cloned tree (log at `/home/z/my-project/scripts/rattle_bootstrap.log`). Discrepancy vs. the documented floor is a factor of **6x on cores and 8x on RAM**, and even the AnTT-only stage's 9 GiB exceeds our total memory.

**Observed outcome (quoted from the log; full tail in `BUILD_LOG_EXCERPT.txt`).** The run reached Stage 0 — Cargo building AnTT for `x86_64-unknown-linux-musl` with `-C opt-level=3 -C codegen-units=1` — and progressed through dependency and AnTT-crate compilation:

```
   Compiling antt-terms v0.0.0 (/home/z/my-project/rattle-study/rattle/antt/crates/antt-terms)
   Compiling antt-text v0.0.0 (/home/z/my-project/rattle-study/rattle/antt/crates/antt-text)
   Compiling antt-refiner v0.0.0 (/home/z/my-project/rattle-study/rattle/antt/crates/antt-refiner)
   Compiling antt-elab v0.0.0 (/home/z/my-project/rattle-study/rattle/antt/crates/antt-elab)
   Compiling antt-tactics v0.0.0 (/home/z/my-project/rattle-study/rattle/antt/crates/antt-tactics)
error: could not compile `antt-refiner` (lib)
Caused by:
  process didn't exit successfully: `... rustc --crate-name antt_refiner ... -C opt-level=3 -C linker-plugin-lto -C codegen-units=1 ...` (signal: 9, SIGKILL: kill)
warning: build failed, waiting for other jobs to finish...
```

`signal: 9, SIGKILL` with no compiler diagnostic is the kernel OOM-killer acting on a rustc process — consistent with single-crate compilation under `-C codegen-units=1` exceeding the 4 GiB budget while multiple rustc jobs ran in parallel. The log carries no timestamps; the wrapper script (`bootstrap_pid.txt`, PID 1695) was started at 02:20 sandbox time and the failure line was present by 02:25 when we captured the excerpt. At capture time the `bootstrap.sh` wrapper was still alive and Cargo was still finishing other crates, but Stage 0 had already reported failure and no later stage (AnTT-built first compiler, self-host rebuilds, byte-for-byte check) was ever reached.

**Conclusion on build feasibility.** A full bootstrap is not achievable in this sandbox class; it failed at the very first stage, on the toolchain written in Rust, before any Rattle-specific machinery ran. Options if experimentation is still wanted: (a) build on a 32 GiB machine and ship the resulting `build/rattle` binary in (the README's own suggested flow, "run `./bootstrap.sh build/rattle` to rebuild from your existing compiler in about 45 minutes", `rattle/README.md`); (b) limit parallelism and hope each individual crate fits 4 GiB (unproven; `antt-refiner` under `codegen-units=1` already did not); or (c) use `rattle build --unproved` for syntax-only experiments, which the docs warn "makes no guarantees … even safe code can corrupt memory" (`rattle/README.md`, Building without proofs) — acceptable only for syntax familiarization, not for any correctness claim. We did not verify a working compiler in this environment and no deliverable here assumes one.

---

## 7. Production decision gate (per the StarsVPN master directive)

Policy recap: Rattle for node-core research only if capabilities genuinely allow; production falls back to stable Rust with identical protocol specs, API contracts, and test vectors; never claim unproven targets or equate memory-safety proofs with full security.

| StarsVPN component | Decision now | Rationale (from evidence above) |
|---|---|---|
| Wire-format packet parser (PQ handshake records, data frames) | **Rattle PoC in research**; production in **Rust** | Capability #2/#4 are SUPPORTED; the zlib example is the exact shape of this problem. PoC goal: prove `decode(frame) ≡ twin.decode frame` with exhaustive `Err` semantics mirroring the Rust parser, and share test vectors. Production stays Rust because the toolchain is unbuildable here, unmaintained, and unaudited. |
| Handshake/connection FSM | **Rattle PoC** (invariant + model approach from `GUIDE.md`); production in **Rust** | Capability #6; smallest-risk demonstration of ghost invariants. |
| Crypto (PQ KEM/AEAD/keys), identity validation | **Rust only** (RustCrypto/AWS-LC etc.); no Rattle track | Capabilities #8/#9 UNSUPPORTED: no crypto stdlib, no constant-time proofs possible, FFI voids guarantees. |
| Payment/ledger logic | **Rust only**, with Rattle-side *pure-function* proofs of arithmetic helpers if a compiler becomes available | Capability #7 PARTIAL; single-process scope cannot express the distributed property that matters. |
| Config loading/validation | Rust; optionally mirror the pure validation closure as a Rattle exercise | Capability #10 PARTIAL; low value relative to toolchain cost. |
| Networking I/O (sockets, timers, async) | **Rust only** | No async runtime, no `io_uring`/`mmap`, sockets proven safe but `#[unconfined]` with weak functional contracts. |
| Cross-platform node builds | **Rust only** | Rattle is x86-64 Linux only. |

**Contract-parity requirement.** The Rust production parser and any Rattle twin must share: (1) the same normative spec text (RFC-style for each STV frame type), (2) the same test-vector corpus (valid/invalid/truncated/malformed frames), and (3) the same error taxonomy (`Error::Invalid`, `Error::Truncated`, `Error::TooSmall` style, mirroring zlib's `Error` enum). The Rattle PoC's `ensures { result ≡ twin.decode stream.now }` pattern (zlib README) is the template for "identical protocol spec" compliance.

---

## 8. Explicit trusted assumptions and what the proofs do NOT cover

If we ever act on a Rattle proof, the following must be stated in every artifact, all sourced from `rattle/docs/THREAT_MODEL.md` unless noted:

**Trusted (unproven) base:** AnTT's kernel/elaborator/cache (kernel "new, and no person has read the kernel line by line"); the Rattle front end (trusted to lower source to the intended MIR; known to silently miscompile some programs); the MIR semantics, program-logic definitions, theorem statements, and stdlib contracts; the x86/Linux machine models (tested, not proved, against reality); the driver; the unverified `rattle` executable plus its AnTT/musl linkage; and Bazel plus its caches and SHA-256. Open hole classes we must assume persist: stale-cache acceptance of false statements, build-order-dependent axiom meanings, edit-during-build staleness, misleading contract patterns, and unlinked/unproved library modules.

**What proofs do NOT cover (never claim otherwise):** real-hardware equivalence of the machine model ("is known to miss some rare executions"); resource exhaustion (stack overflow permitted at any call; heap/thread exhaustion aborts outside contracts); time, memory usage, side channels, or constant-time behavior; liveness (only termination, and only for `#[total]` under a fair scheduler); properties of programs with foreign code (verified down to MIR only; each FFI contract is an axiom); anything about distributed or multi-process behavior (verification scope is one userspace process); programs built `--unproved`; and defense against hostile build files, forged caches, or attackers on the build machine. Additionally, per the master directive and `README.md`'s own warning: **absence of undefined behavior is not a cryptographic or distributed-systems security guarantee** — a fully verified Rattle node core would still need a conventional security audit for protocol logic, cryptography, and operations.

---

## 9. Long-term adoption triggers (what must change in Rattle for production use)

Reassessment is warranted when all of the following become true (each maps to a current blocker cited above):

1. **Maintenance and audit.** The project exits research-preview status (today: "Not maintained and not accepting contributions", `README.md` line 3) and undergoes an independent security audit covering at minimum the AnTT kernel, the front end, and the stale-cache/axiom hole classes (`THREAT_MODEL.md`).
2. **A cryptographic path.** Either a verified crypto stack exists in the Rattle library (including constant-time proofs, which today are declared impossible: root `README.md`, Open questions) or verified FFI composition becomes real ("Is there a way that we can easily compose theorems across languages?", same section). Without one of these, the VPN core's essential function remains out of scope.
3. **Targets.** Support for StarsVPN's deployment set beyond x86-64 Linux ("More targets" is an open question), or StarsVPN converges on x86-64 Linux servers for the component in question.
4. **Resource bounds in contracts.** Stack/heap overflow ruled out contractually ("How should resource bounds look in contracts?", root `README.md`, Open questions) so a node core can prove it won't abort under load.
5. **Distributed-systems scope.** Verification beyond one process, or at minimum a compositional story for protocol arguments spanning processes ("Scaling verification" open question).
6. **Operable toolchain.** Bootstrap or prebuilt-binary distribution that works within StarsVPN CI budgets (today 4-6 h / 12 cores / 32 GiB; our 2-core/4 GiB sandbox failed at Stage 0), plus a package-management story beyond the Bazel monorepo.
7. **Ecosystem parity.** Async I/O runtime, `io_uring`/`mmap` coverage, and functional contracts for the networking modules that a VPN core needs (today absent per `GUIDE.md`, What is missing).

**Bottom line:** Rattle's verified binary-parsing and bounds-checking capabilities are real and impressive, and justify a bounded research PoC on the STV packet parser and FSM. Everything that makes a VPN node a VPN — cryptography, identity, distributed payments, cross-platform delivery, resource-bounded operation under adversarial load — is unsupported, unprovable, or out of scope today, and the project's own documentation says so plainly. Production remains stable Rust with identical specs and test vectors; Rattle graduates only through the triggers above.
