# STV Onion Routing Specification (ONION_SPEC)

**Status:** v0.1-draft / Date: 2026-12-19 / design documentation — not deployed software / wire-companion: TRANSPORT_SPEC.md (STVP)

This document specifies StarsVPN multi-hop route construction: how a client layers per-hop cryptographic channels over STVP transport sessions, what each node on a route can and cannot observe, and how routes fail, rotate, and expire. Nothing here is deployed; every normative statement is a design obligation to be verified by conformance tests before any release claim. Companions: `docs/protocol/TRANSPORT_SPEC.md` (STVP wire format, handshake, sessions), `docs/protocol/DISCOVERY_SPEC.md` (node records), `docs/security/THREAT_MODEL.md` (adversaries AD1–AD8, threat register).

---

## 1. Scope and relationship to STVP

The onion layer is not a second protocol; it is route construction on top of STVP. Every hop of a route is a complete, independent STVP session with its own handshake, `session_id`, epoch keys, and replay window (TRANSPORT_SPEC §3.8, §4.1–4.3). STVP defines the packet; this spec defines how packets are nested: a DATA payload of one session is a whole STVP packet of the next session toward the exit, and each hop strips exactly one AEAD layer (TRANSPORT_SPEC §5.1, §5.3). The inner MTU stays 1280 and the outer datagram `MAX_PACKET = 1400` (TRANSPORT_SPEC §2.2); §3 computes what nesting leaves.

```
 ┌────────┐  STVP   ┌────────┐  STVP   ┌────────┐  STVP   ┌────────┐   clear    ┌──────────┐
 │ CLIENT │ ───────► │ ENTRY  │ ───────► │ MIDDLE │ ───────► │ EXIT  │ ─────────► │ INTERNET │
 └────────┘ L_entry  └────────┘ L_middle └────────┘ L_exit  └────────┘  egress   └──────────┘
   plaintext P is sealed to exit, then middle, then entry:
   L_exit   = STVP_DATA(K_exit,   next=DEST,         payload=P)
   L_middle = STVP_DATA(K_middle, next=exit_addr,    payload=L_exit)
   L_entry  = STVP_DATA(K_entry,   next=middle_addr, payload=L_middle)
```

Everything outside this document — per-packet AEAD, nonces, replay windows, keepalive, rekeying, flow control — is inherited from STVP. New wire-visible fields are STVP extensions, which older relays must ignore, not reject (§4.1).

## 2. Route model

A **route** is an ordered hop list R = (h₁ … hₙ), n ∈ {1, 2, 3, 4}, selected by the client from verified `NODE_RECORD`s (DISCOVERY_SPEC §2.1: ML-DSA-65-signed, `record_seq` monotonic, 24 h TTL). h₁ is the **entry**, hₙ the **exit**, intermediate hops are **middles**; only the exit performs egress. No node ever learns a route beyond its adjacent legs.

**Default route length is 3 hops.** Single-hop (n=1) is permitted: it exposes the destination to the sole node in exchange for latency and must be labeled as such in the UI (TRANSPORT_SPEC §9.5). A 2-hop route has no middle, so entry+exit collusion links the ends directly; it is discouraged, and profiles may enforce ≥ 3 hops (THREAT_MODEL TP-06 rates entry+exit collusion "Severe"; the middle hop forces a colluding pair to correlate through a third node's timing behavior).

## 3. Hop limits and the nesting budget

Route length is capped at **3 middle hops, i.e. n ≤ 4 total** — the "safe operational limit". The binding constraint is the nesting budget: each hop's leg adds, per layered packet, one STVP common header (32 B, TRANSPORT_SPEC §2.1) + one AEAD tag (16 B) + one HOP_HEADER (22 B, TRANSPORT_SPEC §5.3) = **70 B per layer**, because every layer is a whole STVP packet.

| Layers (n) | Payload budget for P: 1400 − n×70 | Fits inner MTU 1280? |
|---|---|---|
| 1 | 1330 | yes |
| 2 | 1260 | no — 20 B short |
| 3 | 1190 | no — 90 B short (default n=3) |
| 4 | 1120 | no — 160 B short |

Consequence: at n ≥ 2 a full 1280 B inner packet does not fit one datagram. Inner packets larger than the n-layer budget are fragmented *before* sealing, on the STVP plaintext fragmentation plane (TRANSPORT_SPEC §2.6: ≤ 1352 B chunks, bounded reassembly). The recommended mode instead sets the OS interface MTU to the n-layer value (1330 / 1260 / 1190 / 1120), avoiding mid-route reassembly state entirely. n=4 stays structurally sound because 4×70 = 280 ≤ 1400 − 48: per-layer headers never overflow the outer packet. The cap sits where serial-handshake latency (§4) still fits `HANDSHAKE_TIMEOUT` and 70 B stays small relative to the 1352 B fragment budget; each added middle buys shrinking marginal anonymity (THREAT_MODEL TN-01, TQ-01) at linear latency and cost, so v1 fixes the cap at 4. Per-hop latency and cost are displayed per TRANSPORT_SPEC §5.3 / §9.5.

## 4. Route construction protocol

The client performs a **serial handshake**: an STVP session with h₁, then a full STVP handshake with h₂ tunneled inside the h₁ session, then h₃ inside h₁+h₂, and so on (TRANSPORT_SPEC §5.1). The client thereby holds an independent traffic key with every hop, and no hop's handshake is visible to a node off the route. Per-hop key establishment is ML-KEM-768 via each handshake's own KEM (TRANSPORT_SPEC §3.2–3.3) — no new KEM construction. Node identity is verified at every hop against the ML-DSA-65 key pinned in its discovery record (DISCOVERY_SPEC §2.1); a failure pauses the build in `Unverified` and never continues silently (TRANSPORT_SPEC §3.4).

**R1..Rn message flow (n=3 shown; the general case repeats the middle step):**

| # | Sender → receiver | What travels | Protection |
|---|---|---|---|
| R1 | client → h₁ | standard STVP `CLIENT_HELLO` / `NODE_HELLO` / `CLIENT_FINISHED` (TRANSPORT_SPEC §3.2) plus `CIRCUIT_ROLE` ext (type 0x06, STVP §5.2) declaring role=entry | plain STVP §3 profile |
| R2 | client → h₁ → h₂ | a complete second STVP handshake, tunneled as DATA inside the h₁ session; h₂'s hello carries `CIRCUIT_ROLE` role=middle, hop_position=2 | h₁'s AEAD layer |
| R3 | client → h₁ → h₂ → h₃ | a complete third STVP handshake inside h₁+h₂; h₃ declares role=exit, hop_position=3 | h₁+h₂ layers |
| R4 | client → (all hops) | `route_id` + per-hop binding MAC (§7), sealed to the innermost layer each hop can open | all layers |

The client signs nothing and presents no wallet credential inside any layer: accounting is anonymous-mode by default (TRANSPORT_SPEC §3.2 `CLIENT_FINISHED` accounting_prefs; SETTLEMENT_SPEC §6).

**New extensions proposed.** TRANSPORT_SPEC §5.2 already defines `CIRCUIT_ROLE` as ext type 0x06 (u8 role, u16 hop_position). This spec adds:

| Ext type | Name | Length | Content | Carried in |
|---|---|---|---|---|
| 0x07 | `ROUTE_BINDING` | 22 | u128 `route_id` ‖ u8 `hop_position` ‖ u8 `role` ‖ 16 B next-hop `addr_token` (all-zero for the exit layer) | `CLIENT_FINISHED` of each per-hop handshake (R4) |
| 0x08 | `ROUTE_MAC` | 48 | 32 B per-hop MAC over the route transcript (§7) + u16 epoch binding | every `REKEY_UPDATE`/`REKEY_ACK` on a circuit (§5) |

Both ride in the AEAD-authenticated header region (extensions are AAD; their values are public but tamper-evident — TRANSPORT_SPEC §2.3).

### 4.1 Backward-compatibility rule (dependency on STVP §2.7)

TRANSPORT_SPEC §2.7 lists extension types 0x01–0x05 with no explicit unknown-extension handling; §2.1's "unknown ⇒ drop" applies to packet *types* (and already rejects duplicate extension types per packet). Onion extensions (0x06–0x08) therefore travel only between route participants — a single-hop-only node never sees them. For forward safety this spec proposes the normative rule: **an STVP parser MUST skip an unknown extension record (advance by `ext_len + 2`) rather than reject the packet**, so a future onion extension cannot break an older relay mid-route. This is a proposed amendment to TRANSPORT_SPEC §2.7, flagged as such; until adopted, v1 relies on the scoping above.

## 5. Per-hop key schedule

Every hop runs the full STVP key schedule independently (TRANSPORT_SPEC §3.3): `early_secret` from that hop's ML-KEM-768 shared secret, per-direction `c/n_app_key` + `c/n_app_iv` for epoch 0, and a `rekey_secret` feeding epochs 1..255. The per-hop AEAD is ChaCha20-Poly1305 (mandatory under PQ-Secure; AES-256-GCM negotiable per STVP §2.3/§3.1), transcript hashes are SHA-512, and KDF is HKDF per RFC 5869 — all inherited unchanged from STVP, per hop. No key, IV, or secret of one hop is an input to another hop's schedule. The onion adds only domain-separation labels, so identical inputs at two hops cannot produce related keys:

```
hop_secret      = HKDF-Expand(session_secret, "STVP-v1-hop" ‖ u8(hop_position), 64)
route_bind_mac  = HKDF-Expand(hop_secret,     "STVP-v1-route-mac", 32)   // §7 binding MAC
addr_token_key  = HKDF-Expand(hop_secret,     "STVP-v1-addr-token", 16)  // seals next-hop token (§7)
```

Rotation follows TRANSPORT_SPEC §4.3 per hop: triggers are ≥ 0.75 × `EPOCH_PACKET_LIMIT` (2^32 packets) or ≥ 20 h epoch age, whichever first, plus circuit-level rekey coordination (STVP §4.1; THREAT_MODEL §5.3). Each hop rekeys its leg with a fresh ML-KEM-768 encapsulation to the peer's current-epoch KEM key; a `REKEY_UPDATE` naming `next_epoch ≤ current` is a `PROTOCOL_VIOLATION`, and hitting the packet limit without a completed rekey fails closed with `EPOCH_EXPIRED`. Hops rekey independently — staggering leaks less correlation signal than synchronized flips — but every `REKEY_UPDATE` carries `ROUTE_MAC` (ext 0x08) binding the new epoch to the same route_id, blocking epoch splices onto a different circuit. Expiration is per-hop: when a leg ends (idle 90 s, close, or epoch exhaustion) its keys are zeroized and the route loses that leg (§10).

## 6. Per-node visibility contract

The tables below are **protocol-design goals verified by testing, not automatic properties of onion routing**. Layering removes a node's *cryptographic access* to other layers; it does not by itself prevent implementation bugs, side channels, or a malicious node inferring from timing and volume what it cannot decrypt. Per the master directive, these properties must be verified against the actual information exposed by the implemented protocol — the "verified by" column names test hooks in docs/qa/ANONYMITY_TEST_PROGRAM.md (forthcoming) that must pass before any release claims them. Directive §13 forbids a universal identifier across sessions; §7 shows how route_id rotation enforces it.**Entry node (h₁)**

| Can observe | Must not receive | Enforced by | Verified by |
|---|---|---|---|
| Client transport address; next relay (h₂ address token); its leg's bytes/timing; its own session keys | Account identity, wallet, browsing content, DNS queries, final destination beyond its routing role, any h₃+ address | Anonymous accounting_prefs in every handshake (STVP §3.2); next-hop address rides only inside the entry layer's AEAD (STVP §5.3); DNS is forced inside the tunnel (THREAT_MODEL TN-04) | ANON-T1: instrumented entry asserts zero knowledge of h₃/destination; ANON-T2: packet capture shows no wallet/account field on the entry leg |

**Middle node (h₂…hₙ₋₁)**

| Can observe | Must not receive | Enforced by | Verified by |
|---|---|---|---|
| Previous and next hop address tokens; its leg's byte count and timing | Client IP, client identity, final destination, exit-side plaintext, content of any layer but its own | Layered AEAD — a middle strips one layer, outer/inner layers are ciphertext it cannot open (STVP §5.1); route_id arrives only in its own layer (§7) | ANON-T3: middle-node memory dump + capture show no endpoint addresses; ANON-T4: telemetry hash-chain consistency (STVP §5.4(3)) |

**Exit node (hₙ)**

| Can observe | Must not receive | Enforced by | Verified by |
|---|---|---|---|
| Previous hop (hₙ₋₁) address; destination; egress plaintext (by role — it is the egress point) | Original client IP, user identity, entry node identity, complete route, wallet | Client IP appears only on the entry leg (a different STVP session with different keys); route length and h₁ are sealed in layers the exit cannot open; accounting records carry byte totals only (TRANSPORT_SPEC §6) | ANON-T5: no client-IP-bearing field reaches the exit; ANON-T6: exit accounting record contains no route-composition data |

**Position privacy, stated honestly.** A relay can often tell its position. The first hop sees a direct client connection (no upstream leg) — it knows it is the entry. The last hop sees plaintext egress to the Internet — it knows it is the exit. Middle positions are position-private: a middle sees only adjacent relays and cannot distinguish "h₂ of 3" from "h₂ of 4" — it learns its own index from `CIRCUIT_ROLE` (STVP §5.2) but not the route length, and no relay learns non-adjacent hops. This is an accepted design property: knowing one's position does not reveal endpoints (tables above) and does not cross sessions (§7).

## 7. Route identifiers and unlinkability

**`route_id` is a 128-bit CSPRNG value generated by the client per route establishment** (TRANSPORT_SPEC §5.2) and is the only circuit-wide handle.

1. **Per-session, rotating.** A new route_id is drawn for every route build and replacement (§10); the old id is retired server-side on timeout. No route_id is ever reused across sessions, and no identifier beyond public node identity keys is shared across sessions at all.
2. **Per-hop delivery.** Each hop receives the route_id inside the innermost layer it can decrypt (via `ROUTE_BINDING`, ext 0x07), bound into its AEAD-authenticated transcript; a hop receiving a route_id already bound to a different upstream address raises `PROTOCOL_VIOLATION` (anti-substitution, STVP §5.2).
3. **Not a routing key.** Routing never uses route_id — routing by it would link legs; it is the correlation handle for rekey coordination, failure signaling, accounting chaining, and replacement only.
4. **MAC keys are per-hop.** `route_bind_mac` (§5) is derived per hop_position with distinct HKDF labels, so relays cannot forge or verify each other's binding MACs, and no relay can read another relay's HOP_HEADER: each next-hop address token is sealed under its own layer's key alone.
5. **Linkability ceiling.** What remains linkable is only the inherently observable: the client's transport address to its current entry, and the exit's egress address to destinations. route_id rotation plus fresh per-session STVP `session_id`s (128-bit CSPRNG, STVP §3.3) ensure no protocol-level identifier crosses sessions.

## 8. Attack surface and mitigations

| Attack | Description | Preventing mechanism | Residual risk |
|---|---|---|---|
| Relay substitution (AD3) | A node swaps the client's chosen next relay for one it controls, occupying two positions | Next-hop tokens are inside AEAD layers a substituting node cannot rewrite without breaking the tag (STVP §5.4(1)); route_id upstream binding rejects reuse from a different upstream (§7); manifest identity verification fails unknown nodes (STVP §3.4) | An adversary owning multiple staked identities can still occupy adjacent positions; diversity rules (THREAT_MODEL TP-04) are statistical, not perfect |
| Route injection (AD2) | An attacker injects an extra hop or parallel route from captured control packets | Per-direction keys + `dir_byte` in AAD make cross-leg splices fail authentication (STVP §2.3); reliable-plane ordering requires exact `seq` (STVP §3.5); `ROUTE_MAC` binds every rekey to the route_id (§5) | None at design level beyond generic parser RCE (THREAT_MODEL TE-02) |
| Session hijack | An adversary takes over an established leg mid-session (e.g., after key theft) | Keys never persist, are held mlock'd, and rekey at the STVP epoch limits (THREAT_MODEL TQ-05); a hijacker must also produce the per-hop `route_bind_mac` over the transcript (§5) | A node memory scrape within one epoch is bounded, not prevented (TQ-05 residual) |
| Replay (AD1/AD2) | Old DATA/control packets re-injected on any leg | STVP sliding window (1024) + per-direction keys + epoch in nonce and AAD (STVP §3.5); handshake replay dies at the cookie HMAC binding `client_nonce` to the source address (STVP §3.6) | Replay of captured datagrams works only against pre-rotation keys inside the 10 s dual-epoch window (STVP §4.3) — bounded, accepted |
| Downgrade | Forcing a weaker profile or shorter route on a session | The negotiation transcript is ML-DSA-signed and folded into key derivation (THREAT_MODEL §5.2); PQ-Secure-only clients fail closed on weaker offers (STVP §3.4); a node that downgrades itself fails attestation freshness and renders Unverified | Manifest staleness window (STVP §7.3): a stale manifest may honor a revoked key up to the 24 h freshness bound |
| Unauthorized route change | A relay redirects the circuit mid-session (different exit or path) | All next-hop tokens are AEAD-sealed per layer (§7); a changed address breaks the tag and the next hop drops (STVP §5.4(1)); fixed-exit policy (§9) rejects exit substitution outright | Selective misrouting *after* egress is bounded only by reputation and probabilistic telemetry sampling (STVP §8(10)) |

## 9. Fixed-exit and rotation interplay

The exit is a load-bearing anonymity decision: it sees destination traffic (§6), so silently swapping it mid-session would expose a second, attacker-chosen vantage point. Therefore:

1. **Strict fixed-exit policy.** The exit node is chosen once, at construction, from verified discovery records, and does not change for the life of the route — not on rekey, not on degrade, not on transient failure.
2. **Replacement is user-visible, never silent.** If the exit leg dies (§10), the client follows the user's preconfigured fallback: keep the surviving prefix and replace only the exit leg (STVP §5.6(5)), or fail closed. Either way the UI names the new exit before traffic resumes (TRANSPORT_SPEC §9.5); an automatic, unannounced exit swap violates this spec.
3. **Rotation interplay.** Per-hop rekeys (§5) never change the exit *node*, only that leg's epoch keys. Route-level rotation (a fresh route_id on a fresh route) is a user-level action; the old route drains fully before the new one carries traffic, so two routes never interleave under one identifier.

## 10. Failure matrix

Fail-closed is the only client posture: while a route is inconsistent, no traffic leaves the tunnel boundary. The kill switch (THREAT_MODEL B1, TN-04) blocks all egress outside the TUN in every state below, so route migration leaks nothing outside the tunnel.
| Failure | Detection | Client behavior | Route state |
|---|---|---|---|
| Entry leg dies | `KEEPALIVE_TIMEOUT` 60 s on h₁ (STVP §4.1); no upstream exists to signal | Full re-dial from scratch; new route_id; no retry into the same entry without a fresh verified record | Torn down; traffic suspended (kill switch closed) until a new route exists or the user stops |
| Middle leg dies | h₁ keepalive to h₂ times out; h₁ emits `ROUTE_ERROR` upstream (STVP §5.5) with route_id, failed position, reason | Prefix-rebuild: preserve entry leg + keys, fresh handshake with a replacement middle through the entry tunnel (STVP §5.6), new route_id for the new leg | Entry retained; data suspended during rebuild; exit leg preserved if reachable |
| Exit leg dies | hₙ₋₁ keepalive to hₙ times out; `ROUTE_ERROR` upstream; or exit closes (`ROUTE_BROKEN` 0x000C) | Replace exit leg only, per §9 fallback policy; user shown the new exit before resuming; no silent fixed-exit replacement | Entry+middle preserved; exit replaced or route ends per config |
| Rekey failure (any hop) | `REKEY_DEADLINE` 120 s expires without `REKEY_ACK` (STVP §4.3) | Fail closed with `REKEY_TIMEOUT`; leg never used past its packet/time limit (`EPOCH_EXPIRED` if the limit hits first); rebuild the leg as above | Affected leg torn down; rest per middle/exit rules |
| Partial route loss | Inconsistent `ROUTE_ERROR`s or keepalive deaths on non-adjacent legs | Treat the whole route as suspect: suspend traffic, rebuild the minimal affected suffix, re-verify per-hop telemetry (STVP §5.6(4)) before resuming | Rebuilt route with fresh legs; old route_ids retired on timeout |
| All routes dead | No verified node reachable (discovery exhausted) | Kill switch stays closed; UI states the outage honestly; no downgrade to plaintext, ever | No route; zero egress |

## 11. What this spec does NOT solve

Honest limits, per the master directive's prohibition on overclaiming:

1. **Global passive observation of entry + exit.** An adversary (AD1 with tap access, or any colluding entry+exit pair) measuring both the client↔entry and exit↔destination legs can correlate packet timing, sizes, and burst patterns to link source to destination. Multi-hop raises the cost of this correlation; it does not eliminate it. Traffic-analysis mitigations (padding, cadence shaping, fixed-framing at middle hops) are specified in a separate traffic-analysis document, not here; the per-hop bucket padding of TRANSPORT_SPEC §5.3 narrows but does not close the signal. This is THREAT_MODEL TN-01, the register's most important accepted residual.
2. **Compromised client device (AD5, TE-01).** Malware reads plaintext before encryption, scrapes per-hop keys from memory, or subverts the kill switch. No network protocol mitigates this; all guarantees end at the endpoint.
3. **Collusion of all hops on a route.** If every hop pools its view, the composite is the full route: entry contributes the client address, exit the destination, timing links them. Diversity rules and the default middle hop (THREAT_MODEL TP-04, TP-06) make all-hops collusion expensive, not impossible.
4. **Timing correlation through honest nodes.** Even absent collusion, per-hop processing and queue variance leave a correlation signal on each leg (THREAT_MODEL §8.4); v1 does not equalize protocol-logic timing beyond constant-time crypto primitives.
5. **Per-hop cost trade-off.** Every added middle multiplies handshake latency (a serial full STVP handshake per hop, ~3.5 KB `NODE_HELLO` each — STVP §2.4), adds 70 B per packet (§3), adds a rekey and keepalive plane, and narrows the un-fragmented payload budget (1330 → 1260 → 1190 → 1120). The UI displays per-hop latency and cost (TRANSPORT_SPEC §5.3, §9.5) so users see the price of each hop.

## 12. Conformance hooks

- The nesting-budget table (§3) and layer example (§1) are test-vector obligations; byte-identical encodings across implementations are required (TRANSPORT_SPEC §7.9, TEST_VECTORS_PLAN.md).
- The visibility contract (§6) is verified by the anonymity test program at docs/qa/ANONYMITY_TEST_PROGRAM.md (forthcoming; hooks ANON-T1..T6 defined here).
- Extension compatibility (§4.1) must be covered by the malformed-packet corpus: unknown extension types 0x09+ in packets between route participants are skipped, never rejected, per the proposed amendment to TRANSPORT_SPEC §2.7.
