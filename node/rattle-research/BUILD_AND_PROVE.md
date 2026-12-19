# Build and Prove the STVP Rattle PoC

Every command below is **to be run on a machine that meets the requirements**,
not in the 4 GiB development sandbox. Nothing here has been executed yet.

## (a) Hardware requirements

From the upstream Rattle README: x86-64 Linux with AVX2, **32 GiB RAM** for
the bootstrap (16 GiB for ordinary use), ~10 GB disk, network access, gcc,
Bazelisk installed as `bazel`, rustup, and the sibling `../x86-model`
checkout. The bootstrap takes **4–6 hours on 12 cores / 32 GiB**.

Our sandbox (4 GiB) failed the bootstrap with an out-of-memory kill at the
AnTT compilation stage; see `startsvpn/docs/feasibility/BUILD_LOG_EXCERPT.txt`
and `docs/feasibility/RATTLE_FEASIBILITY.md` section 6. That is why this
document exists: the .rt sources are ready, the compiler is not.

## (b) Bootstrap the compiler

From the root of the Rattle checkout (the clone referenced by the program as
`rattle-study/rattle/rattle`, sibling to its `antt` and `x86-model` clones):

```sh
cd ../antt && rustup target add x86_64-unknown-linux-musl
./bootstrap.sh                        # result: build/rattle  (4-6 h on 12 cores)
# later rebuilds from an existing compiler (~45 min):
./bootstrap.sh build/rattle
```

## (c) Compile the STVP crate

Two routes, mirroring how the upstream examples build:

**Bazel route** (as every `examples/zlib/*/BUILD.bazel` does). From a Bazel
workspace whose `MODULE.bazel` maps the Rattle checkout as `@rattle` (see
`rattle/tests/outside` for the upstream pattern for using Rattle from your own
Bazel module):

```sh
bazel build //node/rattle-research:stvp
bazel test  //node/rattle-research:stvp          # runs the #[test] fns
```

A build verifies the whole crate: it **fails unless every proof checks**.
Fast iteration without verdicts: `bazel run //node/rattle-research:stvp.dev`.

**Direct route without Bazel** (syntax check / no verdicts, per
`rattle/docs/GUIDE.md` "Skipping proofs" — Rattle makes no guarantees for
these builds):

```sh
build/rattle build --unproved --crate-name stvp --output build/stvp \
  --library-crates core,os,access,heap,global,alloc,std \
  stvp=src/lib.rt,core,std
```

## (d) Run the JSON interop vectors

The corpus `startsvpn/protocol/test-vectors/wire_vectors_v1.json` (28 vectors)
is fed to the parser by the small Rust harness in `harness/`:

```sh
cd harness && cargo run --release -- \
  --vectors ../../../protocol/test-vectors/wire_vectors_v1.json \
  --rattle-binary ../../path/to/build/stvp
```

The harness (a plain Rust program, unverified, test tooling only) drives the
compiled Rattle executable over stdio: one vector per line, the executable
answers with the decoded fields or the reject reason, and the harness compares
against the `expect` block of each vector. Replay vectors call the pure
`replay_window_check` entry point the same way. To cross-check the Rust
production core, point the same harness at the core's parser binary instead —
the corpus, not either implementation, is the arbiter.

## (e) What counts as PoC success

1. `bazel build //node/rattle-research:stvp` completes on the 12-core/32 GiB
   machine — meaning **every proof obligation in PROOF_OBLIGATIONS.md checked**
   (a passing build prints nothing about proofs except any axioms).
2. `bazel test //node/rattle-research:stvp` passes: the in-crate `#[test]`
   oracles hold.
3. The harness reports **28/28 vectors match** — the Rattle parser and the
   Rust production core produce identical decode verdicts and fields on the
   whole corpus.

All three together — compiles, proofs checked, vectors match — are the
evidence that the PoC succeeded. Anything less is reported honestly as what
it is; nothing in this workspace should be described as verified until then.
