# StarsVPN (STV) — Build and Supply-Chain Security

| Field | Value |
|---|---|
| Document | Supply-chain and build-security baseline for the StarsVPN monorepo |
| Version / date | 1.0 — 2026-12-19 |
| Status | Engineering baseline; owned by the STV security workstream; reviewed per release |
| Companions | `docs/security/THREAT_MODEL.md` (register entries TS-01, TE-04, TQ-07 cited throughout), `SECURITY.md` (disclosure), `docs/ci/PIPELINES.md` (pipeline behavior) |

## 1. Purpose and trust boundary of builds

This document defines what is trusted at each step that turns source in this
repository into binaries a user or operator executes. The controlling threat
is TS-01 (supply-chain compromise of a dependency or the build system) with
TE-04 (malicious/compromised client build) as its client-facing twin: a
single corrupted build input or signing key defeats every other defense at
once, which is why supply-chain events are the highest-leverage class in
the threat register. The trust boundary of builds is drawn so that *nothing
that leaves this repository toward a user is trusted merely because it came
from CI*: artifacts earn trust through pinned inputs, hermetic-ish
rebuilding, digest publication, provenance, and — as the load-bearing step —
detached signatures produced by an offline, threshold-controlled ceremony.
Honesty rule, stated up front: **two components of this boundary do not
exist yet** — the SLH-DSA signing ceremony and the independent-builder
attestation. The release pipeline is built so that releases cannot ship
until they do; see the open items register (Section 8).

The build chain, end to end:

```
source (main, protected branch)
  -> GitHub Actions runners (GitHub-hosted; isolated per job)
     -> pinned actions + committed lockfiles        [trusted: reviewed]
     -> cargo build / gradle assemble               [inputs pinned]
  -> artifacts + SHA256SUMS + CycloneDX SBOM + SLSA provenance
  -> reproducibility re-build and digest compare    [two-build check]
  -> DETACHED SLH-DSA SIGNATURE                     [NOT CONFIGURED YET — blocks release]
  -> GitHub Release (reviewed, protected tag)
  -> user/operator verifies signature + SHA-256 before executing anything
```

Every element above the signing step can run on infrastructure STV does not
physically control; that is exactly why the artifact, not the
infrastructure, is what gets authenticated. The signing step is therefore
the only place where trust is *added* rather than *checked*, and it is
deliberately kept offline and slow.

## 2. Source and branch protection

`main` is the only release source. Planned branch-protection configuration
(requires repository admin, applied at first push to GitHub): required
linear history; no force pushes or branch deletion; pull request reviews
required with at least one approval and dismissal of stale approvals;
CODEOWNERS-style review ownership for `docs/security/`, `.github/workflows/`
and `protocol/` once the tree lands; and required status checks limited to
the blocking set listed in `docs/ci/PIPELINES.md` (Rust fmt/clippy/test,
vector selftest, gitleaks — and, once a green baseline exists, the
advisory scan). Release tags `v*` are protected tag patterns: only the
release automation role may create them, and releases are drafted by CI,
reviewed by a human, then published. A release is never published without
a review that compares the release notes, the compatibility manifest, and
the SHA256SUMS against the pipeline log.

## 3. Pinned actions policy

**Current state:** all third-party actions in `.github/workflows/` are
pinned by major release tag (e.g. `actions/checkout@v4`,
`actions/upload-artifact@v4`, `gitleaks/gitleaks-action@v2`,
`softprops/action-gh-release@v2`).

**Target policy (open item SC-1):** every action reference is replaced by a
full 40-character commit SHA, recorded in a table like the one below, so a
compromised or retagged upstream release cannot silently change build
inputs. SHA-pinning is deliberately *not* claimed to be in effect today; the
tag pins are proposals, chosen as current stable majors, and the migration
to SHA pinning with a `pinact`-style audit trail is tracked as SC-1. A
first-party action (or a checked-in composite action) is preferred over a
marketplace action wherever the choice exists.

| Action | Pin today | Pin target |
|---|---|---|
| `actions/checkout` | `@v4` | commit SHA |
| `actions/cache`, `actions/upload-artifact`, `actions/download-artifact` | `@v4` | commit SHA |
| `actions/setup-java` | `@v4` | commit SHA |
| `dtolnay/rust-toolchain` | `@stable` | commit SHA |
| `dorny/paths-filter` | `@v3` | commit SHA |
| `taiki-e/install-action` | `@v2` | commit SHA |
| `gradle/actions/setup-gradle`, `gradle/actions/wrapper-validation` | `@v4` | commit SHA |
| `gitleaks/gitleaks-action` | `@v2` | commit SHA |
| `softprops/action-gh-release` | `@v2` | commit SHA |
| `slsa-framework/slsa-github-generator` (planned, provenance) | major tag on adoption | commit SHA |

Runner images are pinned to GitHub-hosted stable labels; moving jobs to
self-hosted runners requires adding that runner class to the threat model
first (TS-01 residual), because self-hosted runners execute untrusted PR
code unless carefully isolated — the Rattle runner in
`.github/workflows/rattle-proof.yml` is the only proposed self-hosted use,
and it is read-only and never a required check for precisely that reason.

## 4. Dependencies and lockfiles

Dependency trust is lockfile-first:

- **Rust:** every workspace commits `Cargo.lock`. CI fails if it is absent
  (`ci.yml :: rust-check` step "Verify committed lockfiles exist"), and all
  build/test steps run `--locked` so a build cannot silently resolve new
  versions. The Kotlin client commits the Gradle wrapper JAR and checksum
  (`gradle/actions/wrapper-validation` verifies both).
- **Auditing:** `cargo-audit` (RustSec advisory DB) and `cargo-deny`
  (licenses, sources, advisories) run on every PR and push. Policy now:
  failures are advisory (findings posted on the PR); promoted to blocking
  once a green baseline exists, so the first weeks do not deadlock the
  program on pre-existing upstream advisories. `deny.toml` (planned, lands
  with the first Rust workspace commit) pins license allowlists and bans
  duplicate/unknown-source crates.
- **SBOM:** every release generates CycloneDX per crate via
  `cargo-cyclonedx` and publishes it with the artifacts, so consumers can
  check a CVE against the exact dependency graph they downloaded.
- **Updates:** Dependabot/Renovate is the planned mechanism for update PRs;
  every update PR goes through the same pipeline as code PRs. No
  "trusted" bypass label exists.

The honest residual, inherited from TS-01: a lockfile proves *which*
sources were used, not that those sources are benign. Source review,
advisory scanning and reproducibility bound the risk; they cannot eliminate
a malicious-but-unnoticed upstream release.

## 5. CI secret hygiene

- No secret is ever echoed into logs: steps that handle tokens use
  `GITHUB_TOKEN`/`secrets.*` only through action inputs, never via
  `echo`/`printenv` of credential variables.
- The only credential in CI today is the per-run, least-privilege
  `GITHUB_TOKEN` (read-only for PR jobs; `contents: write` only inside the
  release publish job). No long-lived tokens are stored in the repository.
- `gitleaks` runs on every PR and push with full history depth, blocking
  (once baselined) on any hit. The default branch is periodically scanned
  in full for history leaks.
- Fork PRs: `pull_request` (never `pull_request_target`) events only, so
  fork PR code never receives repository secrets. Fork PR caches are
  read-only (see Section 6).
- `secrets` are referenced only as `${{ secrets.NAME }}` in `with:`/`env:`
  blocks; the workflows in this repo today reference only
  `secrets.GITHUB_TOKEN`. Any future secret (e.g. an attestation identity)
  must be documented in this section when introduced, with its rotation
  plan.

## 6. Cache isolation rules (untrusted PR builds)

Build caches are a poisoning vector: a cache written by an untrusted build
and restored by a trusted one is arbitrary code execution in the trusted
build. Rules enforced in `ci.yml`:

1. Fork PRs never write caches (`cache-read-only: true` for Gradle; cargo
   cache steps are conditioned on non-fork events).
2. Main-branch caches are keyed by lockfile hash; PR branches by
   `(ref, lockfile hash)` so a PR never reads a cache another PR wrote.
3. Restores prefer exact-key matches; prefix fallbacks are scoped to the
   same safety class (main restores from main-prefix, PR from its own
   branch prefix), never from fork-PR keys.
4. A cache poisoning incident is treated as a compromised-runner incident:
   caches are dropped repository-wide (`actions/cache` eviction) and the
   affected jobs re-run from clean state before any release proceeds.
5. Self-hosted runners (Rattle job) share no caches with GitHub-hosted
   jobs and restore nothing from the repository cache scope.

## 7. Signed release requirement and signing key ceremony outline

Per the threat model (Sections 5.1, 5.3; TE-04, TS-01, TA-9), release
artifacts are signed with **SLH-DSA (FIPS 205), 128-bit security level**:
the most structurally conservative PQ signature, chosen for long-trust-
lifetime offline signing where its large signatures are acceptable. The
Kotlin client's Android packaging signature and any OS-level codesigning
are separate keys with their own platform ceremony; this section covers the
detached artifact signatures that apply across platforms.

**Ceremony outline (planned; every step is a requirement, not a
suggestion):**

1. **Key generation, offline.** Key material is generated on a dedicated,
  air-gapped ceremony host (live OS, no network interfaces enabled, wiped
  between ceremonies) by a threshold of ceremony officers — e.g. M-of-N
  key shares (proposed 3-of-5) using a threshold scheme, so no single
  officer can sign. HSM or smartcard storage per share where available.
2. **Public-key publication.** The SLH-DSA public key is published in this
  repository (a committed `release-signing-key.pub`), in release notes, and
  in the client update verification logic (the update path verifies the
  manifest signature against the pinned key — never execute an update that
  fails this check).
3. **Per-release signing.** CI never holds signing keys. CI produces
  `SHA256SUMS` + SBOM + provenance and then *stops*: the signing step runs
  only on the offline ceremony host, against the downloaded artifact set,
  and produces detached signatures uploaded back to the release by an
  officer. The pipeline's `sign-artifacts` job currently fails with an
  explicit message and will continue to do so until this step exists —
  **no placeholder signatures are ever produced**.
4. **Dual control.** Two officers verify the digest list independently
  before signing; the signature event log (who, what, when, which digests)
  is recorded and archived with the release.
5. **Rollback protection.** Update manifests carry monotonically
  increasing versions, and verification rejects anything older than the
  already-installed version (threat model TE-04: no
  downgrade-to-vulnerable-build installs). A compromised-key event
  triggers: revoke via a signed kill notice in the repository and client
  update channel, re-release from known-good source under a new key, and
  a post-incident ceremony review (TQ-07 tracks the revocation-window
  residual).
6. **Rotation.** Scheduled rotation (proposed: annually) plus
  event-driven rotation on any suspicion of exposure; the new key is
  announced signed-by-old then re-pinned over a transition window.

## 8. SLSA level targets

- **Now (L2):** builds happen on GitHub-hosted runners with provenance
  generated by the SLSA GitHub generator; source is a protected branch;
  build definitions are in-tree and reviewed. Honest status: provenance
  generation is integrated at first push; it is *proposed* until then.
- **Target (L3):** hardened builds — fully SHA-pinned actions (SC-1),
  hermetic build environment, and signing with the offline SLH-DSA
  ceremony (SC-5) so provenance itself is unforgeable by a single
  compromised builder. Independent two-builder reproduction (SC-6) is the
  audit-grade form of this.
- What SLSA levels do **not** give us, honestly: no build-attestation level
  proves the *dependency sources* were benign, and L3 does not detect a
  compromised developer machine pushing backdoored source — code review and
  the advisory pipeline are the controls for those.

## 9. Open items (tracked, honest gaps)

| ID | Open item | Owner surface |
|---|---|---|
| SC-1 | Migrate action pins from major tags to commit SHAs with an audit table | `.github/workflows/` |
| SC-2 | Pin Rattle compiler and x86-model to commit SHAs in `rattle-proof.yml` (reproducible bootstrap) | `.github/workflows/rattle-proof.yml` |
| SC-3 | Promote security-audit/gitleaks findings from advisory to blocking after first green baseline | `.github/workflows/ci.yml`, branch protection |
| SC-4 | Integrate the SLSA generator reusable workflow for formal L2 provenance | `.github/workflows/release.yml` |
| SC-5 | Provision the SLH-DSA signing ceremony (threshold, offline, dual control); replace the by-design failing `sign-artifacts` job | ceremony + `release.yml` |
| SC-6 | Independent-builder reproducibility (two builders, different infra) beyond the current same-infra double build | `release.yml` |
| SC-7 | Dedicated security mailbox for `SECURITY.md` reporting address | program operations |

## 10. Incident response hooks

A supply-chain incident (poisoned cache, compromised action tag, advisory
against a locked dependency, signing-key suspicion) is handled by: freeze
releases (the pipeline's signing dependency makes this immediate); drop
affected caches; roll the affected pin to a reviewed SHA; assess whether
`main` history is tainted and rebuild from the last known-good tag; and
publish a signed advisory under `security/advisories/` (planned) with the
threat-model register entry it maps to. Lessons feed back into this
document and the register — TS-01's residual is only as good as the last
rehearsal.
