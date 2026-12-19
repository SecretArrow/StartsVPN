# STVP — StarsVPN Transport Protocol

**Status:** v0.1-draft (engineering proposal — all constants are normative proposals open to review)
**Document:** startsvpn/docs/protocol/TRANSPORT_SPEC.md
**Wire version:** 1 (0x01)
**Audience:** implementers of the Rust production node core and the Anthropic Rattle reference parser (PoC), plus security reviewers.

> **Draft notice.** This is a v0.1-draft. Every concrete constant in this document (replay window, timers, MTU caps, record intervals) is an engineering proposal carrying a one-line rationale. It is normative in intent — two independent implementations that disagree with a value here are not interoperable — but values may be revised by the program before v1.0. The companion document `TEST_VECTORS_PLAN.md` defines the shared interop test-vector corpus.

---

## 1. Overview

STVP (StarsVPN Transport Protocol) is a UDP-first, datagram-oriented, cryptographically negotiated transport protocol that carries opaque inner IP packets between a StarsVPN client and a StarsVPN node, and composes into multi-hop circuits (entry / middle / exit). Its primary plane runs over UDP; a TCP-encapsulated fallback exists for networks that block or degrade UDP. All cryptography is mandated post-quantum or hybrid post-quantum, selected from FIPS 203/204/205 and established classical primitives, used only through vetted library APIs (e.g. a validated ML-KEM/ML-DSA implementation such as liboqs or a FIPS-validated module; implementers MUST NOT hand-roll lattice cryptography).

### 1.1 Design goals

1. **Confidentiality and integrity** of all traffic after the first flight, against a quantum-capable adversary recording traffic today ("harvest now, decrypt later").
2. **Post-quantum authentication** of node identity: a client verifies that the node answering its handshake controls the ML-DSA-65 identity key published in the signed network manifest. Man-in-the-middle substitution fails closed unless the user explicitly accepts an **Unverified** state.
3. **Replay resistance:** every data and control packet is bound to a per-epoch, per-direction sequence number checked against a sliding window; handshake transcripts are bound to fresh nonces and covered by signatures.
4. **Fail-closed behavior:** any ambiguity — unknown version, unknown type, malformed length arithmetic, expired key epoch, failed rekey deadline, un-verifiable identity — results in a silent drop or an explicit close, never in a best-effort continue.
5. **Validation before allocation:** a receiver parses and validates every length and bound from a fixed-size cursor before performing any heap allocation; packet parsing is designed to be provable in the Rattle PoC.
6. **Resource-exhaustion resistance:** hard caps on packet size, sessions per node, handshakes per source address, reassembly memory, and timers; rate limiting on all unauthenticated responses.
7. **Negotiated, displayed security profile:** each connection negotiates exactly one profile (`PQ-Secure`, `Hybrid-Secure`, `Classical-Compat`, or the display state `Unverified`), which is surfaced to the user and cannot be weakened silently (Section 3.4).
8. **Protocol migration:** explicit versioning and signed capability manifests allow STVP/2 to be introduced without downgrade ambiguity.

### 1.2 Non-goals (explicitly out of scope)

- **Traffic-correlation resistance beyond multi-hop.** STVP does not defend against a global passive adversary correlating timing, volume, and shape at entry and exit. Padding is provided as a mechanism, but full cover-traffic analysis resistance is unsolved and not claimed (Section 8).
- **Endpoint compromise.** If the client OS or the exit node host is compromised, no transport protocol helps.
- **Application-layer anonymization metadata** (DNS leaks, browser fingerprinting) — the responsibility of the upper stack.
- **Concealment that a VPN is in use.** The TCP fallback is distinguishable by fingerprint; STVP does not attempt traffic normalization in v1.
- **Policy enforcement against malicious exit usage** (abuse handling) — an operational concern outside the wire protocol, except that accounting hooks (Section 6) expose what is needed.

### 1.3 Terminology

| Term | Meaning |
|---|---|
| Client | The initiator endpoint: the StarsVPN app on the user's device, or an upstream node acting on a circuit's behalf. |
| Node | A StarsVPN relay with a published ML-DSA-65 identity key. Roles: **entry**, **middle**, **exit**. |
| Session | A single client↔node STVP association, identified by a 128-bit session ID and one negotiated profile. |
| Key epoch | A key generation within a session; epochs advance on rekey and have hard packet limits. |
| Circuit | A multi-hop path client → entry → … → exit, composed of one STVP session per hop. |
| Manifest | The signed network directory: node identity keys, KEM keys, supported profiles, versions. Signed with SLH-DSA and per-node ML-DSA-65. |
| PTO | Probe timeout: the retransmission timer base (RFC 6298-style SRTT/RTTVAR). |
| AAD | Additional authenticated data fed to the AEAD (the STVP header, direction-prefixed). |
| Inner packet | The tunneled IP packet carried in DATA payloads. |

### 1.4 Wire conventions

- All multi-byte integers are **unsigned, big-endian** ("network byte order").
- Byte offsets in tables are decimal, counting from 0 at the first byte of the UDP payload / TCP frame body.
- Sizes are written as bytes; `u8/u16/u32/u64` are unsigned integers of 1/2/4/8 bytes.
- "MUST / MUST NOT / SHOULD / MAY" are used per RFC 2119.
- Randomness comes exclusively from the **OS CSPRNG** (`getrandom(2)` / `/dev/urandom` / `BCryptGenRandom`); no PRNG seeding from timestamps, addresses, or counters is permitted anywhere, including session IDs, nonces, and padding.
- Serialization is canonical: no optional fields except where a length explicitly says so; parsers must reject trailing garbage inside typed structures.
- The spec is language-independent; the Rattle PoC and the Rust production core must produce byte-identical encodings of every message (see `TEST_VECTORS_PLAN.md`).

---

## 2. Packet format

### 2.1 Common header (v1)

Every STVP packet — over UDP or inside a TCP frame — begins with the common header. The session ID is variable-length by design so future versions can enlarge it without re-designing offsets; v1 permits exactly one value.

| Offset | Size | Field | Value / constraint |
|---|---|---|---|
| 0 | 1 | `version` | MUST be `0x01`. |
| 1 | 1 | `type` | Packet type code (Section 2.4). Unknown type ⇒ drop (fail-closed). |
| 2 | 1 | `flags` | Bit 0 `FRAG` (fragment, see 2.6); bit 1 `REKEY` (carries rekey initiation); bit 2 `PATH` (multi-hop forwarding, see 5); bits 3–7 MUST be 0 on send, nonzero ⇒ drop. |
| 3 | 1 | `sid_len` | Session ID length in bytes. MUST be `16` in v1; any other value ⇒ drop. |
| 4 | 16 | `session_id` | 128-bit CSPRNG value chosen by the session initiator (Section 3.3). |
| 20 | 1 | `key_epoch` | Current key epoch, 0 at establishment, +1 per completed rekey. Hard ceiling 255 (Section 4.3). |
| 21 | 8 | `seq` | u64 sequence number, per direction, per epoch; starts at 0, increments by exactly 1 per packet sent. |
| 29 | 2 | `payload_len` | u16 length of the AEAD ciphertext that follows the extensions. |
| 31 | 1 | `ext_count` | Number of extension records following (0–8). |
| 32 | var | `extensions` | `ext_count` records, each: 1 byte `ext_type`, 1 byte `ext_len` (0–255), `ext_len` bytes value. Parsers must reject two extensions of the same type in one packet. |
| var | `payload_len` | `ciphertext` | AEAD ciphertext (cleartext-with-no-tag only for `CLIENT_HELLO`, see 2.5). |
| var | 16 | `tag` | AEAD tag (Poly1305 / GCM). Absent only for `CLIENT_HELLO`. |

**Total packet size on the wire (UDP):** minimum 48 bytes (header 32 + tag 16, empty payload); maximum **1400 bytes** (`MAX_PACKET`, Section 2.2). The receiving parser computes, before any decryption:

```
packet_len  = datagram_len                         (given by recvfrom)
header_len  = 32 + sum(2 + ext_len for each ext)   (walked with a cursor, no allocation)
expected    = header_len + payload_len + 16
valid_size  ⟺ (expected == packet_len) ∧ (packet_len ≥ 48) ∧ (packet_len ≤ 1400)
```

If `valid_size` is false, the packet is dropped silently. This single arithmetic identity defeats all length-confusion and truncation attacks without allocating anything.

### 2.2 Maximum packet size and inner MTU

- **`MAX_PACKET = 1400` bytes** (whole UDP datagram). Rationale: 1400 fits the common worst-case path MTUs (PPPoE 1492, IPv6-in-PPP 1480, VPN-in-VPN nesting) below 1500−20−8 = 1472 (IPv4) and 1500−40−8 = 1452 (IPv6), with headroom for nested deployment; a conservative constant avoids the blackhole risk that a PMTU-fragile path punishes with silent loss.
- **`MIN_PACKET = 48` bytes.**
- The **inner (tunneled) link MTU is fixed at 1280** — the IPv6 minimum MTU — so inner IPv6 packets never require inner fragmentation, and any inner packet ≤ 1280 + inner IP header fits a single STVP DATA packet (1280 + 20 ≤ 1400 − 32 − 16 − 4 = 1348 plaintext budget). Rationale: eliminating inner fragmentation removes an entire class of reassembly state from the tunnel.
- **PLPMTUD** (RFC 8899-style, QUIC-inspired): `PATH_PROBE`/`PATH_PROBE_ACK` packets measure the real path MTU and RTT. The tunnel does not raise the inner MTU above 1280 in v1 (changing a live link MTU under TCP flows is disruptive); discovery is used for path health, RTT estimation, and detecting blackholes that justify TCP fallback (Section 4.6).

### 2.3 AEAD use, AAD, and nonce construction

Per-direction traffic secrets (Section 3.5) yield a 32-byte `key` and a 12-byte per-direction `iv`. For each packet:

```
nonce = iv XOR (0x0000 ‖ u16(key_epoch) ‖ u64(seq))    // 12 bytes
AAD   = dir_byte ‖ raw header bytes [offset 0 .. header_len)
        where dir_byte = 0x43 'C' for client→node, 0x4E 'N' for node→client
ciphertext, tag = AEAD_Encrypt(key, nonce, AAD, plaintext_payload)
```

Rationale: the per-direction static IV XOR sequence construction is the TLS 1.3 / QUIC pattern; the `dir_byte` and distinct per-direction keys make reflection and cross-direction replay impossible even if an implementation accidentally reused a secret; the epoch is inside both the nonce and the AAD, so a packet from epoch *n* can never be accepted in epoch *n+1*.

- `PQ-Secure` / `Hybrid-Secure` use **ChaCha20-Poly1305** (RFC 8439) as the mandatory AEAD; `AES-256-GCM` (with a hard cap of 2^24 packets per epoch, far below the 2^32 GCM safety bound) is a negotiable alternative under all profiles for hardware-accelerated nodes. Both appear in the AEAD list of the hello messages; the choice is covered by the downgrade-protection signature.
- The **header is transmitted in cleartext but authenticated as AAD** — session ID, epoch, and sequence must be visible to demultiplex sessions before decryption; everything else (including extension values such as padding length) rides inside the encrypted payload when confidentiality matters. The `FRAG`/`PATH`/`REKEY` flags are public by design and integrity-protected.

### 2.4 Packet types

| Code | Name | Reliable plane | Encrypted | Fragmentable | Notes |
|---|---|---|---|---|---|
| 0x01 | `CLIENT_HELLO` | yes | no tag (plaintext, Section 2.5) | no | Fits one packet by construction. |
| 0x02 | `NODE_HELLO` | yes | yes (handshake keys) | **yes** | ML-DSA-65 signature ⇒ ~3.4 KB ⇒ 3 fragments. |
| 0x03 | `CLIENT_FINISHED` | yes | yes (handshake keys) | no | MAC confirmation + optional client identity. |
| 0x04 | `DATA` | no (unreliable) | yes | **no — MUST be dropped if FRAG set** | Carries inner IP packets. |
| 0x05 | `KEEPALIVE` | no | yes | no | Payload ≥ 16 bytes of CSPRNG output. |
| 0x06 | `CONNECTION_CLOSE` | yes | yes | no | Error code + optional reason (Section 2.8). |
| 0x07 | `REKEY_UPDATE` | yes | yes | no | Initiates next epoch (Section 4.3). |
| 0x08 | `REKEY_ACK` | yes | yes | no | Confirms epoch switch. |
| 0x09 | `FLOW_CREDIT` | yes | yes | no | Control-plane byte credits (Section 4.4). |
| 0x0A | `PATH_PROBE` | no | yes | no | PLPMTUD probe + RTT measurement. |
| 0x0B | `PATH_PROBE_ACK` | no | yes | no | Echoes probe nonce + size. |
| 0x0C | `ROUTE_ERROR` | yes | yes | no | Multi-hop failure signaling (Section 5.5). |
| 0x0D | `ROUTE_REATTACH` | yes | yes | no | Secure route replacement (Section 5.6). |
| 0x0E | `ACCOUNTING_RECORD` | yes | yes | no | In-session usage summary (Section 6). |

Unknown type codes MUST be dropped without response (a rate-limited `CONNECTION_CLOSE` with `PROTOCOL_VIOLATION` is allowed only for packets that already authenticated). Fragmentation of `DATA` is deliberately forbidden — a 1400-byte STVP packet always fits a 1280-byte inner packet, so a fragmented DATA indicates an attacker or a broken sender, and refusing it caps reassembly exposure to the handshake plane.

### 2.5 The unauthenticated first flight

`CLIENT_HELLO` is the only packet without an AEAD tag (an authenticator would require a shared key that does not exist yet; the transcript signature in `NODE_HELLO` retroactively authenticates it — Section 3.4). Consequences that implementers must handle:

- Receivers MUST treat `CLIENT_HELLO` contents as attacker-controlled until the transcript check in `NODE_HELLO` verifies, and MUST rate-limit responses (Section 9.4).
- Senders MUST pad `CLIENT_HELLO` to ≥ 1024 bytes via the `PADDING` extension so the response amplification factor is bounded (~3.4×, because `NODE_HELLO` ≈ 3.5 KB).
- Any packet type other than `CLIENT_HELLO` arriving without a valid tag is a protocol violation ⇒ drop.

### 2.6 Fragmentation rules

Fragmentation applies only to fragmentable types (`NODE_HELLO` today) and works at the **plaintext message level**: the sender serializes the full message, splits it into chunks of ≤ 1352 plaintext bytes, and wraps each chunk as an independent, fully AEAD-protected STVP packet with flag `FRAG` and a `FRAGMENT_INFO` extension (type 0x01, 8 bytes: u32 `frag_id` CSPRNG, u8 `frag_index`, u8 `frag_total`, u16 `frag_offset`).

Receiver rules (all checked before any allocation beyond fixed-size scratch):

1. Only fragmentable types may carry `FRAG`; else drop.
2. `frag_total` ∈ [2, 16] and `frag_index` < `frag_total`; else drop.
3. `frag_offset == frag_index × 1352`; else drop (uniform chunking simplifies bounds).
4. Reassembly cap: `frag_total × 1352 ≤ 65535`; per-session at most **8 concurrent `frag_id`s** and **128 KiB total reassembly memory**; at either cap, the oldest incomplete group is evicted. Rationale: bounded state per session even under a fragment flood.
5. Incomplete groups are garbage-collected after **10 s** (≈ 100× a typical handshake RTT).
6. A completed message is parsed with the normal validation-before-allocation rules; failure ⇒ drop the whole group and (rate-limited) `CONNECTION_CLOSE`.

### 2.7 Extensions (v1)

| Type | Name | Length | Content |
|---|---|---|---|
| 0x01 | `FRAGMENT_INFO` | 8 | u32 frag_id, u8 index, u8 total, u16 offset (Section 2.6). |
| 0x02 | `PADDING` | 0–255 | All-zero bytes; forces uniform packet sizes (bounds amplification, shapes traffic). Receiver MUST NOT act on the length. |
| 0x03 | `COOKIE` | 16–32 | Server-issued HMAC under a rotating server key, `HMAC-SHA-512-384(server_key, client_ip ‖ client_nonce ‖ unix_minute)`; required by servers under load (Section 3.6). |
| 0x04 | `PROFILE_ECHO` | 8 | SHA-512/384 truncated transcript hash of the offered/chosen profile lists, mirrored in `NODE_HELLO` (belt-and-braces for downgrade display). |
| 0x05 | `SUPPORTED_VERSIONS` | 2–8 | List of STVP major versions the sender can speak, used during migration probes (Section 3.7). |

Extension values are inside the AAD (the whole header is AAD), so they cannot be tampered with silently; but their **content is public** — no extension may carry secret material.

**Unknown extension types (normative).** A receiver MUST skip extension records whose `ext_type` it does not recognize, continuing the walk with the next record; it MUST NOT reject the packet for that reason alone. Two rules keep this safe: (1) duplicates of a *known* type are still a protocol violation (drop), per the fail-closed rule in 2.1; (2) since ext content is public AAD material, an unrecognized record adds no executable semantics — skipping it cannot enable downgrade or route injection. Forward-compatibility note: onion-route control extensions (0x06 `CIRCUIT_ROLE`, 0x07 `ROUTE_BINDING`, 0x08 `ROUTE_MAC` — see `ONION_SPEC.md` §4.1) rely on this rule so that single-hop nodes ignore onion control data they are not a party to.

### 2.8 Error codes and secure termination

`CONNECTION_CLOSE` payload: u16 `error_code`, u8 `reason_len`, `reason_len` bytes of UTF-8 (≤ 200 bytes; MUST NOT contain identifiers, addresses, or key material). After sending `CONNECTION_CLOSE`, the sender MUST NOT send further packets on the session; the receiver responds with `CONNECTION_CLOSE` (echoing `NO_ERROR` if it initiated nothing) or drops after 3×PTO, then destroys state. The receiver MUST NOT echo an error code different from its own local condition if that would disclose internal state — pre-authentication failures use the generic `HANDSHAKE_FAILED` (0x0200) with empty reason (Section 7.8 covers oracle discipline).

| Code | Name | Fatal | Meaning |
|---|---|---|---|
| 0x0000 | `NO_ERROR` | yes | Clean close (idle policy, user request). |
| 0x0001 | `VERSION_MISMATCH` | yes | Peer speaks an unsupported major version. |
| 0x0002 | `PROFILE_REJECTED` | yes | No commonly acceptable security profile. |
| 0x0003 | `DECODE_ERROR` | yes | Length/type arithmetic failed (generic pre-auth). |
| 0x0004 | `PAYLOAD_TOO_LARGE` | yes | Peer exceeded per-message size rules. |
| 0x0005 | `SESSION_UNKNOWN` | no | Stale/unknown session ID (receiver re-keyed or expired state). |
| 0x0006 | `REPLAY_DETECTED` | yes | Sequence inside replay window but duplicate-tag — indicates an active attacker; close is mandatory. |
| 0x0007 | `EPOCH_EXPIRED` | yes | Packet limit reached without rekey (fail-closed, Section 4.3). |
| 0x0008 | `REKEY_TIMEOUT` | yes | Rekey did not complete within deadline. |
| 0x0009 | `HANDSHAKE_TIMEOUT` | yes | Peer never completed the handshake. |
| 0x000A | `STATE_VIOLATION` | yes | Packet type illegal in current state. |
| 0x000B | `RESOURCE_LIMIT` | yes | Local resource cap hit (generic pre-auth). |
| 0x000C | `ROUTE_BROKEN` | yes | Multi-hop path failed beyond this node. |
| 0x000D | `POLICY_VIOLATION` | yes | Local policy (ACL, quota) ended the session. |
| 0x000E | `PROTOCOL_VIOLATION` | yes | MUST NOT trigger automatic retry; indicates a bug or an attack. |
| 0x000F | `SERVER_OVERLOADED` | no | Try another node or back off (carries `Retry-After` seconds in reason). |
| 0x0010 | `MANDATORY_COOKIE` | no | Repeat `CLIENT_HELLO` with the `COOKIE` extension. |
| 0x0200 | `HANDSHAKE_FAILED` | yes | Generic pre-authentication failure (no detail, anti-oracle). |

Silent idle termination (no packet exchanged for `IDLE_TIMEOUT = 90 s`, keepalives included) destroys state without any final packet — the peer learns via its own idle timer; sending close frames to a dead address is pure amplification. Rationale for 90 s: 4.5× the keepalive interval, generous against temporary path loss, short enough to free node memory promptly.

---

## 3. Handshake and key agreement

### 3.1 Negotiated security profiles

Each connection negotiates exactly one profile from the manifest-signed lists. The profiles are ordered by strength, and the negotiated result is surfaced in the UI.

| Profile | KEM / key agreement | Identity signature | AEAD | Hash | Meaning |
|---|---|---|---|---|---|
| `PQ-Secure` | **ML-KEM-768** (FIPS 203) | **ML-DSA-65** (FIPS 204), **SLH-DSA-SHA2-128s** (FIPS 205) on the manifest | ChaCha20-Poly1305 (mandatory), AES-256-GCM (optional) | SHA-512 | Full post-quantum; only pure-PQ primitives. Default. |
| `Hybrid-Secure` | ML-KEM-768 + **X25519** (concatenated shared secrets) | ML-DSA-65 + **Ed25519ph** dual signature | ChaCha20-Poly1305 / AES-256-GCM | SHA-512 | Belt-and-braces during migration; secure if either lattice or classical assumption holds. |
| `Classical-Compat` | X25519 | Ed25519ph | ChaCha20-Poly1305 / AES-256-GCM | SHA-512 | For legacy peers only; UI MUST display it as weaker; enabled only by explicit configuration. |
| `Unverified` | any completed | **none — identity check failed** | any completed | — | Not a negotiated profile: a display state (Section 3.4); traffic proceeds only if the user explicitly overrides. |

Rationale for ML-KEM-768 over ML-KEM-512: 768 targets Category 2+ security with comfortable margin, and the ~1184-byte ciphertext is a fixed cost amortized over the session. SLH-DSA signs the network manifest (not per-handshake) because its stateless hash-based security is the strongest long-bet anchor available, while its slowness is irrelevant at manifest-publication cadence. ML-DSA-65 signs per-handshake because it is fast enough for that and matches the 768 KEM's security category.

### 3.2 The wire messages

**`CLIENT_HELLO` payload (cleartext, untagged):**

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | `client_random` — 32 bytes (counter-styled, see below) |
| 2 | 32 | (client_random continued) |
| 34 | 2 | `supported_versions` length-prefix, then version list (v1: `0x00 0x01`) |
| var | 2+N | `client_kem_pk` — the client's **ephemeral** ML-KEM-768 public key (N = 1184), with a 2-byte length prefix |
| var | 2+M | `client_profiles` — ordered list of profile codes the client accepts (1 byte each, from the manifest table) |
| var | 2+K | `client_aeads` — ordered list of AEAD codes (`0x01` ChaCha20-Poly1305, `0x02` AES-256-GCM) |
| var | 16 | `client_nonce` — CSPRNG, 128-bit replay binding |

The client generates a fresh ML-KEM-768 keypair per handshake attempt (CSPRNG) and discards the private key immediately after use; `client_random` is 32 bytes of CSPRNG output. Nothing in `CLIENT_HELLO` is secret; all of it enters the transcript hash.

**`NODE_HELLO` payload (encrypted under handshake keys, typically 3 fragments):**

| Offset | Size | Field |
|---|---|---|
| 0 | 32 | `node_random` (CSPRNG) |
| 32 | 1 | `chosen_profile` code |
| 33 | 1 | `chosen_aead` code |
| 34 | 2 | `node_kem_ct_len` (= 1184 for ML-KEM-768) |
| 36 | 1184 | `node_kem_ct` — ML-KEM-768 encapsulation **to the client's ephemeral KEM public key** |
| 1220 | 2 | `sig_len` |
| 1222 | var (~3309) | `signature` — ML-DSA-65 (or ML-DSA-65‖Ed25519ph for Hybrid) over the ASCII domain-prefixed transcript: `"STVP-v1-node-hello" ‖ SHA-512(all prior handshake bytes ‖ this message's fields up to sig_len)` |
| var | 32 | `manifest_hash` — SHA-512 of the network manifest the node honors, letting the client detect manifest divergence instantly |
| var | 8 | `epoch_start_time` — u64 unix seconds (bounds the session key's lifetime) |

Design note: the node encapsulates to the *client's* KEM key (reverse of TLS's usual direction) so the node's static KEM key never appears in the handshake — a node compromise of the static KEM key exposes no past session (forward secrecy on both sides once handshake keys are confirmed by `CLIENT_FINISHED`). The node's *identity* is anchored by the ML-DSA-65 signature over the transcript, which the client verifies against the manifest's published key.

**`CLIENT_FINISHED` payload (encrypted under handshake keys):**

| Offset | Size | Field |
|---|---|---|
| 0 | 32 | `finished_mac` = HMAC-SHA-512-384(handshake_traffic_secret, `"STVP-v1-finished" ‖ SHA-512(transcript-so-far))` |
| 32 | 2 | `accounting_prefs` — bitmap (anonymous mode, aggregate-only reporting) |
| 34 | var | (optional) client credential for accounting purposes, profile-dependent |

### 3.3 Key schedule (HKDF, labeled)

Hash = SHA-512 for `PQ-Secure`/`Hybrid-Secure`, SHA-384 for `Classical-Compat` (matching the classical key's security level). HKDF per RFC 5869, with domain-separated labels — every label is an ASCII string embedded verbatim in `info`:

```
salt            = SHA-512(client_random ‖ node_random)
early_secret    = HKDF-Extract(salt, ML-KEM-768.shared_secret)          // PQ-Secure
                  HKDF-Extract(salt, ML-KEM.ss ‖ X25519.ss)             // Hybrid:  concatenated
                  HKDF-Extract(salt, X25519.ss)                         // Classical-Compat
handshake_secret= HKDF-Expand(early_secret, "STVP-v1-hs-secret", 64)
c_hs_key        = HKDF-Expand(handshake_secret, "STVP-v1-c-hs-key", 32)   // client→node handshake
n_hs_key        = HKDF-Expand(handshake_secret, "STVP-v1-n-hs-key", 32)   // node→client handshake
c_hs_iv         = HKDF-Expand(handshake_secret, "STVP-v1-c-hs-iv", 12)
n_hs_iv         = HKDF-Expand(handshake_secret, "STVP-v1-n-hs-iv", 12)
session_secret  = HKDF-Expand(handshake_secret, "STVP-v1-session", 64)    // after FINISHED
c_app_key_e0    = HKDF-Expand(session_secret, "STVP-v1-c-app-key", 32)     // epoch 0
n_app_key_e0    = HKDF-Expand(session_secret, "STVP-v1-n-app-key", 32)
c_app_iv_e0     = HKDF-Expand(session_secret, "STVP-v1-c-app-iv", 12)
n_app_iv_e0     = HKDF-Expand(session_secret, "STVP-v1-n-app-iv", 12)
rekey_secret    = HKDF-Expand(session_secret, "STVP-v1-rekey", 64)        // feeds epochs 1..n (4.3)
```

Purpose column: `c_hs_*`/`n_hs_*` protect `NODE_HELLO` and `CLIENT_FINISHED`; `c_app_*`/`n_app_*` protect everything after establishment (DATA, KEEPALIVE, FLOW_CREDIT, etc.); `rekey_secret` is never used directly for traffic — it is the HKDF input for all later epochs, so traffic keys never derive from traffic keys.

**Session ID generation:** the initiator draws the 128-bit `session_id` from the OS CSPRNG **before** sending `CLIENT_HELLO`, carries it in the common header of every packet, and both parties mix it into the transcript (`session_id` is part of the AAD). Collisions are handled naturally: a node receiving a `CLIENT_HELLO` whose `session_id` collides with a live session from the same source address treats it as a protocol error (probability ≤ 2⁻¹²⁸ × sessions — the CSPRNG makes collisions negligible, and the check is defense in depth, not the primary defense).

### 3.4 Downgrade protection

The core rule: **the manifest is the floor.** The manifest (signed with SLH-DSA-SHA2-128s by the network authority, countersigned by each node's ML-DSA-65 key) lists, per node: identity key, KEM algorithm, supported profiles, supported AEADs, STVP versions. The client's policy is fixed at load time and cannot be lowered on the fly.

1. `NODE_HELLO`'s `chosen_profile` MUST be in the client's offer AND in the manifest's list for that node. A choice outside either ⇒ `PROFILE_REJECTED` close, user alerted — no silent fallback.
2. The transcript signature covers `chosen_profile`, `chosen_aead`, and the full offered lists, so a stripping attacker cannot present a weaker negotiation the node did not actually make.
3. A client configured `PQ-Secure`-only that receives only `Classical-Compat` offers MUST fail closed with `PROFILE_REJECTED` (0x0002) and surface the attempt in the UI as a possible downgrade event.
4. If identity verification fails (no manifest entry, wrong signature, stale manifest), the session state is `Unverified`: the implementation MUST pause, surface the failure, and continue only on explicit user action. The negotiated-crypto display (Section 9.5) shows `Unverified` in this state — **downgrade or substitution cannot happen silently**.
5. The `PROFILE_ECHO` extension lets the node echo a truncated hash of the offered lists in a second, independently-keyed packet — a defensive double-check against a single-packet rewrite attack on the response path.

### 3.5 Replay protection and the sliding window

Per direction, per epoch, the receiver keeps a **1024-entry sliding window** (one 1024-bit bitmap + highest-received `seq`):

- `seq > highest`: advance the window, clear bits for skipped values; deliver.
- `highest − 1024 < seq ≤ highest`: accept iff that bit is unset; else drop as replay and count the event.
- `seq ≤ highest − 1024`: drop as too-old.
- **Mandatory order enforcement for reliable-plane packets**: handshake, rekey, credit, close, route, and accounting packets additionally require `seq` to be exactly `last_reliable_seq + 1` in that direction; out-of-order reliable packets are buffered (cap 64) until the gap fills or 30 s elapses. Rationale: control-plane actions must not be skipped or reordered; the bitmap alone allows an attacker to delete one control packet by superseding it.

Window = 1024 rationale: at 1 Gbit/s of 1400-byte packets (~89k pps), 1024 packets ≈ 11 ms of reorder tolerance — above the ~1–5 ms reordering seen on real multipath Internet paths, cheap (128 bytes/session/direction) and a power of two (mask arithmetic). Rekey epochs also cap the counter well below u64 overflow (4.3).

### 3.6 Handshake anti-DoS (cookie exchange)

A node MAY answer an unauthenticated `CLIENT_HELLO` with `CONNECTION_CLOSE` code `MANDATORY_COOKIE` (0x0010) carrying a `COOKIE` extension: `HMAC-SHA-512-384(node_rotating_key, client_ip ‖ client_nonce ‖ unix_minute)`. The client retransmits the hello with the cookie appended. `node_rotating_key` rotates every 60 s with 2-key overlap, so cookies stay valid across the rotation boundary. Nodes MUST use this mode whenever handshake rate exceeds 50% of the configured cap or memory pressure is high. Benefits: (a) the expensive ML-DSA **signing** and ML-KEM decapsulation happen only for clients that proved address ownership; (b) the cookie binds `client_nonce`, killing trivial replay of hello floods. The cookie exchange happens before any per-session state is created (beyond a 128-byte rate-limit record).

### 3.7 Version negotiation

v1 packets: `version = 0x01`. A v2-capable node receiving a v1 hello answers v1 (the version list extension lets it note that v2 exists); a v1-only client cannot receive a v2 `NODE_HELLO`, because the node only picks a version present in **both** lists, else `VERSION_MISMATCH`. Major-version migration (STVP/2) proceeds by: (a) publishing the new version in the signed manifest; (b) dual-stack nodes answering in the highest mutually supported version; (c) clients pinning a floor version in policy. Because the manifest is signed, an attacker cannot cause a v2-capable pair to silently fall back to v1: the version lists are inside the signed transcript.

### 3.8 Handshake state machine

States: `CLOSED`, `COOKIE_REQ`, `WAIT_NODE_HELLO`, `WAIT_FINISHED`, `ESTABLISHED`, `FAILED`.

| # | Current state | Event | Guard / action | Next state |
|---|---|---|---|---|
| 1 | CLOSED | initiate | generate session_id, ephemeral KEM keypair, nonces; send CLIENT_HELLO | WAIT_NODE_HELLO |
| 2 | WAIT_NODE_HELLO | CLIENT_HELLO retransmit timer (PTO, max 5) | retransmit identical CLIENT_HELLO (same bytes incl. session_id) | WAIT_NODE_HELLO |
| 3 | WAIT_NODE_HELLO | rx MANDATORY_COOKIE close | attach COOKIE ext, retransmit | COOKIE_REQ → WAIT_NODE_HELLO |
| 4 | WAIT_NODE_HELLO | rx NODE_HELLO (validated, de-fragmented) | verify ML-DSA-65 sig vs manifest; check profile/aead/version per 3.4; derive handshake keys **before** any session state beyond replay bitmap; decrypt & parse | WAIT_FINISHED |
| 5 | WAIT_NODE_HELLO | NODE_HELLO invalid sig | local-only failure record; no response (anti-oracle) | FAILED |
| 6 | WAIT_NODE_HELLO | NODE_HELLO undecryptable / malformed | drop; count | WAIT_NODE_HELLO |
| 7 | WAIT_NODE_HELLO | hello timeout (10 s, 5 attempts) | abandon; free all state | FAILED |
| 8 | WAIT_FINISHED | rx CLIENT_FINISHED (node side) | verify finished_mac; derive app keys; emit session-established; start keepalive timers | ESTABLISHED |
| 9 | WAIT_FINISHED | rx NODE_HELLO retransmit | ignore (idempotent at sender) — node retransmits on its own PTO | WAIT_FINISHED |
| 10 | WAIT_FINISHED | rx DATA (client side) | legal: node entered ESTABLISHED early; verify + deliver, derive app keys, send FINISHED if not yet sent | ESTABLISHED |
| 11 | any pre-ESTABLISHED | rx CONNECTION_CLOSE | honor, zeroize keys, free state | CLOSED |
| 12 | any pre-ESTABLISHED | rx invalid-type/state combo | drop, count | (same) |
| 13 | ESTABLISHED | (normal traffic) | — | ESTABLISHED |
| 14 | ESTABLISHED | rx REKEY_UPDATE | 4.3 | REKEYING |
| 15 | ESTABLISHED | CONNECTION_CLOSE tx/rx | zeroize, free after 3×PTO drain | CLOSED |
| 16 | any | local error / resource cap | zeroize, free, optional close frame if keys established | CLOSED |

ASCII summary (client view; node view mirrors states 4/8/9/10):

```
            initiate
CLOSED ────────────────► WAIT_NODE_HELLO ──timeout──► FAILED
   ▲                          │  ▲ │                    (no response, state freed)
   │                     ok   │  │ MANDATORY_COOKIE
   │ close                      │  └─► COOKIE_REQ (re-hello)
   │                            ▼
   └──CLOSED◄── CONN_CLOSE   WAIT_FINISHED ──ok(node)──► ESTABLISHED
```

Transitions not listed are illegal: a packet arriving in a state that does not expect it is dropped (state 12), and repeated violations (≥ 8 in 10 s) trigger `CONNECTION_CLOSE` with `STATE_VIOLATION`.

---

## 4. Session state machines and transport behavior

### 4.1 Constants (v1 proposal)

| Constant | Value | Rationale (one line each) |
|---|---|---|
| `MAX_PACKET` | 1400 B | Fits worst-case path MTUs below 1452 (IPv6 PPP) with nesting headroom. |
| `KEEPALIVE_INTERVAL` | 20 s | A 64-byte packet every 20 s ≈ 3.2 kB/min per idle session (negligible), while staying below the 30–60 s UDP binding timeouts common on NAT routers so state is never dropped. |
| `IDLE_TIMEOUT` | 90 s | 4.5 keepalive intervals; generous vs transient loss yet frees node memory in ≤ 1.5 min. |
| `PTO_BASE` | 250 ms | Median Internet RTT ≈ 50–100 ms; 2.5× median covers initial handshake without a long stall. |
| `PTO_MAX` | 10 s | Caps exponential backoff for lossy links; aligns with handshake overall cap. |
| `HANDSHAKE_TIMEOUT` | 10 s / 5 attempts | Bounded state exposure on both ends; 5 PTO rounds ≈ 97% delivery on 50% loss. |
| `REPLAY_WINDOW` | 1024 pkts | ≈ 11 ms reorder tolerance at 1 Gbit/s; 128-byte bitmap; power-of-two masking. |
| `EPOCH_PACKET_LIMIT` | 2^32 pkts | Half the ChaCha nonce-use safety intuition, 2^32 leaves the u64 `seq` far from overflow and gives years of headroom at line rate. |
| `EPOCH_TIME_LIMIT` | 24 h | Key-rotation hygiene even on idle circuits; bounds ciphertext-availability window. |
| `REKEY_DEADLINE` | 120 s | 12 PTO_MAXs: a stalled rekey degrades to close rather than zombie state. |
| `KEEPALIVE_TIMEOUT` (declare path dead) | 60 s | 3 missed keepalives; below idle timeout so path-death is distinguishable from session end. |
| `MAX_SESSIONS_PER_NODE` | config, default 65536 | Node resource bound; DOS defense; per-node not per-protocol. |
| `MAX_HANDSHAKES_PER_IP_PER_SEC` | 8 | Hello floods from one source are capped before cookie exchange. |
| `REASSEMBLY_TOTAL` | 128 KiB/session | Bounds fragment-flood memory per session (Section 2.6). |
| `RELIABLE_BUFFER` | 64 pkts | Enough to absorb reorder without unbounded buffering of control packets. |
| `FLOW_WINDOW_INIT` | 1 MiB per direction | Same order as QUIC's initial flow window; fits receiver memory budget while congestion control governs actual throughput below it. |
| `CONGESTION_INIT` | 14 × MAX_PACKET | Matches modern QUIC/TCP IW (≈ 10–14 MTUs). |

### 4.2 Main session state machine

States: `CLOSED`, `CONNECTING`, `ESTABLISHED`, `REKEYING`, `DEGRADED` (path alive, capacity/reliability impaired), `DRAINING`, `TERMINATED`.

| # | State | Event | Action | Next |
|---|---|---|---|---|
| 1 | CLOSED | `open_session` | allocate fixed session record; CSPRNG session_id; hello | CONNECTING |
| 2 | CONNECTING | handshake completes (3.8) | install epoch-0 keys; start keepalive + idle timers; announce to routing layer | ESTABLISHED |
| 3 | CONNECTING | handshake fails / times out | free state | TERMINATED |
| 4 | ESTABLISHED | `EPOCH_*` limit approaching (≥ 0.75×packet limit or ≥ 20 h) | initiate `REKEY_UPDATE` | REKEYING |
| 5 | ESTABLISHED | 2+ consecutive PATH_PROBE loss bursts, or loss > 20% sustained 30 s | mark DEGRADED; begin MTU re-probe; optionally queue TCP-fallback evaluation (4.7) | DEGRADED |
| 6 | ESTABLISHED | idle timer fires | send KEEPALIVE | ESTABLISHED |
| 7 | ESTABLISHED | KEEPALIVE_TIMEOUT (60 s no traffic rx) | mark path dead; surface to UI; if multi-hop circuit, emit ROUTE_ERROR upstream | DEGRADED |
| 8 | DEGRADED | probes recover (< 5% loss for 30 s) | restore; re-probe MTU | ESTABLISHED |
| 9 | DEGRADED | degrade persists 300 s | local policy: continue degraded, or migrate to fallback transport, or terminate | DEGRADED / TERMINATED |
| 10 | REKEYING | REKEY_ACK received | swap to epoch n+1; reset seq counters and replay windows; reset timers | ESTABLISHED |
| 11 | REKEYING | `REKEY_DEADLINE` expires | `CONNECTION_CLOSE(REKEY_TIMEOUT)` | DRAINING |
| 12 | REKEYING | data rx (any epoch ≤ current) | continue serving old epoch until swap (dual-epoch window, 4.3) | REKEYING |
| 13 | any established | `CONNECTION_CLOSE` tx/rx | zeroize keys; DRAIN 3×PTO for strays; free | TERMINATED |
| 14 | any | local policy revoke / resource cap | close with `POLICY_VIOLATION`/`RESOURCE_LIMIT` | DRAINING |
| 15 | TERMINATED | entry | no state, no timers; packets with this session_id are dropped | CLOSED (implicit) |

ASCII:

```
                  open_session
   CLOSED ─────────────────────► CONNECTING ──fail──► TERMINATED
     ▲                               │ok
     │                               ▼
     │                          ESTABLISHED ◄──── recover ──── DEGRADED ◄──┐
     │                        ┌──────┼───────────── degrade ───────────────┤
     │                  limit │      │ probe-loss            persist>300s   │
     │                        ▼      │                                      │
     │                     REKEYING  │                                      │
     │                    ack│    │deadline                                │
     │                      ▼    ▼                                        │
     └── TERMINATED ◄── DRAINING ◄── CONNECTION_CLOSE (either side) ───────┘
```

### 4.3 Rekeying and key epochs

- Triggers (whichever first): epoch packets ≥ 0.75 × `EPOCH_PACKET_LIMIT`; epoch age ≥ 20 h; operator manifest event (node key rotation); circuit-level re-key coordination in multi-hop.
- The initiator sends `REKEY_UPDATE` carrying a fresh ephemeral ML-KEM-768 encapsulation **to the peer's declared current-epoch KEM key** (nodes publish per-epoch KEM keys in the manifest; clients re-encapsulate per handshake as usual) plus a u16 `next_epoch = current + 1`. Both sides derive epoch-n+1 traffic keys:

```
epoch_secret_n+1 = HKDF-Expand(rekey_secret, "STVP-v1-epoch" ‖ u16(next_epoch), 64)
c/n_app_key_n+1  = HKDF-Expand(epoch_secret_n+1, "STVP-v1-c/n-app-key", 32)
c/n_app_iv_n+1   = HKDF-Expand(epoch_secret_n+1, "STVP-v1-c/n-app-iv", 12)
```

- **Dual-epoch window:** after `REKEY_ACK`, the receiver accepts epoch n packets for at most 10 s more (replay window still enforced), then hard-closes the door: epoch-n keys are zeroized. This avoids a drop window during the swap without leaving old keys alive indefinitely.
- **Fail-closed:** if the packet limit is hit with no completed rekey, traffic in the old epoch is refused (`EPOCH_EXPIRED` close) rather than continuing past the nonce-safety bound.
- **Rollback rejection:** epoch numbers are monotonic; a `REKEY_UPDATE` naming `next_epoch ≤ current` is a `PROTOCOL_VIOLATION`.
- Epoch ceiling 255: the u8 field gives 255 rekeys; at ≥ 20 h per epoch a session would need 212 days to exhaust it — sessions are re-established long before; hitting 255 requires a full handshake.

### 4.4 Flow control and congestion control (QUIC-inspired, self-contained)

- **Flow control** protects receiver memory. Each direction grants byte credits via `FLOW_CREDIT` (u32 granted-bytes, cumulative). A sender MUST NOT have more than `peer_credit − bytes_in_flight` outstanding DATA plaintext bytes; exceeding it is `STATE_VIOLATION`. Initial credit 1 MiB; the receiver auto-grants in `FLOW_CREDIT` when the consumed half passes 512 KiB, sized to the app's socket-drain rate. No per-packet ACKs of individual DATA packets — STVP is unreliable for DATA; credits cover buffer occupancy only, and loss signaling comes from probes.
- **Congestion control** protects the network. STVP does not retransmit DATA (the inner IP stack — TCP inside the tunnel — already does); the STVP sender paces on an AIMD window `cwnd` with `CONGESTION_INIT = 14 × MAX_PACKET`, decreasing by half per detected loss event (PATH_PROBE loss ratio > 1% per RTT) and growing by 1 MSS-equivalent per RTT without loss, and a floor of 4 packets to avoid collapse on wireless jitter. Probes double as loss signal (PLPMTUD "ping" cadence: min(1 per 2 RTT, 1 per 10 s idle)), which keeps the design self-contained — no dependence on a specific inner-protocol behavior.
- Pacing: `PACING_RATE = cwnd / SRTT` smoothed per RFC 6298 (SRTT/RTTVAR from PATH_PROBE RTTs), burst cap 4 packets, so that rate increases do not materialize as back-to-back microbursts.
- Keepalives are outside `cwnd` (fixed 1-per-20 s); reliable-plane packets are ACKed implicitly by their counterpart (FINISHED, REKEY_ACK, credit echo) with the PTO timer for loss.

### 4.5 Keepalive and liveness

`KEEPALIVE` payload is ≥ 16 bytes of fresh CSPRNG output (variable 16–64) inside the AEAD. Why encrypted-random rather than a fixed byte: a NAT or on-path attacker cannot distinguish keepalive from data by content, and the random length resists trivial traffic-shaping signatures. The receiver does not reply (replying doubles amplification); liveness is inferred from any inbound traffic. Missing 3 consecutive intervals ⇒ path-dead determination. Idle sessions with zero inner traffic still send keepalives so NAT state and node-side liveness view stay coherent.

### 4.6 MTU discovery (PLPMTUD)

RFC 8899-style: after ESTABLISHED, the sender probes with `PATH_PROBE` sizes 1400 (v1 max) downward (1392, 1376, 1352, 1280, 1240, 1200) at 3 attempts each, 1 per RTT; the largest acknowledged size becomes `path_mtu`. All probes carry the probe nonce in the encrypted payload and are padded via `PADDING` to the exact target size. Probes below 1200 failing ⇒ declare `DEGRADED`, surface to UI, consider TCP fallback. Because the inner MTU stays 1280, this discovery informs path health and fallback decisions, not the tunnel MTU. Rationale: fixed inner MTU removes inner-fragmentation failure modes entirely; discovery still pays for itself by detecting blackholes and providing RTT/loss telemetry.

### 4.7 TCP fallback

For networks where UDP is blocked or PMTU-blackholed: the identical STVP packet stream is carried over TCP with a minimal frame layer, with no TLS dependence — the handshake runs over TCP end-to-end and the TCP stream uses the **same negotiated profile and keys**, so the declared security profile is preserved exactly:

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | `frame_len` (u16, ≤ 1400) |
| 2 | 2 | `frame_type` (u16; 0x0001 = STVP packet) |
| 4 | var | one whole STVP packet (≤ 1400 B), exactly as UDP payload |

Rules: one STVP packet per frame; the frame layer MUST reject `frame_len` > 1400 or 0 (fail-closed); no partial packets across frames; TCP connection established to the node's `tcp_port` from the manifest. The profile displayed to the user is whatever the PQ handshake negotiated — identical to UDP mode — because the fallback changes only the carrier, never the crypto. Cost: TCP-over-TCP meltdown for inner TCP flows is accepted and surfaced in the UI (open issue, Section 8). Handshake cookie exchange works unchanged. A node that offers TCP fallback advertises it in the manifest, allowing clients to preselect nodes when they detect UDP blockage.

---

## 5. Multi-hop (layered encryption, entry/middle/exit)

### 5.1 Model

A circuit is client → entry → (middle)* → exit, up to **3 hops total** in v1. Each hop is a full STVP session (its own handshake, keys, session_id). The client wraps inner packets in **layers**: it performs the handshake with each hop serially — entry first, then (through the entry tunnel) middle, then (through entry+middle) exit — so by construction the client holds a traffic key with every hop. A DATA packet for the exit is encrypted with the exit's key, then that ciphertext is encrypted to the middle's key (with the exit-bound address hidden inside), then encrypted to the entry's key. Each hop peels exactly one AEAD layer and forwards what remains toward the next hop address carried in the cleartext-after-decrypt next-hop header. Onion layering gives the entry node knowledge of (client address, next hop = middle) but never the exit; the exit sees (middle address, destination) but never the client. Middle nodes see neither endpoint address: they see the previous hop and next hop only.

What each role sees (and never sees):

| Role | Sees | Never sees |
|---|---|---|
| Entry | Client IP, client identity credential, middle address, per-hop bytes/timing for its leg, its own session keys | Exit address, exit-side destination, any plaintext, other legs' content |
| Middle | Previous and next hop addresses, byte count of its leg | Client identity, final destination, plaintext of any layer but its own |
| Exit | Middle address, destination, cleartext **destination traffic** (it is the egress) | Client identity, client IP, entry address, other legs' content |

### 5.2 Inter-node handshake and route identifier

Hops authenticate each other like any STVP session: each node's ML-DSA-65 identity key is in the manifest; the **initiator of each inter-node link is the previous hop** (entry dials middle, middle dials exit — never dialed backward), and the handshake embeds a `CIRCUIT_ROLE` in the authenticated `CLIENT_HELLO` extension set: ext type `0x06`, 3 bytes: u8 role (`0x01` entry, `0x02` middle, `0x03` exit), u16 hop_position. Each hop MUST verify the peer's role/position matches the manifest-consistent topology before accepting circuit traffic.

**Route identifier (`route_id`)**: a 128-bit CSPRNG value generated by the **client**, carried inside the innermost encrypted layer it shares with each hop (each hop gets the route_id inside the layer it can decrypt). The route_id is not secret, and it is not used for routing by itself (routing by it would link legs); it is the correlation handle for circuit management: rekey coordination, failure signaling (5.5), accounting record chaining (7), and route replacement (5.6). A hop that receives a route_id it already has bound to a different upstream address flags `PROTOCOL_VIOLATION` (anti route-substitution).

### 5.3 Layered DATA format

An exit-destined inner packet P:

```
L_exit   = STVP_DATA(node_exit_key,  next=DEST, payload=P)
L_middle = STVP_DATA(node_middle_key, next=exit_addr, payload=L_exit)
L_entry  = STVP_DATA(node_entry_key,  next=middle_addr, payload=L_middle)
```

Each layer's plaintext begins with a 22-byte `HOP_HEADER`: u8 `next_proto` (0x01 = another STVP layer toward next hop address, 0x02 = final: inner IP packet, 0x03 = circuit control), 2-byte length, 16-byte address token (v1: raw IPv4/IPv6 + port in a fixed 16-byte padded cell), and u16 next-hop session binding. Addresses of downstream hops are thus only ever visible to the hop that needs them, and only after peeling its layer. Per-hop padding policy: each layer pads to a bucket size (multiples of 256 B, min 512 B) chosen by the **client** per hop at establishment, so entry-leg and exit-leg volumes are not trivially ratio-identical; the real traffic-shape correlation problem is explicitly out of scope (Section 8).

Per-hop cost and latency are visible to the client: every `PATH_PROBE_ACK` from each hop carries hop_position and the hop's measured processing delta, and each hop appends a per-hop telemetry record (queued bytes, RTT contribution — inside the layer only the client can read). The UI can therefore display per-hop latency and cost before and during a session. (Costs themselves are settled via accounting, Section 7.)

### 5.4 Route substitution prevention

1. Layer addresses are inside AEAD-protected regions; a middle node cannot rewrite the next-hop address without breaking the tag — and a broken tag is dropped by the exit.
2. route_id binding per hop (5.2) rejects a reused route_id from a different upstream.
3. The client verifies per-hop telemetry consistency (each hop echoes a hash chain of the DATA sequence numbers it forwarded — sampled), making phantom-throughput attacks detectable.
4. The manifest lists the allowed node set; a substitution introducing an unknown node fails identity verification at the next handshake.

### 5.5 Per-hop failure signaling

When hop k detects failure (keepalive timeout to hop k+1, or exit link dead), it forwards a `ROUTE_ERROR` **upstream** (toward the client, through the already-established layers): payload = route_id, u8 failed_hop_position, u8 reason code (`0x01` node_down, `0x02` link_timeout, `0x03` policy_closed), u16 client-visible hint. The error travels inside the encrypted channel, so intermediate hops learn that hop k failed but nothing about destinations. The client, on receipt, marks the circuit leg dead and starts route replacement (5.6). A middle node that itself fails cannot signal — the entry detects its keepalive death and signals on its behalf. Clients MUST NOT auto-retry into the same failed hop without replacement (no silent re-dial that could be attacker-engineered).

### 5.6 Secure route replacement

1. Client selects a replacement hop (different node where possible) from the manifest.
2. Client performs a **fresh full STVP handshake** with the replacement hop, tunneled through the surviving upstream layers — the same serial-handshake construction as initial establishment (5.1). No key material is reused from the failed leg (forward secrecy per leg).
3. New route_id is generated for the new leg; the client binds it into the replacement leg's layer. The old route_id is retired server-side on timeout, and accounting for the dead leg is settled from signed partial records (7).
4. Data flow resumes at the new topology; the client verifies per-hop telemetry again before trusting the circuit.
5. If the entry hop itself died, replacement happens at the entry (full re-dial); if the exit died, only the exit leg is replaced, preserving the entry/middle legs and their keys.

Fail-closed note: during replacement the circuit carries no traffic; there is no "half-open" mode where a leg is used before its handshake completes.

---

## 6. Accounting integration

- **In-session records.** Each hop emits an `ACCOUNTING_RECORD` every 60 s of active traffic (and at close): u64 epoch_counter, u64 bytes_up, u64 bytes_down, u32 packets_up, u32 packets_down, u32 duration_ms, u8 flags. These are signed with the node's ML-DSA-65 key: signature covers record fields + session_id + route_id + epoch_counter.
- **Non-replayable numbering.** Each node maintains a monotonic u64 `record_counter` (persisted, gap-checked) included in the signature; settlement rejects any counter ≤ the node's last settled counter or any duplicate. Replay of an old record is thus cryptographically impossible at settlement, not merely policy-checked.
- **What settlement sees:** aggregate bytes/packets/duration per session per hop, the node identity, the record counter, and the route_id — enough for metered billing and fraud detection, nothing more.
- **What settlement never sees:** user identity (unless the user opts into identified billing), inner packet content, destination addresses (the exit knows destinations for egress, but its signed records expose only byte totals), client IP (entry knows it, records only byte totals), cross-leg linkage beyond the client-chosen route_id, and per-packet timing.
- **Client-side cross-check.** The client also counts per-leg bytes and can dispute a hop's record by presenting its own signed counter-range claims; disputes above a threshold trigger telemetry sampling (5.4(3)).

---

## 7. Security analysis

### 7.1 Threat model

Network adversary: passive recorder (harvest-now-decrypt-later) or active MITM on any leg, without quantum or with quantum compute. Node adversary: any single node honest-but-curious or fully malicious (its leg fails closed); two colluding adjacent hops can link their legs (a 2-hop circuit where entry and exit collude is linkable — the documented reason the default is 3 hops). Out of scope: global passive correlation, endpoint compromise, side channels listed in Section 8.

### 7.2 Replay

DATA/control packets: sliding window + per-direction keys + `dir_byte` in AAD (2.3, 3.5). Handshake: `client_nonce` is CSPRNG, bound into the cookie HMAC and the signed transcript; an attacker replaying `CLIENT_HELLO` gets, at most, a `MANDATORY_COOKIE` response (no state), and the cookie binds the nonce to the source address, so a replay from elsewhere fails. `REPLAY_DETECTED` closes the session on any duplicate tag: a duplicate under this construction implies active key reuse, which is a fault, not a network artifact.

### 7.3 Downgrade

All offers and choices are inside the signed transcript; the SLH-DSA-signed manifest is the policy floor; `PQ-only` clients fail closed on weaker offers; identity failures pause as `Unverified` (3.4). The remaining downgrade surface is manifest staleness — a client with a stale manifest may accept a key the authority has revoked. Mitigation: manifest freshness window (24 h hard, 1 h soft), revocation list in the manifest, and a UI warning when the manifest is near expiry. Residual risk accepted and documented (Section 8).

### 7.4 MITM

An active attacker must produce a `NODE_HELLO` signature under the manifest identity key; substituting their own key changes the verified identity and lands the session in `Unverified`, not a silent fallthrough. KEM ciphertexts bind both directions: the node encapsulates to the client's ephemeral key, and the client's ephemeral KEM public key is in the signed transcript, so a MITM cannot splice sessions without breaking ML-KEM or ML-DSA. Hybrid profile adds X25519 as an independent second factor.

### 7.5 Reflection

Impossible by construction: per-direction keys plus `dir_byte` in the AAD mean a node→client packet replayed to the node fails authentication (wrong key AND wrong dir byte), and vice versa. Cookie HMAC binds the client's address, preventing third-party reflection of hello exchanges.

### 7.6 Amplification

`NODE_HELLO` (≈ 3.5 KB, up to 3 fragments) vs padded `CLIENT_HELLO` (≥ 1024 B) caps response/input at ≈ 3.4×, well under DNS-class amplification; cookie mode drops it further for repeated sources. All pre-auth responses are rate-limited per source address; error responses to unauthenticated packets are never emitted except the cookie challenge.

### 7.7 Resource exhaustion (packet validation before allocation)

Parse order everywhere: (1) fixed-size header arithmetic (2.1) with zero allocation; (2) session lookup in a fixed-size table; (3) replay-window check; (4) AEAD open into a fixed scratch buffer — only then is plaintext deserialized, and typed payloads are validated with cursor arithmetic (no unbounded lengths: `payload_len` ≤ 1352 by construction, `ext_count` ≤ 8, `frag_total` ≤ 16, strings length-prefixed ≤ 200). Session caps, handshake-per-IP caps, reassembly caps, and reliable-buffer caps (4.1) bound worst-case memory to O(sessions × constants). The Rattle PoC's job is to prove these bounds hold under adversarial input (see `TEST_VECTORS_PLAN.md` malformed-packet corpus).

### 7.8 Oracle risks

Decryption failures are uniform: pre-auth failures emit only generic codes (`HANDSHAKE_FAILED`, `DECODE_ERROR`) with no reason bytes; AEAD tag failures are silently dropped (a drop is indistinguishable from noise); timing-constant comparisons for MACs; the cookie path does not reveal whether a session_id exists (unknown-session responses use the same shape as cookie challenges, delayed by a fixed small jitter). `PROTOCOL_VIOLATION` details are logged locally, never transmitted.

### 7.9 Interoperability test-vector requirements

Two independent implementations (Rust production core, Rattle reference PoC) MUST share: handshake transcripts (all 3 profiles), key-schedule derivations (all labels), nonce/AAD construction, replay-window edge behavior, fragmentation reassembly, malformed-packet rejection sets, and multi-hop layering. The corpus definition lives in `TEST_VECTORS_PLAN.md`; conformance = byte-identical message encodings and identical accept/drop decisions on every vector.

---

## 8. Open issues (explicit non-overclaims)

1. **Timing side channels are out of scope.** Processing-time variance (KEM decapsulation, signature verify) leaks session metadata; v1 does not attempt constant-time equalization of protocol logic beyond crypto primitives.
2. **Global traffic correlation is not solved.** Multi-hop with padding buckets narrows but does not eliminate volume/timing correlation; website fingerprinting through the exit remains possible.
3. **TCP-fallback fingerprinting.** The frame layer is recognizable by DPI; STVP v1 does not attempt carrier obfuscation.
4. **TCP-over-TCP meltdown** for inner TCP flows over the fallback; mitigation is application-level (inner UDP preference) — documented, not solved.
5. **Manifest staleness window** is a residual downgrade/failure surface (7.3).
6. **Two colluding adjacent hops** (or entry+exit in a 2-hop circuit) link their legs; 3 default hops and topology-aware node selection reduce but do not eliminate the risk class.
7. **PQ algorithm maturity.** ML-KEM/ML-DSA are young in deployment terms; the Hybrid profile exists precisely for this, and profile pinning is user policy.
8. **Sliding window vs. reliable-plane dual bookkeeping** (3.5) adds state; whether the bitmap alone suffices under measured reorder distributions is an open measurement question.
9. **Keepalive obfuscation** — random-length keepalives are still distinguishable by cadence; no claim of liveness-traffic cover.
10. **Per-hop telemetry sampling** (5.4(3)) is a probabilistic detection mechanism, not a proof of honest forwarding.

---

## 9. Implementation conformance notes

### 9.1 Parser discipline (Rattle PoC target)

- Parse from a cursor carrying (buffer, offset, remaining); every read decrements `remaining` first and fails closed on underflow. No pointer arithmetic, no untrusted `memcpy` sizes, no allocation before full validation.
- All length fields are checked against `remaining` at the point of read — never trusted then used later.
- The state machine (3.8, 4.2) is a total function: (state, event) pairs not in the table are drops; there is no "impossible" branch reachable by input.

### 9.2 Crypto library requirements

ML-KEM-768, ML-DSA-65 per FIPS 203/204; SLH-DSA per FIPS 205; ChaCha20-Poly1305 per RFC 8439; AES-256-GCM per NIST SP 800-38D; HKDF per RFC 5869; SHA-2 family per FIPS 180-4; X25519/Ed25519 per RFC 7748/8032. Implementations MUST use vetted libraries (e.g. a FIPS-validated module or a maintained, audited open-source implementation), MUST zeroize key material on free, and MUST draw all randomness from the OS CSPRNG.

### 9.3 Wire-format summary (one line)

`u8 ver=1 ‖ u8 type ‖ u8 flags ‖ u8 sid_len=16 ‖ 16B session_id ‖ u8 epoch ‖ u64 seq ‖ u16 payload_len ‖ u8 ext_count ‖ exts ‖ AEAD(payload, tag=16B)` — 32-byte base header, max 1400 B, big-endian.

### 9.4 Rate-limit reference values

Per source address: ≤ 8 hello attempts/s, ≤ 32 cookie challenges/min, ≤ 64 error frames/min. Per node: handshake concurrency ≤ `MAX_SESSIONS_PER_NODE`/4; global reassembly pool 8 × sessions. Exceeding any limit drops silently (no response is itself a response-free signal).

### 9.5 Display requirements (for the UI layer, normative)

Every session surfaces: negotiated profile (`PQ-Secure` / `Hybrid-Secure` / `Classical-Compat` / `Unverified`), node identity verification result, current key epoch, path MTU state, per-hop latency/cost, and degrade/fallback status. A profile change or `Unverified` state requires explicit user acknowledgment; it can never happen silently.

### 9.6 Change control

This document is v0.1-draft. Constants live in one normative table (4.1) so revisions are single-point; wire changes require a version bump (3.7); test vectors pin behavior (companion doc).

---

*End of STVP v0.1-draft specification. Companion: `TEST_VECTORS_PLAN.md`.*



