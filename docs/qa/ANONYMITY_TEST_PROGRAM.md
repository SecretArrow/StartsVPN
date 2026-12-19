# Anonymity and Leak Test Program

**Status:** v0.1-draft / 2026-12-19 — test program definition — no tests executed yet.
**Cited by:** `docs/protocol/ONION_SPEC.md` §12 (hooks ANON-T1..T6 forthcoming; defined here), `docs/protocol/DNS_PRIVACY_SPEC.md` §8 (hooks `LEAK-DNS-*`), `docs/protocol/TRAFFIC_ANALYSIS_SPEC.md` (series TA-C1..C6).
**Depends on:** Phase 2/3 implementations (`ROADMAP.md` Milestones 8–10) and the §4 testbed; neither exists yet.

## 1. Scope and honest status

As of 2026-12-19, zero tests in this program have been executed: every entry below is a definition of a planned test, not a record of a result; nothing will be marked passed, failed, or blocked until the Phase 2/3 implementations it depends on exist and the testbed is built.

This program defines 21 stable test IDs covering the directive's 20 anonymity questions exactly once each; Q20 is covered jointly by two end-to-end experiments (PROV-1, MKT-1). Adversaries follow `docs/security/THREAT_MODEL.md` (AD1–AD8): the lab exercises AD2–AD5 and AD8; AD1, AD6, and AD7 are not lab-testable and are addressed by cryptographic audits, supply-chain audits, and independent review (§5–§6). Passing a test demonstrates bounded resistance under the stated adversary and tested configuration, not absolute anonymity, and this document is written so no stronger claim can be constructed from it.

## 2. Test catalog

**Hooks vs. end-to-end experiments.** ANON-T5 and ANON-T6 are single-adversary protocol-hook tests: what one provider, respectively one marketplace platform, infers from the protocol fields it legitimately sees, in isolation. PROV-1 and MKT-1 are collusion/end-to-end experiments adding pooled records and external wire vantage. A result on one class is not a result on the other; both are required.

**Alignment.** TA-1 orchestrates and summarizes the TA-C1..C6 series defined in `TRAFFIC_ANALYSIS_SPEC.md`, whose definitions remain authoritative. `DNS_PRIVACY_SPEC.md` §8 numbers its `LEAK-DNS-*` hooks against its transitions matrix; LEAK-DNS-1 anchors Q7 here, and LEAK-DNS-2..4 are reserved stubs so every citation in this repository resolves to a tracked ID.

**ANON-T1: entry node cannot identify the final destination (Q1).** Proves: no entry-visible field (`ONION_SPEC.md` §6) identifies the destination. Method: R1 as entry, hooks on; 1,000 sessions to 100 lab destinations over 3-hop routes; destination-inference classifier over pooled entry-visible dumps and entry-leg traces. Pass: ≤2% accuracy against a 1% chance floor, zero destination hints. Fail: any identified session. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: ONION_SPEC §6, §12.

**ANON-T2: middle node cannot identify the original client IP (Q2).** Proves: the middle relay's decrypted layer carries no client-address information. Method: R2 as middle, hooks on; 1,000 sessions from a known-address client; scan middle-visible fields for the client address and its /24–/48 prefixes; attribution classifier over middle-leg traces. Pass: zero occurrences, chance-level attribution. Fail: any occurrence. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: ONION_SPEC §6, §12.

**ANON-T3: exit node cannot identify the original client IP (Q3).** Proves: exit visibility is confined to destination-side data (destination learning is by design, out of scope). Method: R3 as exit; 1,000 sessions; the client↔entry observer's captures are ground truth for client address and session times; attribution classifier over exit-visible fields and exit-leg traces. Pass: zero client-address occurrences, chance-level attribution. Fail: any occurrence. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: ONION_SPEC §6, §12; THREAT_MODEL AD3.

**ANON-T4: two colluding relays cannot reconstruct the full route (Q4).** Proves: no relay pair reconstructs a route; the strongest, entry+exit collusion, is TP-06 (Severe). Method: two attacker-controlled relays per route, cycling all three pair positions over 1,000 routes; pooled dumps; offline reconstruction of client, entry, middle, exit, destination. Pass: 0/1,000 full reconstructions, non-colluding relay never identified, findings confined to the TP-06 residual. Fail: any full reconstruction. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: ONION_SPEC §6; THREAT_MODEL TP-06, TN-01.

**ANON-T5: single provider cannot correlate sessions across time (Q5).** Proves: one provider serving one relay per session cannot link those sessions to one user from protocol fields alone, beyond documented residuals. Method: one operator VM holds one rotating-role relay across 200 sequential sessions while the client rotates identities per IDENTITY_AUTH_SPEC; search its dumps for cross-session linkable values (exact-match and classifier). Pass: linkability at or below the documented baseline, zero undocumented linkable fields. Fail: any linkable field outside it (record pooling is PROV-1, not this test). Status: planned — not yet run; requires Phase 2/3 implementations. Depends: ONION_SPEC §6; IDENTITY_AUTH_SPEC; DISCOVERY_SPEC.

**ANON-T6: marketplace services cannot associate users with traffic (Q6).** Proves: marketplace-visible fields (DISCOVERY offers/selection, SETTLEMENT records) do not associate a user with destinations, counterparties, or traffic timing beyond documented settlement granularity. Method: 200 paid sessions; the marketplace-role VM receives its complete documented visibility; user→traffic classifier vs. a randomized control. Pass: association at chance, zero undocumented identifying fields. Fail: above-control association (end-to-end association is MKT-1). Status: planned — not yet run; requires Phase 2/3 implementations. Depends: DISCOVERY_SPEC; SETTLEMENT_SPEC; ECONOMICS.md.

**LEAK-DNS-1: DNS escape during establishment (Q7).** Proves: DNS rides the tunnel (TN-04). Method: physical-interface capture plus the client↔entry observer over scripted bring-up/teardown cycles, app queries fired before, during, and after establishment; watch ports 53/853 and DoH well-known IPs, v4 and v6. Pass: zero DNS-shaped packets outside the tunnel; all queries answered by the in-tunnel stub. Fail: any escaped query. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: DNS_PRIVACY_SPEC §2.2, §4.1, §8; THREAT_MODEL TN-04.

**LEAK-V6-1: IPv6 escape (Q8).** Proves: no IPv6 payload bypasses the tunnel while it is up. Method: dual-stack client, native v6; concurrent v4/v6 transfers with the /1-supernet splits and v6 equivalents installed; capture at the physical interface and both observers. Pass: zero non-tunnel v6 packets to non-entry destinations; only the core's own entry session outside. Fail: any escaped packet. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: DNS_PRIVACY_SPEC (route installation); TRANSPORT_SPEC; THREAT_MODEL TN-04.

**LEAK-FAIL-1: traffic continues outside the tunnel after failure (Q9).** Proves: induced failure never leaves traffic flowing outside the tunnel (B1) and never fails silently open (§26). Method: fault injection under continuous transfer (entry-session death by drop, reset, process crash, route withdrawal) with physical-interface and observer capture. Pass: non-tunnel traffic ceases within the B1 window and stays ceased until re-establishment or explicit user notification; every failure logged and surfaced. Fail: any post-failure payload packet outside the tunnel, or silent continued operation. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: THREAT_MODEL B1, TN-04; directive §26.

**ROUTE-1: malicious node injects or replaces routes (Q10).** Proves: a hostile relay cannot make the client accept an altered route (hop-count downgrade, redirection, pinning). Method: one relay VM runs a hostile build attempting every role-permitted manipulation (falsified route-control fields, replayed advertisements, self-pinning as exit) over 1,000 attempts, with route-integrity validation (DNS_PRIVACY_SPEC §4.1) instrumented. Pass: all attempts rejected, zero sessions over altered routes, rejections logged and surfaced. Fail: any accepted manipulation. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: DNS_PRIVACY_SPEC §4.1; ONION_SPEC; DISCOVERY_SPEC.

**ROT-1: attacker correlates entry and exit traffic (Q11).** Proves (bounded): per-profile correlation resistance against a pre-registered threshold. Method: TRAFFIC_ANALYSIS_SPEC TA-C1; two recording taps (entry, exit legs) on an instrumented n=3 route; classifier accuracy linking entry-leg to exit-leg traces per profile, shaped vs. unshaped, over fixed-duration captures of identical synthetic workloads. Pass: every shipped profile at or below its pre-registered ceiling. Fail: any shipped profile above its ceiling, or thresholds set after the fact; profiles that miss do not ship (§34). Status: planned — not yet run; requires Phase 2/3 implementations. Depends: TRAFFIC_ANALYSIS_SPEC TA-C1; TRANSPORT_SPEC; THREAT_MODEL TN-01.

**ROT-2: repeated fixed-exit sessions linkable (Q12).** Proves: fixed-exit reuse does not let observers link a user's sessions beyond inherent public visibility of the exit identity. Method: 100 sequential sessions, one client, identity rotation, fixed exit; both observers attempt cross-session linking from wire data plus exit identity; a randomized-control set gives the chance baseline. Pass: linking at the documented baseline, zero protocol fields linking sessions across identity changes. Fail: above-baseline linkability. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: IDENTITY_AUTH_SPEC; ONION_SPEC; TRAFFIC_ANALYSIS_SPEC.

**SYBIL-1: provider Sybil node farm (Q13).** Proves: a Sybil farm (AD4) cannot capture routes or correlate traffic beyond documented expectations. Method: the attacker holds a configurable share of relay slots under Sybil identities; route-capture probability (sessions with ≥2 attacker hops) measured against the documented expectation (DISCOVERY_SPEC, ECONOMICS cost assumptions); ANON-T4 reconstruction on captured routes; under-cost registrations attempted. Pass: capture at or below expectation, under-cost registrations rejected, no reconstruction beyond the TP-06 residual. Fail: any of the three violated. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: THREAT_MODEL AD4, TP-06; DISCOVERY_SPEC; ECONOMICS.md.

**DEV-1: device identifiers correlate sessions (Q14).** Proves: no stable device-level feature of outer traffic links sessions across identity changes for a passive observer. Method: fingerprinting battery at both observers (stack fingerprint, clock skew, MTU/option patterns, timing regularities) on one client VM over 100 fresh-identity sessions; distinct client VMs as control; wire-format audit for hardware identifiers. Pass: device-feature linking at chance, zero device identifiers on the wire. Fail: above-chance linking or any identifier found. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: TRANSPORT_SPEC; THREAT_MODEL AD2, AD5.

**TEL-1: application telemetry reveals identity (Q15).** Proves: telemetry and crash-reporting channels carry no identity-relevant data outside the tunnel. Method: capture all client-process non-tunnel flows in representative scenarios with telemetry pointed at a lab collector; field-level audit against the documented telemetry schema; repeat with telemetry disabled (the default state). Pass: no user address, session identifier, destination, or device identifier in any payload; disabled builds emit zero non-tunnel telemetry flows. Fail: any identity-relevant field, or any flow when disabled. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: THREAT_MODEL AD2, AD5; DNS_PRIVACY_SPEC (capture obligations).

**UPD-1: software update channel compromise (Q16).** Proves: the update channel cannot deliver attacker code or track users (AD6); failures fail closed. Method: the client↔entry observer MITMs the channel with altered payloads, stale replays, version downgrades, and unsigned artifacts; observe what the client accepts; audit requests for per-user identifiers. Pass: zero manipulated updates installed; on failure the client keeps the last verified build and reports the error (§26); no per-user identifiers in requests. Fail: any installed manipulation, silent failure, or identifier. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: SUPPLY_CHAIN.md; THREAT_MODEL AD6; directive §26.

**TA-1: timing/volume analysis reveals destinations (Q17).** Proves (bounded): destination inference from timing and volume is quantified per profile against pre-registered thresholds; TA-1 orchestrates and summarizes the TA-C1..C6 series, whose TRAFFIC_ANALYSIS_SPEC definitions are authoritative. Method: TA-C1 correlation (with ROT-1); TA-C2 closed-world fingerprinting as accuracy vs. training-set size; TA-C3 volume/timing mutual information and keepalive/dummy cadence detectability (validating TRANSPORT_SPEC §8's no-liveness-cover disclaimer); TA-C4 accounting correctness (billable split equals client payload counts, dummies bill zero, settlement rejects padding-inflated claims); TA-C5 measured wire multiplier, latency, CPU; TA-C6 as defined there. Pass: all thresholds met per shipped profile, TA-C4 holds everywhere, no profile ships on an "(estimate)" cost column. Fail: any missed threshold or accounting mismatch. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: TRAFFIC_ANALYSIS_SPEC; TRANSPORT_SPEC §6, §8; SETTLEMENT_SPEC.

**PAY-1: payment metadata reveals user activity (Q18).** Proves: settlement records do not reveal which traffic a user carried, beyond the coarse granularity SETTLEMENT_SPEC documents. Method: a realistic payment schedule (deposits, per-session settlement); the adversary receives the complete settlement-layer view plus on-chain data; payment→session/destination/timing classifier against testbed ground truth vs. a randomized control. Pass: association confined to documented coarse classes (duration/volume buckets), zero destination or counterparty fields. Fail: fine-grained association or any undocumented identifier. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: SETTLEMENT_SPEC; ECONOMICS.md; THREAT_MODEL AD3, AD7.

**REPLAY-1: session identifiers reused or replayed (Q19).** Proves: recorded session identifiers cannot be replayed to resume, impersonate, or derive a session. Method: observers record complete sessions; attempt immediate, delayed, out-of-order, and cross-relay replays plus duplicate presentation of live identifiers; decrypt recorded legs with later-compromised material (forward secrecy). Pass: all replays and duplicates rejected, rejections logged and never silently tolerated (§26), recorded legs remain undecryptable. Fail: any accepted replay. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: IDENTITY_AUTH_SPEC; ONION_SPEC; THREAT_MODEL AD2, AD3; directive §26.

**PROV-1: colluding providers pooling records (Q20, with MKT-1).** Proves: pooled provider records gain nothing beyond the TP-06/TN-01-documented residual; production offers no records to pool, since nodes are no-log by design and test hooks are compiled out. Method: two operator roles run relays whose test builds log everything a lab build can (protocol fields, timing, operational metadata); records pooled offline; client→destination correlation classifier vs. pre-registered residual bounds; verify production binaries cannot emit these records (no `--test-hooks` feature). Pass: correlation at or below the bound; production binaries emit none of these record types. Fail: correlation above the bound, or any record type producible in production. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: THREAT_MODEL TP-06, TN-01, AD3; ONION_SPEC §6; this file §4.

**MKT-1: marketplace-platform association of users with traffic (Q20, with PROV-1).** Proves: the marketplace platform, combining its documented records with destination-side wire vantage (AD8), cannot associate users with traffic beyond documented residuals. Method: the marketplace role receives full DISCOVERY and SETTLEMENT records and colludes with the exit↔destination observer's captures; user→traffic classifier across fresh-identity sessions vs. a randomized control. Pass: association at chance at documented granularity; no combination of platform records and destination-side observation identifies a user's traffic. Fail: above-control association. Status: planned — not yet run; requires Phase 2/3 implementations. Depends: DISCOVERY_SPEC; SETTLEMENT_SPEC; IDENTITY_AUTH_SPEC; THREAT_MODEL AD3, AD8.

**LEAK-DNS series reservations** (stubs; authoritative definitions in `DNS_PRIVACY_SPEC.md` §8):
- **LEAK-DNS-2** — planned — not yet run; requires Phase 2/3 implementations. Reserved stub for the corresponding §8 transitions-matrix row; runs in the LEAK-DNS-1 lab.
- **LEAK-DNS-3** — planned — not yet run; requires Phase 2/3 implementations. Reserved stub for the corresponding §8 transitions-matrix row; runs in the LEAK-DNS-1 lab.
- **LEAK-DNS-4** — planned — not yet run; requires Phase 2/3 implementations. Default-configuration TUN capture: apps hardcoding a public resolver (raw 8.8.8.8 UDP) are caught at the TUN layer and re-routed through the in-tunnel stub (TN-04 residual).

## 3. Coverage table

| Q | Test ID(s) | One-line question |
|---|---|---|
| 1 | ANON-T1 | Can the entry node identify the final destination? |
| 2 | ANON-T2 | Can the middle node identify the client IP? |
| 3 | ANON-T3 | Can the exit node identify the client IP? |
| 4 | ANON-T4 | Can two colluding relays reconstruct the route? |
| 5 | ANON-T5 | Can one provider correlate a user's sessions across time? |
| 6 | ANON-T6 | Can marketplace services associate users with traffic? |
| 7 | LEAK-DNS-1 | Does DNS escape the tunnel? |
| 8 | LEAK-V6-1 | Does IPv6 escape the tunnel? |
| 9 | LEAK-FAIL-1 | Does traffic continue outside the tunnel after failure? |
| 10 | ROUTE-1 | Can a malicious node inject or replace routes? |
| 11 | ROT-1 | Can an attacker correlate entry and exit traffic? |
| 12 | ROT-2 | Are repeated fixed-exit sessions linkable? |
| 13 | SYBIL-1 | Can a Sybil node farm capture routes or link traffic? |
| 14 | DEV-1 | Do device identifiers correlate sessions? |
| 15 | TEL-1 | Does application telemetry reveal identity? |
| 16 | UPD-1 | Can the update channel be compromised? |
| 17 | TA-1 | Does timing/volume analysis reveal destinations? |
| 18 | PAY-1 | Does payment metadata reveal user activity? |
| 19 | REPLAY-1 | Can session identifiers be replayed? |
| 20 | PROV-1 + MKT-1 | Can colluding providers or a marketplace platform associate users with traffic? |

Coverage is 20/20: each question maps to exactly one test, except Q20, covered jointly by PROV-1 and MKT-1 (21 catalog IDs total). The LEAK-DNS-2..4 stubs extend the Q7 line into the full §8 series and map to no additional question.

## 4. Infrastructure

**Topology.** A 9-VM lab: 1 instrumented client, 6 relay nodes (configurable entry/middle/exit roles; test builds only — logging hooks compiled behind a --test-hooks feature flag never present in production binaries), 2 adversarial observer VMs (one at client↔entry, one at exit↔destination) running the correlation classifier against controlled packet traces.

Entry/middle/exit roles sit on relay VMs R1–R3; R4–R6 are re-rolled as hostile or Sybil builds for ROUTE-1, SYBIL-1, ANON-T4, and PROV-1. The exit↔destination observer also hosts the lab destinations, so destination ground truth and AD8 vantage share one machine. Captures are timestamped against a common lab clock so cross-leg comparisons are meaningful.

**Test-only logging.** The `--test-hooks` feature exists in lab builds only; production nodes are no-log by design, and PROV-1's production check verifies exactly that. Lab logs stay inside the lab and are destroyed after analysis.

**Traffic-correlation lab.** Controlled traces (identical synthetic workloads with recorded seeds, fixed-duration captures, repeated runs for variance estimates); classifier baseline (each profile measured as accuracy relative to the same classifier on unshaped traffic); honest metric plan (measured numbers per profile: accuracy vs. training-set size, mutual-information estimates, adversary-cost scaling; never a single pass number). Thresholds are pre-registered before each run and published with the results.

## 5. Independent review process

The directive requires independent reviewers before production. The review package comprises the specifications, the threat model, test results, and the code they were produced against. The results of this program in particular receive independent review before any production claim: reviewers who did not write the tests receive raw captures, analysis scripts, pre-registered thresholds, and the draft assessment, and their findings and disagreements are published alongside the assessment rather than resolved quietly. This review precedes the Milestone 10 external audits and is a §34 release quality gate.

## 6. Planned activities and trigger milestones

Nothing below has started; each activity is scoped here and triggered by a `ROADMAP.md` milestone.

**Adversarial multi-node testing (M9).** The full §2 catalog runs on the §4 testbed once multi-hop routing (M8) and the testnet (M9) exist: all 21 IDs plus the LEAK-DNS stubs, leak and kill-switch tests first since their failures are release-blocking. It produces the raw results every activity below reviews.

**Protocol analysis (M8–M10).** Manual analysis of ONION_SPEC, TRANSPORT_SPEC, DNS_PRIVACY_SPEC, TRAFFIC_ANALYSIS_SPEC, and IDENTITY_AUTH_SPEC against the THREAT_MODEL adversary set, starting with the multi-hop design at M8. Its output, confirmation or revision of the per-node visibility tables, is what ANON-T1..T4 assert against.

**Privacy reviews (M9).** Reviewers audit the leak classes end to end (LEAK-DNS-1, LEAK-V6-1, LEAK-FAIL-1, TEL-1, PAY-1, DEV-1) against data-flow inventories of the client. Trigger: a usable testnet client at M9.

**Smart-contract audits, when contracts exist (M9–M10).** The DISCOVERY_SPEC and SETTLEMENT_SPEC contract implementations are audited for the economic assumptions behind SYBIL-1 (Sybil cost) and the granularity boundaries PAY-1 asserts. Trigger: testnet deployment (M9); re-run before mainnet (M10).

**Cryptographic audits (M10).** Specialists audit the post-quantum handshake and layered encryption. AD1 (store-now-decrypt-later) cannot be exercised in a lab; design audit is the only meaningful treatment, and it gates release per §34.

**Penetration testing (M10).** An external firm attacks a deployed testnet under the THREAT_MODEL adversary definitions: hostile relays (ROUTE-1-class), update-channel compromise (UPD-1-class), deliberate fail-open attempts (LEAK-FAIL-1-class). Trigger: M10 (independent audits + penetration testing).

**Supply-chain audits (M10).** Dependency, build, and distribution-chain verification per `docs/security/SUPPLY_CHAIN.md`: the signature chain UPD-1 assumes, dependency provenance, reproducible builds. Trigger: the M10 audit list.

## 7. Results publication policy

When results exist, StarsVPN will publish a clear security and privacy assessment: per test and per profile, the measured numbers against the pre-registered thresholds. Failures are reported as failures, with the same prominence as passes; a missed threshold on a shipped profile is a release-blocking defect under §34, not a footnote. The assessment will state plainly what was not tested. No marketing language (no "unbreakable", "untraceable", or similar absolutes) may be derived from this program, and the published assessment will contain none.

## 8. Closing status

Every test in this program is planned, and none has been run: as of 2026-12-19 there are no results, no passes, no failures, and no blocks, only the definitions, methods, and criteria above, waiting on the Phase 2/3 implementations and the testbed. Consistent with §26 ("Never silently fail open"), this program is built not to succeed silently: definitions and thresholds are published here before any run, results will land in a separate results document, and until then this document states plainly that nothing has been tested.
