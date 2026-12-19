# STVP Test Vectors Plan — Interoperability Corpus (v0.1-draft)

**Companion to:** `TRANSPORT_SPEC.md` (STVP v0.1-draft, wire version 0x01)
**Purpose:** define the shared test-vector corpus that the **Rust production core** and the **Anthropic Rattle reference PoC** must both pass with byte-identical encodings and identical accept/drop decisions. "Conformance" means: given the same vector file as input (or the same seed material), both implementations produce the same output bytes and the same validation verdict, every time.

---

## 1. Vector file format

One JSON file per category, stored under `startsvpn/docs/protocol/vectors/` (generated, not hand-written). Common envelope:

```json
{
  "vector_id": "HS-003",
  "category": "handshake",
  "spec_version": "0x01",
  "profile": "PQ-Secure",
  "seed_material": { "client_random": "hex…", "node_random": "hex…", "kem_secret": "hex…" },
  "inputs":  { "…": "hex or structured fields…" },
  "expected": { "wire": "hex…", "derived_keys": ["hex…"], "verdict": "accept|drop|close:CODE" }
}
```

Deterministic derivation: all CSPRNG draws in vectors are replaced by explicit seed bytes recorded in `seed_material` (production code never does this — the harness injects them via a test-only randomness interface). Two implementations that share the seed material must derive identical keys, identical nonces, identical AAD, and identical ciphertexts for the fixed AEAD keys. ML-KEM/ML-DSA test-only keys are fixed and published once in `vectors/keys.json`, so both implementations reference the same keypairs (production always generates fresh keys; the vector harness pins them).

## 2. Handshake vectors (categories HS, HK, NI)

- **HS-n (transcripts):** one full three-flight transcript per profile (`PQ-Secure`, `Hybrid-Secure`, `Classical-Compat`), including the exact `CLIENT_HELLO`, fragmented `NODE_HELLO` (with fragment offsets recorded), and `CLIENT_FINISHED` bytes; expected `session_id` echo, chosen profile code, transcript hash, and final traffic keys per direction for epoch 0.
- **HK-n (key schedule):** unit vectors for every HKDF label in §3.3 and §4.3 of the spec — `early_secret`, `handshake_secret`, all four handshake keys/IVs, `session_secret`, all four epoch-0 app keys/IVs, `rekey_secret`, and one epoch-1 derivation. Each vector gives inputs and the exact 64/32/12-byte outputs. This is the highest-value category: any label typo between implementations is caught instantly.
- **NI-n (nonce/AAD):** vectors binding `seq`, `key_epoch`, and direction byte to the 12-byte nonce and the AAD prefix; include the epoch-wrap case (`key_epoch` 0x00 → 0x01) and the reflection case (same `seq` in both directions must produce different nonces).

## 3. Replay vectors (category RP)

- Sequence numbers at window edges: `seq = highest`, `highest+1`, `highest+1023` (out of window), `highest−1024` (boundary), `highest−1025` (too old), duplicates inside the window (same bit twice), and gaps then late fill. Expected verdicts: accept/drop per the bitmap, with the `REPLAY_DETECTED` close case when a duplicate reliable-plane packet with a mandatory-order violation arrives.
- Reliable-plane ordering: `REKEY_UPDATE` with `seq` gap (must buffer), gap fill, gap timeout (30 s simulated), and rollback `REKEY_UPDATE` (`next_epoch ≤ current` ⇒ `PROTOCOL_VIOLATION`).

## 4. Fragmentation vectors (category FR)

- A 3-fragment `NODE_HELLO` in order, and permutations of arrival order; a fragment arriving twice (idempotent reassembly); `frag_total` 2 and 16 (bounds); the evictions case: 9 concurrent `frag_id`s on one session (oldest evicted); 129 KiB total reassembly (cap hit); garbage-collect timer expiry; `frag_offset` mismatch; `FRAG` flag on a `DATA` packet (must drop).

## 5. Malformed-packet corpus (category MP)

Both implementations must return identical verdicts (drop, silently, no allocation beyond fixed scratch — the Rattle PoC additionally proves this bound). Categories, at minimum 3 concrete byte-level cases each:

1. **Size arithmetic:** `payload_len` inconsistent with datagram length (short by 1, long by 1); datagram < 48; datagram > 1400; `expected == packet_len` edge exactly at 1400 and at 48.
2. **Header fields:** `version` 0x00/0x02/0xFF; unknown `type` 0x77; `flags` reserved bit set; `sid_len` 0/15/17; `ext_count` 9; duplicate extension type; extension length overrunning the declared header.
3. **AEAD failure:** corrupted tag (1-bit flip at each of first/middle/last byte); truncated tag; AAD manipulation (flipped `key_epoch` bit must fail).
4. **Handshake abuse:** `CLIENT_HELLO` replayed to a different address (cookie failure); `NODE_HELLO` with signature over a tampered transcript; signature from a key not in the manifest (Unverified path); `finished_mac` wrong.
5. **State machine abuse:** `DATA` in `WAIT_NODE_HELLO`; `REKEY_ACK` in `CONNECTING`; `CONNECTION_CLOSE` echo loop (must not ping-pong).
6. **Multi-hop:** tampered `HOP_HEADER` next-hop address (tag failure); route_id collision from a different upstream; `ROUTE_ERROR` from a hop position that is not in the circuit.

## 6. Accounting vectors (category AC)

Two signed `ACCOUNTING_RECORD`s with counters N and N+1 (accept), a duplicate of counter N (reject at settlement), an out-of-order counter (reject), and byte-count fields cross-checked against the client-side claim vector.

## 7. Process

Vectors are generated by a Rust generator (the production core's own serializer, with pinned seeds), committed as data, and consumed by the Rattle PoC as a read-only corpus. Any spec change that alters a wire byte or a derived key MUST regenerate the corpus and note the delta. The corpus is the single interop arbiter: implementation disagreements are filed as spec issues first (the spec, not either implementation, is normative).

**Count target at v0.1:** ≥ 12 HS/HK/NI, ≥ 10 RP, ≥ 10 FR, ≥ 40 MP, ≥ 4 AC — 76+ vectors, all committed under `startsvpn/docs/protocol/vectors/` with a `MANIFEST.json` listing vector IDs, category, and SHA-256 of each file.
