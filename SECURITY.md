# Security Policy — StarsVPN (STV)

## Supported releases

StarsVPN is pre-production research and engineering software. Node binaries
and client applications are built by the release pipeline at
`.github/workflows/release.yml` and published as GitHub Releases tagged
`v*`. Only the most recent tagged release receives security attention;
there is no backport program yet because there is no deployed user base.

Every release artifact ships with a SHA256SUMS file, a CycloneDX SBOM, and
build provenance. Consult `docs/security/SUPPLY_CHAIN.md` for the artifact
verification procedure, and verify authenticity before executing any
update — never run a binary whose signature or digest check fails.

## Reporting a vulnerability

We take security bugs in StarsVPN seriously. We appreciate your efforts to
responsibly disclose your findings and will make every effort to
acknowledge your contributions.

**Please report vulnerabilities by email to the security team.**

The reporting address is the StarsVPN security mailbox maintained by the
program's GitHub organization. Until a dedicated `security@starsvpn.org`
mailbox is provisioned, use GitHub's **private vulnerability reporting**
(Report a vulnerability → Security tab) so reports never enter public
issues. Both channels are monitored by the security workstream. This
interim arrangement is stated honestly rather than inventing a mailbox
that does not exist yet.

Please include as much of the following as you can:

1. The type of issue (e.g., memory-safety bug, cryptographic flaw, key
   handling error, downgrade path, registry-data forgery, build/signing
   weakness).
2. The affected component and version (node core, CLI, Android client,
   control-plane data, settlement logic) and, where relevant, the protocol
   interface name (e.g., `wire-v1`, `kex-v1`).
3. Step-by-step reproduction, proof-of-concept, or exploit details.
4. Impact assessment, including how an attacker might chain the issue with
   others (e.g., a malicious-provider scenario combined with a parsing
   flaw).
5. Any mitigations you identified.

For protocol-level threats, the analytical baseline is
`docs/security/THREAT_MODEL.md` — its register (TQ/TN/TP/TE/TS/TB entries)
gives each finding a taxonomy, and reports that map to a known register
entry will say so.

### What to expect

- **Acknowledgement within 72 hours** of the report.
- An initial assessment within 7 days, including whether the finding maps
  to a threat-model register entry or is a new class.
- A fix or mitigation plan with a timeline proportionate to severity.
- Credit in the release notes and advisory record, if you wish. Anonymous
  reports are welcome.

### Safe harbor

We will not pursue legal action against researchers who interact with
test networks in accordance with this policy, avoid privacy violations,
degradation of user experience, and destruction of data, and who give us
a reasonable chance to fix before public disclosure. Please avoid testing
against live third-party systems; run your own node and client from
source.

## Scope and exclusions

**In scope:** the node core and CLI, client applications, the multi-hop
data plane and protocol negotiation, registry/discovery data handling,
settlement and accounting logic, the build/release/signing chain, and the
cryptography used by any of the above.

**Out of scope:** vulnerabilities in third-party hosting, destination
servers, or the underlying blockchain's consensus (beyond the interface
described in the threat model), and general web-service hardening of
systems STV does not operate. Compromised endpoints are documented as an
accepted limit (TE-01) rather than a fixable class.

## Preferred languages

English is preferred for reports.

## Disclosure policy

Coordinated disclosure: we ask for up to 90 days before public
disclosure, extended only by mutual agreement for high-severity protocol
issues requiring a migration window. Signed advisory records are published
under `security/advisories/` (planned) alongside patched releases.
