# Rattle Syntax Cheatsheet (verified against the Anthropic Rattle repository)

For StarsVPN engineers evaluating or prototyping in Rattle. Every construct below was read
directly in the cloned tree at `/home/z/my-project/rattle-study/rattle`; the source file is
cited next to each item. Rattle "should feel familiar if you know Rust" (`rattle/docs/GUIDE.md`,
line 3), so only the differences and the contract layer are emphasized here.

---

## 1. Files and crate layout

| Path | Contents (from `rattle/docs/GUIDE.md`, Setting up a crate) |
|---|---|
| `src/*.rt` | Code and contracts. Code without contracts may use `.rs` (the Rust dialect) |
| `specs/` | AnTT definitions that contracts refer to |
| `proofs/` | AnTT proofs |
| `lemmas/` | Proofs other crates may import |
| `BUILD.bazel` | `rattle_library` or `rattle_binary` rule |

Crate root is `src/main.rt` or `src/lib.rt`. The Rust dialect is enabled crate-wide with
`#![dialect(Rust)]`; in it, overflows and bad indices panic, floats can be NaN, and functions
default to `#[unconfined]` (`rattle/docs/GUIDE.md`, Starting without proofs).

```python
# BUILD.bazel  (rattle/docs/GUIDE.md, "Setting up a crate")
load("@rattle//bazel:rules.bzl", "rattle_binary")
rattle_binary(
    name = "program",
    deps = ["@rattle//library/std"],
)
```

## 2. fn syntax and contracts

A function carries `requires` / `ensures` clauses whose brace text is an AnTT proposition that
"never runs" (`rattle/docs/GUIDE.md`, Contracts). AnTT applies functions without parentheses:
`specs.larger x y` means `specs::larger(x, y)`.

```rattle
#[total]
pub fn max(x: u8, y: u8) -> u8
    ensures { result ≡ specs.larger x y }
{
    if x < y { y } else { x }
}
```
(root `README.md`, lines 29-37; the crate's `specs/Lib.antt` defines `larger`)

Contract clause vocabulary (`rattle/docs/GUIDE.md`, clause table):

| Syntax | Meaning |
|---|---|
| no contract | no UB and no IO except via arguments/statics; may panic or never return |
| `requires { P }` | every verified caller must prove `P`; nothing checked at run time |
| `ensures { Q }` | `Q` holds if the function returns (`result` names the return value) |
| `#[never_panics]` | the function does not panic |
| `#[total]` | does not panic and terminates (given a fair scheduler); no IO |
| `#[partial]` | opts a function out of a crate-wide `#![total]` |
| `#[unconfined]` | may exit and do any IO (e.g. `println!`) |

Named `ensures` clauses exist, e.g. `ensures hit { ... } ensures miss { ... }` and
`ensures twin { result leaving input.new ≡ ... }`, `ensures fits { ... }` — see
`skills/rattle/SKILL.md` ("A whole crate" example) and
`rattle/examples/zlib/format/src/bits.rt`.

## 3. Types

- **Integers**: `u8`-`u64`, `i8`-`i64`, `usize` are `ℕ` in contracts; `i32` is `ℤ` with its own
  operators (`x <ℤ pos 100`, `x +ℤ pos 1`) (`rattle/docs/REFERENCE.md`, line 113).
  `u128`/`i128` exist in the library (`rattle/library/core/src/num/endian.rt`, line 90:
  `from_bytes!(u8 i8 8 1, ... u128 i128 128 16)`), but there is "no ... 128-bit `repr` on an
  enum" (`rattle/docs/REFERENCE.md`, line 520).
- **Linear by default**: a value must be consumed exactly once unless its type is `Drop`
  (affine, like Rust) or `Copy`. Derive Rust-like behavior with `#[derive(Drop)]`
  (`rattle/docs/GUIDE.md`, "Types are linear unless they implement Drop").
- **No unsized types**: `str`, `[T]`, `dyn Trait` "aren't types in Rattle. Instead, pointers
  like `&[T]` and `Box<dyn Trait>` are two-word library structs" (`rattle/docs/GUIDE.md`,
  "Every type has a size").
- **Floats**: arithmetic on `f32`/`f64` must prove the result isn't NaN; `MaybeNan<f64>` opts
  in (`rattle/docs/GUIDE.md`, operator table).
- **SIMD**: `Simd<T, N>`, `N` a power of two up to 64; operators need no proofs (lanes wrap or
  may be NaN) (`rattle/docs/GUIDE.md`, SIMD).
- **Structs with ghost invariants and models**:

```rattle
use std::marker::Model;

#[derive(Drop)]
pub struct Even {
    n: u8,
    ghost even: { n % 2 ≡ 0 },
}

impl Model for Even {
    ghost Value = { ℕ };
    ghost Even = { λ n. n };
}
```
(`rattle/docs/GUIDE.md`, Invariants and models; real instance in
`rattle/examples/zlib/format/src/bits.rt`, `Bits<'a>` with `ghost within: { ... }` and
`impl Model` giving `ghost Value = { List ℕ }`)

## 4. Pattern matching, slices, let-else

Real parsing code from the verified zlib decoder (`rattle/examples/zlib/format/src/zlib.rt`,
lines 15-24) — slice patterns with rest syntax, `let ... else`, and `?`:

```rattle
pub fn decode(stream: &[u8]) -> Option<Vec<u8>>
    ensures { result ≡ twin.decode stream.now }
{
    let &[cmf, flg, ..] = stream else { return None };
    require(is_header(cmf, flg))?;
    let mut rest = &stream[2..];
    let out = inflate(&mut rest)?;
    require(rest == adler32(&out).to_be_bytes().as_slice())?;
    Some(out)
}
```

Rest patterns in bindings (`rattle/examples/zlib/format/src/bits.rt`, line 38):

```rattle
let [first, rest @ ..] = self.bytes else {
    return None
};
```

`match` over enums (root `README.md`, line 26 is a `Vec::at`; enum match shown in
`rattle/examples/exprc/README.md`):

```rattle
pub fn eval(&self) -> u64
    ensures { word result ≡ twin.eval self.now }
{
    match self {
        Expr::Const(n) => n.cast_unsigned(),
        Expr::Un(op, operand) => op.eval(operand.eval()),
        Expr::Bin(op, left, right) => op.eval(left.eval(), right.eval()),
    }
}
```

## 5. Error handling

- `Option`/`Result` with `?` and named error enums. Exhaustive error semantics are provable —
  the zlib `decompress` contract enumerates `Ok n`, `Err Error.Invalid`, `Err Error.TooSmall`
  and ties each to the reference decoder (`rattle/examples/zlib/README.md`, top-level theorem).
- A tiny verified precondition helper (`rattle/examples/zlib/format/src/parser.rt`, complete
  file is 13 lines):

```rattle
pub fn require(holds: bool) -> Option<()>
    ensures { (input : List ℕ) → result leaving input ≡ twin.require holds input }
{
    if holds { Some(()) } else { None }
}
```

- **Panics abort**: "There is no unwinding, so a panic kills the process with `SIGILL` without
  running any destructors" and a stack overflow kills with `SIGTRAP` (`rattle/docs/GUIDE.md`,
  "Panics abort").
- Loop control with early return inside `loop`/`while` (zlib `symbols` in
  `rattle/examples/zlib/README.md`: `loop { ... return Some(out); ... }`).

## 6. Proof obligations, operators, and loops

- **Operators create proof obligations, not run-time checks** (`rattle/docs/GUIDE.md`,
  "Operators need proofs"): `a + b` proves no overflow; `a[i]` proves `i` in bounds;
  `a / b` proves `b ≠ 0`; shifts prove the shift amount is in range; `n as u8` proves the
  value fits. Use `wrapping_add` etc. to opt out.
- **`prove!` states a fact once** for later goals (`rattle/docs/GUIDE.md`, Proofs):

```rattle
let (left, right) = (a / 2, b / 2);
prove! { left + right < 256 };
left + right
```

- **Loops need invariants** in `proofs/Invariants.antt`; a `while`/`loop` in `#[total]` code
  also needs a decreasing `measure`. A verified loop example (`skills/rattle/SKILL.md`,
  "A whole crate"):

```rattle
#[total]
pub fn find(items: &[u32], key: u32) -> Option<usize>
    ensures hit { (i : ℕ) → result ≡ Some i → item_at items.now i ≡ Some key }
    ensures miss { result ≡ None → (i : ℕ) → item_at items.now i ≢ Some key }
{
    let mut i = 0;
    while i < items.len() {
        if items[i] == key {
            return Some(i);
        }
        i += 1;
    }
    None
}
```

- **Unsafe code is verified too**: `unsafe { &*self.buffer.as_ptr().add(index) }` in `Vec::at`
  (root `README.md`) is legal because the caller proves `index < length self.now`.
- **Handwritten proofs** fill generated goals, e.g. (`rattle/docs/GUIDE.md`, Proofs):

```antt
pub max {𝓁} : needs.max-needs {𝓁}
max = record { returns = λ known. elim known.if-x-y.branch [ inl way ↦ grind_qf | inr way ↦ grind_qf ] }
```

  and a default tactic line in `proofs/Lib.antt`:
  `pub from Rattle.core.specs.Lemmas.Auto use auto as default_tactic`.
- **Axioms** are opt-in per crate in Bazel: `rattle_library(name = "shapes", axioms = [...])`
  and every dependent crate must list them too (`rattle/docs/GUIDE.md`, Axioms).

## 7. Threads, IO contracts, and syscalls

- Threads: `Mutex<T>` needs no proofs but may deadlock; `Mutex<T, Leveled>` with numeric lock
  levels plus a `#[total]` main prove deadlock freedom; `lock()`/`join()` don't `unwrap()`
  (`rattle/docs/GUIDE.md`, Threads).
- IO contracts over the process's syscall log, from the proven `cat` program
  (`rattle/tests/programs/cat/src/main.rt`):

```rattle
fn write_all(mut bytes: &[u8]) -> Result<(), Errno>
    requires io { specs.Behind io.old bytes.now × (length bytes.now ≤ 4096) }
    always io { specs.Own specs.Copying io.log }
    ensures io { elim result [ Ok _ ↦ specs.Behind io.new [] | Err _ ↦ specs.HasFailed io.new ] }
{
    while bytes.len() > 0 {
        let written = io::write(OUTPUT, bytes)?;
        bytes = bytes.split_at(written).1;
    }
    Ok(())
}
```

- Syscalls: `os::linux` has thin wrappers whose contracts state which syscall was made, e.g.
  `getrandom` at `rattle/library/std/src/os/linux.rt`, line 2584. `mmap` and `io_uring` are
  absent (`rattle/docs/GUIDE.md`, What is missing).
- FFI: foreign calls "take their contract as an axiom, and no theorem covers the resulting
  executable" (`rattle/docs/GUIDE.md`, What is missing). Inline machine code goes in
  `asm fn` (`rattle/docs/GUIDE.md`, Other features).

## 8. A complete small verified program, quoted from the repo

File: `rattle/examples/zlib/format/src/bits.rt` (lines 1-82, abridged to the core type and
two methods — a realistic taste of real Rattle: slicing, bit arithmetic, ghost invariants,
models, and contracts over a bit cursor).

```rattle
//! RFC 1951, 3.1.1: bytes as a stream of bits, and numbers in it.

use crate::parser::require;
use core::marker::Model;

ghost { use Rattle.format.specs.Bits as twin };
ghost { from Rattle.format.specs.Parser use expect, next, ◌leaving◌ };

/// The bits that haven't been read.
#[derive(Clone, Copy)]
pub struct Bits<'a> {
    bytes: &'a [u8],
    /// How many bits of the first byte have been read
    read: u8,
    ghost within: { (read < 8) × (read ≤ 8 * length bytes.now) },
}

impl<'a> Model for Bits<'a> {
    ghost Value = { List ℕ };
    ghost Bits = { λ bytes read. drop read (twin.bits bytes.now) };
}

pub fn bits(bytes: &[u8]) -> Bits<'_>
    ensures { result ≡ twin.bits bytes.now }
{
    Bits { bytes, read: 0 }
}

impl<'a> Bits<'a> {
    /// Each byte's lowest bit comes first.
    pub fn next(&mut self) -> Option<usize>
        ensures twin { result leaving self.new ≡ next self.old }
        ensures fits { (bit : ℕ) → result ≡ Some bit → bit < 2 }
    {
        let [first, rest @ ..] = self.bytes else {
            return None
        };
        let bit = *first >> self.read & 1;
        if self.read == 7 {
            *self = bits(rest);
        } else {
            self.read += 1;
        }
        Some(bit as usize)
    }

    /// A number of `k` bits, the lowest first
    pub fn number(&mut self, k: usize) -> Option<usize>
        requires { k ≤ 16 }
        ensures twin { result leaving self.new ≡ twin.number k self.old }
        ensures fits { (n : ℕ) → result ≡ Some n → n < 2 ^ k }
    {
        let mut number = 0;
        for place in 0..k {
            number += self.next()? << place;
        }
        Some(number)
    }
}
```

Note `self.read += 1` — plain arithmetic on a struct field carries the usual no-overflow
proof obligation, discharged automatically here; the `ensures twin`/`ensures fits` clauses are
the checked contract; `2 ^ k` is exponentiation in AnTT.

## 9. How to build and run (once a compiler exists)

From `rattle/README.md` (Getting started / Building from source). Prerequisites: x86-64
Linux with AVX2, 16 GiB RAM for use (32 GiB for the 4-6 hour, 12-core bootstrap), ~10 GB
disk, network, gcc, Bazelisk installed as `bazel`, rustup, and the sibling `../x86-model`
checkout.

```sh
# 1. Bootstrap the compiler (once; 4-6 hours on 12 cores / 32 GiB):
(cd ../antt && rustup target add x86_64-unknown-linux-musl)
./bootstrap.sh                       # result: build/rattle
# Later rebuilds from an existing compiler: ./bootstrap.sh build/rattle  (~45 min)

# 2. Verify and run a program:
echo hello | bazel run //tests/programs/cat      # prove the program, then run it
bazel test //tests/runner/stack:stack_test       # run a crate's #[test] functions

# 3. Fast iteration (no verdict!):
bazel run //PACKAGE:NAME.dev                     # incremental check of open goals
bazel run //PACKAGE:NAME.dev -- --only PREFIX   # narrow to specific functions

# 4. Build without proofs / without Bazel (NO guarantees, even for safe code):
rattle build --unproved --crate-name bank --output build/bank \
    --library-crates core,os,access,heap,global,alloc,std bank=src/main.rt,core,std
```

A successful build "fails unless every proof checks" and prints nothing about proofs except
any axioms; `o3 = True` in a binary rule gives an optimized executable
(`rattle/docs/GUIDE.md`, Setting up a crate). For the full agent workflow (goal-driven proof
iteration, invariants, rule sets), see `skills/rattle/SKILL.md` and
`skills/antt/SKILL.md` in the repo root — the same skills are intended to be given to AI
models that write Rattle (root `README.md`, Getting Started).

**Status warning for StarsVPN use:** the compiler is a research preview, "not security
audited", not maintained, and x86-64 Linux only (`README.md`); our 2-core/4 GiB sandbox could
not build it (see `BUILD_LOG_EXCERPT.txt` in this directory and `RATTLE_FEASIBILITY.md`
Section 6). Do all experimentation with a compiler built on an adequately sized machine, and
treat `--unproved` builds as syntax-only.
