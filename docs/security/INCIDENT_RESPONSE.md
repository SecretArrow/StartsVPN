# StarsVPN (STV) Security Incident Response Plan

> **Status:** v0.1-draft — 2026-12-19. Pre-launch engineering documentation; nothing is deployed, so this plan is normative for the operational-readiness reviews on [ROADMAP.md](../../ROADMAP.md) Milestone 9 (security assurance, external audits & public testnet) and is exercised as a tabletop before any public testnet. Siblings: [SECURITY.md](../../SECURITY.md) (reporting policy), [THREAT_MODEL.md](THREAT_MODEL.md) (adversaries AD1–AD8; register TQ/TN/TP/TE/TS/TB), [SUPPLY_CHAIN.md](SUPPLY_CHAIN.md) (signing, reproducible builds), [DISCOVERY_SPEC.md](../protocol/DISCOVERY_SPEC.md) §2.3 (revocation markers), [ANONYMITY_TEST_PROGRAM.md](../qa/ANONYMITY_TEST_PROGRAM.md) §7 (publication policy).

## 1. Scope and reporting channel

In scope: the node core and CLI, client applications, the multi-hop data plane and protocol negotiation, registry/discovery data handling, settlement and accounting logic, the build/release/signing chain, and the cryptography used by any of the above — mirroring [SECURITY.md](../../SECURITY.md) exactly. Out of scope there (and here): third-party hosting bugs, destination servers, and consensus of the underlying chain beyond its STV interface; a compromised endpoint (TE-01) is an accepted limit, not a class we can remediate.

**Reports go through the private channel defined in [SECURITY.md](../../SECURITY.md)**, which exists today: reports are never filed as public issues; until a dedicated mailbox is provisioned, the channel is GitHub's **private vulnerability reporting** (Security tab → "Report a vulnerability"), monitored by the security workstream. The register in [THREAT_MODEL.md](THREAT_MODEL.md) is the triage taxonomy: every finding is classified as mapping to a known TQ/TN/TP/TE/TS/TB entry or as a new class, and the initial assessment says which.

## 2. Coordinated disclosure, 90-day default

Disclosure is coordinated with a **default 90-day window** from report acknowledgement to public disclosure, extended only by mutual agreement for high-severity protocol issues that need a migration window (e.g., a PQ handshake flaw requiring a signed client release, which per [THREAT_MODEL.md](THREAT_MODEL.md) §5.2 cannot ship as a server-side flag). Because the project is pre-deployment, the 90-day clock exists mainly to keep us honest: there is no user base to protect via delay, so findings are published as soon as a fix lands and the advisory is written. Signed advisory records go under `security/advisories/` alongside patched releases ([SECURITY.md](../../SECURITY.md)).

## 3. Severity classification

| Severity | Example (per the threat register) | Immediate response requirement |
|---|---|---|
| **Critical** | Transport/relay crypto flaw: PQ-AEAD break, KEX transcript not actually bound into key derivation, a downgrade path ([THREAT_MODEL.md](THREAT_MODEL.md) TQ-02/TQ-03), STVP parsing flaw enabling memory corruption (TE-02) | Stop-ship; kill-switch implications assessed first (§4); fix gates all releases |
| **High** | Node identity-key compromise (TP-03); update-channel or signing compromise (TS-01); registry-data forgery (TS-02); settlement accounting fraud path (TP-02) | Revocation/rotation per §5 within the milestone, disclosure timeline enforced |
| **Medium** | Discovery staleness edge case beyond TTL ([DISCOVERY_SPEC.md](../protocol/DISCOVERY_SPEC.md) §2.2), DNS-leak edge case ([DNS_PRIVACY_SPEC.md](../protocol/DNS_PRIVACY_SPEC.md) §7), rate-limit bypass (TN-06 class) | Scheduled fix; standard 90-day disclosure |
| **Low** | Documentation drift, spec/implementation mismatch, UI indicator misrendering the path's weakest profile | Fix in normal cadence; public issue acceptable if not exploitable |

A critical *client* flaw is treated as critical **because of the kill switch**: if the flaw could let traffic egress outside the tunnel or weaken the PQ floor silently, the only safe posture is that affected clients stop connecting (kill switch closed) until patched — never that they keep connecting with reduced protection.

## 4. Directive: never silently fail open

The governing principle for incident handling is that **the system must never silently fail open** — the same directive that makes the kill switch the downgrade-enforcement mechanism ([THREAT_MODEL.md](THREAT_MODEL.md) §5.2, §7): "fail closed" is the only safe interpretation of a failed negotiation, and a node below the crypto floor renders Unverified and unselectable rather than offering classical fallback. Incident response inherits this verbatim: **mitigations MUST NOT weaken security defaults in order to keep users connected.** Concretely: a mitigation that would disable constant-rate shaping, drop the kill switch, allow stale records past TTL, or accept unauthenticated handshakes "temporarily" is rejected — the correct mitigation is fail-closed breakage plus a fast patch. Client-side mitigation priority is fixed: the kill switch stays on; discovery hard-fails beyond TTL instead of serving stale data ([DISCOVERY_SPEC.md](../protocol/DISCOVERY_SPEC.md) §2.2); the visible security indicator renders the weakest live-path profile, never silently de-emphasized ([THREAT_MODEL.md](THREAT_MODEL.md) §5.2). Availability losses are acceptable incident outcomes; silent protection losses are not.

## 5. Scenario playbooks

**Critical transport/relay crypto flaw.** Treat as HNDL-relevant the moment it is confirmed: any recorded traffic of sessions negotiated under the flaw is potentially readable by a quantum-capable adversary (AD1) or any on-path recorder. Sequence: confirm exploitability against the test vectors plan ([TEST_VECTORS_PLAN.md](../protocol/TEST_VECTORS_PLAN.md)); assess kill-switch implications — if the flaw lets plaintext egress, the advisory instructs users to disconnect, and the patched client refuses the old protocol version outright rather than negotiating around it (hard minimum suites, no server-controlled fallback, [THREAT_MODEL.md](THREAT_MODEL.md) TQ-03); ship a signed release; publish the advisory and post-mortem.

**Node identity-key compromise (TP-03).** The compromise is a compromised ML-DSA-65 identity key, so the response is the designed revocation surface, not an improvised one: publish an on-chain revocation marker ([DISCOVERY_SPEC.md](../protocol/DISCOVERY_SPEC.md) §2.3), which clients MUST honor before their next lookup even mid-TTL; governance slash-and-evict removes the node's stake tier; re-registration requires fresh stake and a fresh identity key, so the attacker cannot cheaply sidestep. Acknowledged cost: the revocation-propagation window is bounded by cache sync, not TTL (TQ-07 residual), and the response plan states that window honestly in the advisory.

**Update-channel compromise (TS-01).** The signing step is the trust anchor ([SUPPLY_CHAIN.md](SUPPLY_CHAIN.md)): CI never holds signing keys, releases carry detached SLH-DSA signatures from an offline threshold ceremony, and users verify against the pinned `release-signing-key.pub`. Response: rotate the signing key set per the [SUPPLY_CHAIN.md](SUPPLY_CHAIN.md) §7 ceremony (threshold shares, dual control); publish a **new pinned public key** through every authenticated channel; **revoke the old binaries in-band** — the update manifest carries a kill notice for compromised releases (the app-update kill notice is a designed revocation surface, [THREAT_MODEL.md](THREAT_MODEL.md) §5.3), so an old binary refuses to run or update rather than trusting the compromised channel; rebuild from clean caches (verification discipline per [THREAT_MODEL.md](THREAT_MODEL.md) §8.2 V7) and re-verify reproducibility before re-signing. The signing ceremony is explicitly **not yet configured** ([SUPPLY_CHAIN.md](SUPPLY_CHAIN.md)); until it is, this playbook is a documented intention, and that gap is tracked rather than hidden.

## 6. Post-incident: honest public post-mortem

Every critical or high incident gets a public post-mortem, published within 30 days of the fix, aligned with the publication policy of the anonymity test program ([ANONYMITY_TEST_PROGRAM.md](../qa/ANONYMITY_TEST_PROGRAM.md) §7: claims are published exactly as strongly as the evidence supports, and negative results are published, not buried). The post-mortem states: what happened, which register entry it mapped to (or why it was a new class), what the design got wrong, what the residual is now, and what did not work in the response itself. Post-mortems do not claim the class is "fully fixed" — [THREAT_MODEL.md](THREAT_MODEL.md) residuals are restated if the incident landed in one. Anything the incident proved about this document (e.g., an unworkable timeline step) is folded back into this plan in the same commit as the post-mortem.

## 7. Timeline

| Stage | Target | Notes |
|---|---|---|
| Report received | Day 0 | Via GitHub private vulnerability reporting ([SECURITY.md](../../SECURITY.md)); acknowledgement within 72 h |
| Triage and severity assignment | ≤ 72 h from acknowledgement | Maps to a [THREAT_MODEL.md](THREAT_MODEL.md) register entry or declares a new class |
| Initial assessment | ≤ 7 days | Per [SECURITY.md](../../SECURITY.md); includes mitigation plan proportionate to severity |
| Mitigation / fix | ASAP, severity-proportionate; gates release for critical | No default-weakening shortcuts (§4); fail-closed interim posture preferred while fixing |
| Public disclosure | ≤ 90 days from acknowledgement | Coordinated; extension only by mutual agreement for protocol migrations ([SECURITY.md](../../SECURITY.md)) |
| Post-mortem published | ≤ 30 days after the fix ships | Honest post-mortem per §6 |

A missed target is itself reported: if disclosure will exceed 90 days, the delay and its reason are posted in the advisory, not silently incurred.
