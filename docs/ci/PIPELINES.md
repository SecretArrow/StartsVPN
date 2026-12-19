# StarsVPN (STV) — CI/CD Pipeline Reference

| Field | Value |
|---|---|
| Document | Release-engineering documentation for the GitHub Actions pipelines |
| Version / date | 1.0 — 2026-12-19 |
| Status | **Defined but not yet executed.** See Section 6 for the honest status statement |
| Companions | `docs/security/SUPPLY_CHAIN.md` (controls), `docs/security/THREAT_MODEL.md` (why), `.github/workflows/` (the definitions) |

## 1. Pipeline inventory

Three workflows own all automated builds and releases. There are
deliberately no local release builds: the program rule is that nothing a
user or operator downloads is ever produced outside the tagged pipeline.

| Workflow | Trigger | Purpose |
|---|---|---|
| `ci.yml` | `pull_request` to `main`, `push` to `main` (both path-filtered) | Format/lint/test the Rust workspace, assemble + unit-test the Kotlin client, lint docs, run the protocol vector selftest, scan for secrets, audit dependencies |
| `release.yml` | `push` of tag `v*` | Cross-platform release builds, SHA-256 digests, SBOM, provenance, reproducibility check, detached signing (honest failing step), GitHub Release publication |
| `rattle-proof.yml` | `workflow_dispatch` + weekly Sunday 03:00 UTC cron | Bootstrap the Rattle compiler on a large runner and proof-check `node/rattle-research/*.rt`; **experimental, advisory, never a required check** |

Path scoping is enforced twice: workflow-level `paths:` triggers keep runs
from firing at all for irrelevant changes, and the `changes` job
(`dorny/paths-filter`) gates each area-owned job (`rust-check`,
`kotlin-check`, `protocol-vectors`, `security-audit`) on its area's output.
This is the per-directory CI scoping the repository layout mandates (a PR
touching only docs must not rebuild the node).

Each workflow declares a concurrency group (`ci-<ref>` with cancel-in-
progress for superseded CI runs; `release-<tag>` and `rattle-proof` without
cancellation, because release and bootstrap runs must never be preempted
mid-flight). Every job carries an explicit least-privilege `permissions:`
block; the only `contents: write` elevation in the entire program is the
`release.yml :: publish` job, and it is unreachable until signing exists
(Section 4).

## 2. Job dependency graphs

### ci.yml — change detection fan-out, then parallel jobs

```
                    pull_request / push (paths-filtered)
                                   |
                             changes (dorny/paths-filter)
                               /       |        \        \
                 rust true    kotlin true   protocol true   (docs always)
                    |              |             |                |
               rust-check    kotlin-check   protocol-        docs-lint
               fmt,clippy,   gradlew        vectors          secret-scan
               test -j1      assembleDebug  (vector           (gitleaks,
               (node/rust-   + unit tests   selftest via      full history)
               production)   (clients/      starsvpn-cli)    security-audit
                             android-                        [rust true]
                             kotlin)
```

`changes` computes which areas a run touched and gates the area-owned jobs
(`needs: changes` + `if:` on the outputs), so a docs-only PR runs exactly
`docs-lint` and `secret-scan` and never builds Rust or Kotlin. Jobs that do
not depend on area detection (`docs-lint`, `secret-scan`) run in parallel
with it. Among the gated jobs there are no cross-dependencies, so a
docs-lint failure cannot mask a clippy failure; a PR is green only when
every triggered job passes.

### release.yml — staged, signing as the gate

```
 push tag v*
      |
      v
   build (matrix: linux x86_64 | linux aarch64 | win x86_64 | macos intel | macos arm)
      |                \
      |                 +--> reproducibility-check (rebuild linux x86_64, compare SHA-256)
      |
      +-----> sbom (cargo-cyclonedx)          \
      +-----> provenance (SLSA generator)      |  both run in parallel with build
      |
      v
 sign-artifacts  *** FAILS BY DESIGN — SLH-DSA ceremony not provisioned ***
      |
      v (only if signing ever succeeds)
 publish (GitHub Release: binaries, SHA256SUMS, SBOM, provenance,
          COMPATIBILITY.md, install/upgrade guides)
```

`build` fans out over five targets (two Linux targets via native/cross,
Windows and two macOS targets on native runners). `reproducibility-check`,
`sbom`, and `provenance` run without ordering against `build`
(provenance downloads the build artifacts, hence its `needs: build`).
`sign-artifacts` waits on build + sbom + provenance + reproducibility and
fails unconditionally with an explanatory error, so `publish` — which needs
it to succeed — is unreachable today. That is the intended posture: no
unsigned release can be published, and no fake signature is ever produced.
When the ceremony lands (SUPPLY_CHAIN.md SC-5), `sign-artifacts` becomes
the real offline-signing integration and the graph is otherwise unchanged.

### rattle-proof.yml — single job, fully advisory

```
 workflow_dispatch | cron (Sun 03:00 UTC)
      |
      v
 rattle-proof-check  (self-hosted / large runner, continue-on-error: true)
   1. resource sanity check (warns if < 12 cores)
   2. checkout StarsVPN, verify node/rattle-research/*.rt presence
   3. clone Rattle compiler + x86-model (SHA-pin pending, SC-2)
   4. ./bootstrap.sh build/rattle        <-- upstream: "four to six hours on
   5. rattle build each .rt                  12 cores with 32 GiB of memory"
   6. run shared interop vectors vs. PoCs
   7. honest summary step (always runs)
```

The job is `continue-on-error: true` and never appears in branch
protection: it is research signal, not a gate. Nothing it produces feeds
`release.yml`, and `node/rattle-research/` is never imported by
`node/rust-production/` — the research track's output is knowledge
(threat model Section 8), not artifacts.

## 3. Blocking vs advisory

| Check | Status today | Planned change |
|---|---|---|
| `rust-check` (fmt/clippy/test) | **Blocks merge** once wired into branch protection | — |
| `protocol-vectors` selftest | **Blocks merge** once wired into branch protection | — |
| `docs-lint` (incl. workflow YAML parse self-check) | **Blocks merge** once wired into branch protection | — |
| `kotlin-check` | **Blocks merge** (path-filtered to `clients/android-kotlin/**`) | — |
| `secret-scan` (gitleaks) | **Blocks merge** | — |
| `security-audit` (cargo-audit, cargo-deny) | **Advisory** — findings posted on the PR, non-blocking | Promoted to blocking after the first green baseline (SC-3), so the program is not deadlocked on pre-existing upstream advisories |
| `rattle-proof.yml` | **Advisory, experimental** | Never a required check; would require hardware/runner provisioning first (Section 5) |
| `sign-artifacts` | **Blocks every release by design** | Becomes the real ceremony integration under SC-5; blocking forever after |

Branch protection itself (required checks, review requirements, protected
`v*` tags) is applied by a repository administrator at first push to
GitHub; the intended required-check set is exactly the "blocks merge" rows
above. Until that wiring happens, the check runs but nothing mechanically
prevents a merge — stated plainly, the enforcement gap closes on GitHub,
not in this repository.

## 4. Runner sizing and environment notes

- **Rust jobs (ci.yml):** GitHub-hosted `ubuntu-latest` (2 vCPU, ~7 GiB).
  `cargo test` deliberately runs with `-j 1` to bound peak memory on
  link-heavy test binaries; wall-clock cost is accepted. Release matrix
  builds use `ubuntu-latest` (with `cross` for aarch64), `windows-latest`,
  and both `macos-13` (Intel) / `macos-14` (arm64) for native targets.
- **Kotlin job:** GitHub-hosted `ubuntu-latest` with JDK 17 (Temurin) and
  Gradle caching via `gradle/actions/setup-gradle`; the development
  sandbox has **no Android SDK**, so this job is written for GitHub
  runners only and has never run locally. AGP/Gradle caches are
  read-only on PRs (fork isolation, SUPPLY_CHAIN.md Section 6).
- **Rattle job:** needs a machine dramatically larger than the default
  runners. Upstream's own requirements, quoted verbatim from
  `rattle/README.md`: bootstrap takes "four to six hours on 12 cores with
  32 GiB of memory"; merely using a built compiler wants "x86-64 Linux
  with AVX2, 16 GiB of memory, about 10 GB of disk"; testing wants "32 GiB
  of memory and 100 GB of disk"; AnTT alone "takes about 15 minutes and 9
  GiB of memory". The workflow requests a self-hosted runner labeled
  16 cores / 64 GiB (an `ubuntu-latest-16-cores`-class GitHub-hosted
  large runner is the documented alternative) — headroom above the
  bootstrap minimum so bootstrap plus proof-checking fit one run, with
  `timeout-minutes: 480` for the multi-hour bootstrap. Context for why
  this is staged carefully: the 2-core/4-GiB authoring sandbox failed the
  bootstrap at Stage 0 with the OOM killer taking `antt-refiner`
  (`docs/feasibility/BUILD_LOG_EXCERPT.txt`), a factor of 6x on cores and
  8x on RAM below the documented floor. The job warns — and is expected to
  fail — on any runner below 12 cores / 32 GiB.

## 5. What each release artifact is

Every `v*` GitHub Release carries, per target: the `starsvpn-node` and
`starsvpn-cli` binaries; the tree-wide `SHA256SUMS`; a CycloneDX JSON SBOM
per crate; SLSA build provenance; `COMPATIBILITY.md` (generated
compatibility manifest: release version, target set, protocol interface
names, minimum client version pointer, downgrade-prohibition statement);
and the install/upgrade guides from `docs/ci/` when those files land
(release.yml notes their absence explicitly rather than shipping empty
pointers). Consumers verify before executing: detached SLH-DSA signature
over the digests (once the ceremony exists), then SHA-256 of each
downloaded artifact against `SHA256SUMS` — never run an update that fails
either check, per the threat model's TE-04 rollback-protection rule.

## 6. Honest status: defined but not yet executed

Everything in `.github/workflows/` and this document was authored and
validated as YAML (parse-checked; job/step structure reviewed) in a
development sandbox that has **no GitHub Actions runner, no Android SDK,
no macOS/Windows targets, and no signing infrastructure**. No workflow
here has been executed, on GitHub or anywhere else; the first real run
happens after the repository is pushed to GitHub, and the first `rattle-proof`
run is additionally expected to fail until a 12-core/32-GiB-class (or the
proposed 16-core/64-GiB) runner is available — the sandbox bootstrap
attempt OOMed at 4 GiB, which is documented rather than papered over.
Until first execution, all action pins (major tags), runner labels, and
Gradle task names are proposals that may need one-line corrections on
first contact with real infrastructure; the workflows are written so such
corrections are step-local, not structural. This statement — not any
green-badge screenshot — is the honest record of pipeline readiness.

## 7. Maintenance

Any change to `.github/workflows/` is a code review with the security
workstream as a required reviewer (it is in the protected review surface of
`docs/security/SUPPLY_CHAIN.md`). Adding a secret, an action, a runner
class, or a write-permission anywhere requires a same-PR update to
SUPPLY_CHAIN.md Sections 3 and 5 and, when behavior changes, this
document's Section 2 graphs.
