# STV Traffic Analysis Defense Specification (TRAFFIC_ANALYSIS_SPEC)

**Status:** v0.1-draft, 2026-12-19. Design documentation for a public, honest, pre-launch project — nothing here is deployed software, and nothing here is a measured result: every cost figure is a design estimate pending on-target measurement (Section 7). This is the document [ONION_SPEC](ONION_SPEC.md) §11 points to for the traffic-shape correlation problem it explicitly leaves out of scope.

## 1. Overview and non-claims

**Scope.** Defenses against *traffic analysis* — inference from sizes, timing, volume, and cadence — as distinct from cryptographic attacks ([TRANSPORT_SPEC](TRANSPORT_SPEC.md) §7, [THREAT_MODEL](../security/THREAT_MODEL.md) §5). The core adversary is THREAT_MODEL **TN-01** (global traffic correlation) and **TP-06** (provider collusion): an adversary observing both the client↔entry and exit↔destination legs links source to destination. THREAT_MODEL's own verdict applies here: multi-hop raises the cost of correlation, it does not eliminate it — the register's most important accepted residual. Every mechanism below is therefore **cost-raising**; none is absolute.

**Non-claims up front.** Ordinary VPN encryption, including STV's post-quantum channels, does **not** defeat a global passive observer: encryption hides content, not the fact, size, or timing of communication. The master directive's prohibition on overclaiming governs this entire document. The per-hop bucket padding of TRANSPORT_SPEC §5.3 (multiples of 256 B, minimum 512 B, client-chosen per hop) narrows the correlation signal; it does not close it. Random-length keepalives (TRANSPORT_SPEC §4.2) remain distinguishable by their 20 s cadence — TRANSPORT_SPEC §8 disclaims any liveness-traffic cover, and this spec does not restore one.

## 2. Threat summary

An adversary with taps on both legs — AD1 (global passive) with tap access, or a colluding entry+exit pair (TP-06) — observes packet sizes, inter-packet timing, burst shape, and total volume on each leg, then correlates. Observability model, from the sibling specs:

- The entry leg leaks the client's transport address and traffic shape; the exit leg leaks destination metadata and plaintext patterns of non-TLS traffic (THREAT_MODEL honesty rules).
- Per-hop re-encryption (ONION_SPEC §5) changes packet *appearance* at every boundary but does not equalize *timing*; per-hop processing and queue variance leave a correlation signal even without collusion (ONION_SPEC §11.4).
- On a 3-hop route no single node sees both ends; a 2-hop route removes the middle and is directly linkable under entry+exit collusion (ONION_SPEC §2).
- Long-horizon adversaries accumulate samples across sessions; persistent identifiers convert per-session attacks into per-user attacks.

## 3. Mitigation toolbox

Each tool: mechanism, effectiveness, cost (bandwidth / latency / CPU / money), honest limits. Wire mechanisms build on the `PADDING` extension (TRANSPORT_SPEC §2.7, type 0x02, 0–255 zero bytes, receiver MUST NOT act on length) and the §5.3 bucket padding.

**T1 — Constant-rate / shaped traffic.** The client emits fixed-size frames on a fixed cadence (e.g., one 1190 B frame — the n=3 payload budget, ONION_SPEC §3 — per slot), carrying real data when available and all-zero `PADDING` dummies otherwise, on every leg. *Effectiveness:* the only tool here that materially raises the cost of entry-to-exit correlation — with both legs cadence-locked, per-packet size and timing carry near-zero signal, forcing the adversary to long-horizon volume and drop-pattern analysis. *Cost:* wire volume = rate × duration regardless of user traffic, so a lightly-used session sees a 10×–100× bandwidth multiplier (design estimate); ≤ one slot of added latency; fixed CPU per dummy frame. *Limits:* OS scheduling jitters the slot; session start/stop remain visible; the Section 6 billing rule is mandatory precisely because this mode floods the wire with non-payload bytes.

**T2 — Configurable padding.** Three knobs applied inside the AEAD before per-hop bucketing: *fixed* (every frame one size), *bucket* (next rung of a size ladder — the §5.3 mechanism generalized), *padded-to-MTU* (every frame to the route maximum: 1330/1260/1190/1120 B, ONION_SPEC §3). *Effectiveness:* removes per-packet size signal on a leg — high against trivial fingerprints, moderate against burst-shape analysis. *Cost:* ~0–12 % overhead for bucket, up to ~30 % average for padded-to-MTU on small-packet traffic (estimates). *Limits:* padding is per-leg with client-chosen ladders (entry and exit legs differ), but *volume totals* stay proportional — padding does not hide volume.

**T3 — Packet-size normalization.** The inner interface is clamped to inner MTU 1280 (TRANSPORT_SPEC §4.4) and the OS-facing MTU to the n-layer budget, so inner packets are never fragmented mid-route; bucketing at the inner MTU collapses distinct sites' size distributions toward a common frame histogram. *Effectiveness:* raises the sample count needed for website fingerprinting; defeats trivial count-and-size classifiers. *Cost:* near-zero bandwidth beyond T2, no latency, negligible CPU. *Limits:* fingerprinting research shows determined adversaries with modern classifiers still succeed against padded tunnels in realistic settings — this spec claims difficulty, not immunity.

**T4 — Timing jitter (send-window scheduling).** Outbound frames are held in a W ms send window and released at a CSPRNG-chosen point inside it. *Effectiveness:* smears the inter-packet timing that carries much of the entry-exit correlation weight; combined with T2 it degrades timing-and-size classifiers. *Cost:* adds 0–W ms per frame (default W = 50 ms, under the interactive-perceptibility threshold); CPU negligible. *Limits:* jitter is added, never removed — end-to-end application timing (TCP ACK clocks, keepalive cadence) still crosses the tunnel, and a global observer can average jitter out over long traces.

**T5 — Batching.** Frames accumulate in delay windows of B ms and coalesce into full-size wire frames, trading latency for fewer, larger, less informative units. *Effectiveness:* reduces packet-count granularity and breaks 1:1 packet correspondence between legs. *Cost:* 0–B ms latency; B ≤ 100 ms keeps interactive use (VoIP ~150 ms one-way) feasible; B > 250 ms suits background sessions only. *Limits:* a *fixed* B creates its own cadence signature — B is drawn from a range, never fixed.

**T6 — Relay diversity.** Path selection enforces distinct operator, ASN/hosting signature, and staking cohort per position, so a Sybil farm cannot hold two positions on one path (THREAT_MODEL TP-04, ONION_SPEC §4). *Effectiveness:* structural — entry+exit collusion becomes a two-party economic problem (stake, reputation loss, slashing) instead of a single-party one. *Cost:* no runtime cost; occasionally longer routes when diversity rules prune candidates. *Limits:* THREAT_MODEL TP-06 verdict — cost-raising only; a determined, well-resourced colluding pair retains the signal.

**T7 — Route rotation.** Fresh route_id per route establishment and replacement (ONION_SPEC §7); per-hop rekeys never change the exit; the old route drains fully before the new one carries traffic, so routes never interleave under one identifier (ONION_SPEC §9). *Effectiveness:* bounds the per-route observation window and refreshes the adversary's vantage set. *Cost:* one full serial handshake per rotation (~3.5 KB `NODE_HELLO` per hop, ONION_SPEC §3) plus user-visible latency. *Honest limit, per directive §18:* **rotation is NOT automatically more anonymous** — predictable rotation creates correlation opportunities, letting an adversary align observations across rotations and link successive routes by timing alone. Rotation intervals are therefore randomized within a profile range, and the exit is never silently swapped (ONION_SPEC §9.2).

**T8 — Session separation.** No identifier crosses sessions: route_id is a fresh 128-bit CSPRNG value per route, STVP session_ids are fresh 128-bit CSPRNG values, channel keys are per-session and never persisted (ONION_SPEC §7, TRANSPORT_SPEC §3.3). *Effectiveness:* converts the adversary's task from "follow the user" to "re-link every session from scratch." *Cost:* none. *Limits:* linkable *behavior* survives — see T9.

**T9 — Avoidance of persistent identifiers.** Beyond protocol fields: funding uses per-session derived addresses (on-chain amounts, never browsing activity — THREAT_MODEL TB-05), `CONNECTION_CLOSE` reasons MUST NOT carry identifiers (TRANSPORT_SPEC §2.8), no universal cross-session identifier exists (directive §13), and discovery manifests carry no per-client correlation handle. *Effectiveness:* removes the cheap linkage a long-horizon adversary would otherwise exploit. *Cost:* none. *Limits:* destination habits, funding timing, and usage rhythms remain observable; hygiene is necessary, not sufficient.

**T10 — Privacy-preserving connection management.** Extends TRANSPORT_SPEC §3.6/§7.8 discipline: pre-auth failures are generic (`HANDSHAKE_FAILED`, empty reason); unknown-session responses are shaped like cookie challenges with fixed jitter; keepalive payload length is random 16–64 B; idle termination is silent at 90 s (no distinguishable close signature). Traffic-profile negotiation itself rides the existing signed-transcript profile mechanism (TRANSPORT_SPEC §3.6/§7.3), so profile choice adds no new downgrade or fingerprint surface visible to non-route parties.

## 4. Normative profiles

Four presets over the toolbox; the traffic profile is one field of the existing STVP profile negotiation (TRANSPORT_SPEC §3.6) and maps to the `accounting_prefs` bitmap (TRANSPORT_SPEC §6). All cost columns are **(estimate, pending on-target measurement)** — the multipliers are arithmetic consequences of the parameters, not benchmarks.

| Parameter | Max Performance | Balanced Privacy | High Privacy | Maximum Practical Anonymity |
|---|---|---|---|---|
| Padding (T2) | off | bucket | padded-to-MTU | padded-to-MTU |
| Shaping rate (T1) | off | off | off | 1 frame / 100 ms slot, both legs |
| Jitter window (T4) | 0 ms | 0–20 ms | 0–50 ms | subsumed by T1 slotting |
| Batching delay (T5) | 0 ms | 0–50 ms | 0–100 ms | slot-sized (≤ 100 ms) |
| Route length | 1–3 hops (user choice, labeled) | 3 | 3 | 3–4, exit fixed |
| Rotation policy (T7) | manual | randomized 45–90 min | randomized 20–45 min | randomized 15–30 min |
| Dummystate on idle | keepalives only (20 s, TRANSPORT_SPEC §4.2) | keepalives only | keepalives + 25 % dummy slots | constant-rate continues while session is up |
| Bandwidth multiplier | 1.0× | ~1.1–1.3× | ~1.3–1.6× | 5×–50×, duty-cycle dependent (estimates) |
| Added latency | 0 ms | 0–20 ms | 0–100 ms | 0–100 ms + slot |
| CPU | baseline | negligible | low | moderate (per-slot dummy generation) |
| Honest UI label | "No traffic-analysis defense" | "Cost-raising only" | "Cost-raising only" | "Highest adversary cost, high price, still not absolute" |

The UI labels are normative per TRANSPORT_SPEC §9.5: the client MUST display the profile's honest characterization, and Max Performance MUST state plainly that it carries no traffic-analysis defense beyond encryption.

## 5. Resistance evaluation (honest verdicts)

| Attack | Tools | Verdict |
|---|---|---|
| Timing correlation | T1, T4, T5 | **Partial at best vs. a global observer.** Jitter and batching raise the sample cost; averaging over long traces recovers much of the signal; application timing crosses the tunnel untouched. Only constant-rate shaping (T1) materially raises the cost, at its bandwidth price. |
| Volume correlation | T1, T2 | **Padding raises cost; it does not eliminate.** Buckets hide per-packet sizes but leave totals proportional; only constant-rate dummies make leg volumes uninformative about payload volume — while making the presence of a shaped session itself conspicuous. |
| Website fingerprinting | T2, T3, T4 | **Size normalization helps against trivial fingerprinting; research shows determined adversaries succeed.** Padded-to-MTU plus jitter defeats count/size signatures, but modern classifiers exploit burst dynamics and loading order. No immunity claimed; T3 is a difficulty multiplier. |
| Long-term observation | T7, T8, T9 | **Worst case.** Persistent taps plus unlimited storage accumulate across sessions; identifier hygiene forces per-session relinking, but funding patterns and destination habits still leak. Rotation bounds each window only because it is randomized (directive §18). |
| Multiple-node collusion | T6, ONION_SPEC middle hop | **Cost-raising only** (THREAT_MODEL TP-06). Diversity rules plus the default middle hop force colluders through a third node's timing; a well-resourced colluding set retains the signal. All-hops collusion yields the full route (ONION_SPEC §11.3); nothing here changes that. |
| Entry-to-exit observation (core threat, TN-01) | T1, T2, T4, T6 | **Not eliminable.** Without constant-rate shaping, the legs retain a correlatable shape; with T1 the per-packet signal collapses but session boundaries, drop patterns, and duration remain. |
| Repeated-session linkage | T8, T9, T7 | **Identifier hygiene removes protocol-level linkage; behavioral linkage remains.** No route_id, session_id, key, or funding address crosses sessions; a user's habits still link sessions. |

### Entry-to-exit trade-off table (the core threat)

| Configuration | Residual adversary signal | Wire overhead (estimate) |
|---|---|---|
| No padding (Max Performance) | Full size/timing/volume signal; near-trivial correlation | 0 |
| Bucket padding only | Sizes bucketed; timing and totals proportional | ~1.1–1.3× |
| Padding + jitter | Sizes bucketed, timing smeared; totals proportional | ~1.2–1.6× |
| Constant-rate dummies (Max Practical Anonymity) | Per-packet signal ~eliminated; duration, start/stop, drop patterns remain | 5×–50× (duty-cycle dependent) |

The honest core of this spec: **only constant-rate dummies materially raise the cost of entry-to-exit correlation, and their overhead is high.** Users choose where to sit on that curve; the product does not pretend the curve has a free corner.

## 6. Accounting rule: billable vs. wire bytes

ECONOMICS sets the billing basis as `G = Σ (billable GB delivered) × (price per GB)` ([ECONOMICS](../tokenomics/ECONOMICS.md) §2) — *billable* GB, not wire GB. Per the master directive — do not implement traffic padding that creates misleading usage accounting — this spec sets a **normative rule**:

1. **Billable bytes = inner payload bytes only**: the tunneled IP packet bytes delivered to the inner interface — excluding STVP headers, per-layer headers (70 B/layer, ONION_SPEC §3), AEAD tags, fragmentation overhead, `PADDING` extension bytes, and dummy frames.
2. **Dummy and padding bytes are never billed** — to the user or between settlement parties. A dummy frame carries zero billable bytes by definition; padding bytes are marked non-billable in the accounting records.
3. **Accounting records MUST distinguish the two.** As a compatible amendment proposal to TRANSPORT_SPEC §6, the `ACCOUNTING_RECORD` gains `billable_bytes_up`/`billable_bytes_down` alongside the wire counters, with a flags bit marking "record contains billable split"; nodes on unshaped routes may emit wire bytes as billable where the two coincide. The client-side cross-check (TRANSPORT_SPEC §6) applies to the billable counters.
4. **Profiles cannot inflate billing.** Maximum Practical Anonymity raises the user's wire footprint enormously but their bill only by payload actually sent — consistent with ECONOMICS pricing bandwidth as a *provider* opex cost, not a user charge.
5. **The inverse abuse is closed:** a node cannot bill dummies it claims the client sent — billable bytes are client-verified and zero for dummies.

Without this split, constant-rate shaping would bill users for the defense itself — the misleading-usage failure the directive forbids.

## 7. Effectiveness measurement plan (planned experiments — not results)

No experiment below has been run; all figures in this document are design estimates. Hooks are defined for [ANONYMITY_TEST_PROGRAM](../qa/ANONYMITY_TEST_PROGRAM.md) (forthcoming; hooks named here for adoption verbatim):

- **TA-C1 (correlation).** Two recording taps (entry leg, exit leg) on an instrumented n=3 route; metric = classifier accuracy linking entry-leg to exit-leg traces per profile, shaped vs. unshaped, over fixed-duration captures of identical synthetic workloads. Success criteria pre-registered before the run.
- **TA-C2 (fingerprinting).** Closed-world website fingerprinting over the tunnel: site-identification accuracy from exit-leg traces per profile, reported as accuracy vs. training-set size — the honest metric is how adversary cost scales, not one number.
- **TA-C3 (volume/timing leakage).** Estimated mutual information between leg volumes and payload volumes per profile; cadence-detectability of keepalives and dummy slots (validating TRANSPORT_SPEC §8's no-liveness-cover disclaimer).
- **TA-C4 (accounting correctness).** Verify per TRANSPORT_SPEC §6 records that the billable split equals client-side payload counts on every profile, dummies bill zero, and settlement rejects padding-inflated claims.
- **TA-C5 (cost measurement).** On-target wire multiplier, added latency, and CPU per profile — replacing every "(estimate)" in Section 4 before any release claims a profile's cost column.
- **TA-C6 (rotation hygiene).** Verify directive §18 behavior: randomized intervals show no predictable rotation peak; old route drains before the new carries traffic (ONION_SPEC §9.3).

Every result this plan can ever produce lands in the same honest register: cost multipliers for the adversary, never guarantees.

## 8. Limitations

This spec does not claim to defeat a global passive observer — it raises that adversary's cost, sometimes steeply, always for a price. Padding does not hide volume; constant-rate dummies do not hide the session itself; jitter does not remove application timing; rotation is not automatically more anonymous when predictable (directive §18); identifier hygiene does not hide behavior; and the accounting split does not make defense free — providers still carry the wire bytes ECONOMICS prices into their opex. Long-term observation remains the worst case, all-hop collusion remains possible for the well-resourced, and endpoint compromise (THREAT_MODEL TE-01) voids every mitigation here at a stroke. These are the limits THREAT_MODEL TN-01 and ONION_SPEC §11 already accept; this document adds only a priced menu of ways to make the adversary's job harder — and the discipline to say exactly how much harder, and no more.
