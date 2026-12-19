# Milestone-2 Batch Validation Report (v2)

**Status:** v0.1 — verification record for the Milestone-2 documentation batch
completed on 2026-12-19. **Date:** 2026-12-19.
**Scope:** the privacy-plane specification set, the security/QA documentation
set, the Rattle research-source expansion, and repository publication.
**Nothing described by this batch is deployed software; nothing here is a
mainnet, testnet, token, or operational-VPN claim.**

---

## 1. What this batch produced

| Artifact | Path | Status |
|---|---|---|
| Onion routing spec (route construction, nesting budget, per-node visibility contracts, failure matrix) | `docs/protocol/ONION_SPEC.md` | v0.1-draft, reviewed |
| Zero-knowledge architecture (U1–U10, proof-system matrix, phased deployment) | `docs/protocol/ZK_SPEC.md` | v0.1-draft, reviewed |
| Identity & authentication (3-layer model, session tokens, linkage audit) | `docs/protocol/IDENTITY_AUTH_SPEC.md` | v0.1-draft, reviewed + reconciled |
| DNS & metadata leak prevention (3 resolver modes, 8-transition matrix) | `docs/protocol/DNS_PRIVACY_SPEC.md` | v0.1-draft, reviewed |
| Traffic-analysis defense (4 profiles, billable-vs-wire accounting rule) | `docs/protocol/TRAFFIC_ANALYSIS_SPEC.md` | v0.1-draft, reviewed |
| Anonymity & leak test program (21 planned tests; 20/20 question coverage) | `docs/qa/ANONYMITY_TEST_PROGRAM.md` | defined; zero tests executed |
| Node visibility matrix (17×11) + collusion deltas | `docs/security/NODE_VISIBILITY_MATRIX.md` | v0.1-draft, reviewed |
| Retention policy, incident response, known limitations (14 entries) | `docs/security/{RETENTION_POLICY,INCIDENT_RESPONSE,KNOWN_LIMITATIONS}.md` | v0.1-draft, reviewed |
| Rattle field-walk module for the admission exchange | `node/rattle-research/src/auth_parser.rt` | source-ready, **not compiled** |
| Repository publication | `github.com/SecretArrow/StartsVPN` | public, verified |

## 2. Verified by tooling (checkable claims)

- **Documentation lint:** `python3 scripts/ci/docs_lint.py .` reported
  **0 problems** at each commit gate of this batch (commits `d917080`,
  `7d41a7c`, and the final batch commit).
- **Secret scan before publication:** scans of the working tree, the full
  `git log --all -p` diff history, credential-style filenames, and the
  largest blobs found **zero** token/secret patterns (`ghp_`, `github_pat_`,
  `gho_`, `ghs_`, private-key headers). The GitHub authentication token used
  for pushes was stored outside the repository and never committed.
- **Publication verification:** anonymous (unauthenticated) HTTP checks
  returned **200** for both `github.com/SecretArrow/StartsVPN` and
  `raw.githubusercontent.com/SecretArrow/StartsVPN/main/README.md`; the API
  reports `visibility: public`.
- **Test-program coverage:** grep-verified coverage table maps all **20**
  directive verification questions to catalog IDs exactly once (Q20 jointly to
  `PROV-1` + `MKT-1`); all 24 status rows read "planned — not yet run".
- **Cross-spec consistency fixes applied and re-linted:**
  - `route_id` rotation semantics were conflicting between
    `IDENTITY_AUTH_SPEC.md` §6 ("rotated per replaced leg") and
    `ONION_SPEC.md` §7 (circuit-wide, fresh per route build/full replacement).
    `IDENTITY_AUTH_SPEC.md` now cites `ONION_SPEC.md` §7 as the normative
    source in all four locations (draft notice, §3, §6 table, closing note).
  - `TRANSPORT_SPEC.md` §2.7 previously had **no** rule for unknown extension
    types while the Rust parser already skips them
    (`node/rust-production/crates/protocol-wire/src/header.rs`). A normative
    skip-don't-reject rule was added to §2.7, aligned with the implementation,
    with the duplicate-known-type violation preserved as fail-closed.
  - Stale "ONION_SPEC does not exist" cross-references in
    `IDENTITY_AUTH_SPEC.md` were replaced with live links to `ONION_SPEC.md`,
    `ZK_SPEC.md` (use case U1, phase C).
- **Rust workspace tests:** the `protocol-wire` crate's 65/65 test result
  was established in the prior batch (commit `0631d3d`) and that code was not
  modified by this batch; the tests were **not re-run for this record** (no
  Rust code changed), so the claim inherits the prior record.

## 3. Honest non-verification (what this report does NOT claim)

- **No Rattle source is compiled.** The bootstrap toolchain failed at Stage 0
  with an out-of-memory kill in this 2-core/4 GiB environment
  (`scripts/rattle_bootstrap.log`; requirement 4–6 h on 12 cores/32 GiB). All
  five `.rt` modules are source-ready only; **no proof is checked, no
  correctness is claimed** — recorded as `KNOWN_LIMITATIONS.md` entry L12.
- **No Swift toolchain exists here and no iOS sources exist** — recorded as
  `KNOWN_LIMITATIONS.md` entry L11. Any future iOS scaffold must state its
  compile status honestly.
- **All ZK proof-system and traffic-analysis profile performance figures are
  literature estimates**, marked as such in both specs; nothing was
  benchmarked on target hardware.
- **Word-count deviations, accepted deliberately:** `DNS_PRIVACY_SPEC.md`
  (~3.5k words vs. 2.5k target) and `ANONYMITY_TEST_PROGRAM.md` (~3.3k vs
  2.8k) exceed their drafting targets; the overage is mandated content
  (8-transition matrix; 21 six-field catalog entries), not padding. Recorded
  here rather than silently trimmed.
- **Zero anonymity/leak tests have been executed.** Every row of
  `ANONYMITY_TEST_PROGRAM.md` is a plan. No security or privacy property of
  the design has been demonstrated by testing; all visibility contracts are
  design goals pending that program.

## 4. Deferred work items (not done in this batch)

The following Milestone-2 items remain open and are **not** covered by this
record: the Rust session/rekey crate expansion beyond `protocol-wire`; an
iOS Swift scaffold; a TypeScript web-surface scaffold; Linux/Windows node
packaging. They were deferred for step-budget reasons in this environment,
not for technical reasons, and carry no verification claim either way. Their
status is tracked by the Milestone-2 exit criteria in `ROADMAP.md`.

## 5. Reproduction

```bash
python3 scripts/ci/docs_lint.py .                      # lint gate
git log --all -p | grep -cE "ghp_[A-Za-z0-9]{20,}"     # secret scan (expect 0)
curl -s -o /dev/null -w "%{http_code}" \
  https://raw.githubusercontent.com/SecretArrow/StartsVPN/main/README.md  # 200
grep -c "planned — not yet run" docs/qa/ANONYMITY_TEST_PROGRAM.md  # 24
```

*This record was produced by the Milestone-2 documentation batch. It will be
superseded by the Milestone-2 exit validation when the implementation
milestones it depends on exist.*
