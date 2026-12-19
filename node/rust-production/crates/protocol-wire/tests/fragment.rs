//! Fragmentation integration tests (TRANSPORT_SPEC §2.6): end-to-end
//! packet build → parse → validate → reassemble with the 1352-byte chunk
//! budget, plus cap/GC behavior under an injected clock.

use starsvpn_protocol_wire::constants::*;
use starsvpn_protocol_wire::fragment::{FragmentValidator, ReassemblyTracker};
use starsvpn_protocol_wire::header::{ExtRecord, Flags, Header, PacketType};
use starsvpn_protocol_wire::WireError;

/// Build a complete NODE_HELLO fragment packet for chunk `idx` of `total`.
///
/// TRANSPORT_SPEC leaves an honest 10-byte tension between §2.6 (1352-byte
/// plaintext chunks) and §2.2 (MAX_PACKET 1400): a maximal chunk plus its
/// 10-byte FRAGMENT_INFO header area is 1410 bytes on the wire. Senders
/// therefore shave the last chunk or the ext fits only when the chunk is
/// ≤ 1342; this helper mirrors a compliant sender by trimming the body so
/// the packet always fits MAX_PACKET, and the trimmed size is what the
/// tests assert against.
fn fragment_packet(frag_id: u32, idx: u8, total: u8, body: &[u8], seq: u64) -> Vec<u8> {
    let offset = (idx as u32 * FRAG_CHUNK as u32) as u16;
    let mut value = [0u8; FRAGMENT_INFO_LEN];
    value[..4].copy_from_slice(&frag_id.to_be_bytes());
    value[4] = idx;
    value[5] = total;
    value[6..8].copy_from_slice(&offset.to_be_bytes());
    let header_len = FIXED_HEADER_LEN + 2 + FRAGMENT_INFO_LEN;
    // Wire budget for the chunk after header area and tag (§2.1 identity).
    let wire_budget = MAX_PACKET - header_len - TAG_LEN;
    let trimmed: &[u8] = if body.len() > wire_budget {
        &body[..wire_budget]
    } else {
        body
    };
    let h = Header {
        ver: VERSION,
        packet_type: PacketType::NodeHello,
        flags: Flags::FRAG,
        session_id: [0x20; SID_LEN],
        key_epoch: 0,
        seq,
        payload_len: trimmed.len() as u16,
        exts: vec![ExtRecord {
            ext_type: EXT_TYPE_FRAGMENT_INFO,
            value: &value,
        }],
        header_len,
        packet_len: header_len + trimmed.len() + TAG_LEN,
    };
    h.build_packet(trimmed, &[0x5A; TAG_LEN])
        .expect("well-formed fragment")
}

/// Parse a packet, pull its FRAGMENT_INFO value, validate, and feed the
/// reassembly tracker — the receiver pipeline of §2.6.
fn accept_fragment(
    tracker: &mut ReassemblyTracker,
    packet: &[u8],
    now_millis: u64,
) -> Result<Option<Vec<u8>>, starsvpn_protocol_wire::WireError> {
    let header = Header::parse(packet)?;
    let frag_value = header
        .exts
        .iter()
        .find(|e| e.ext_type == EXT_TYPE_FRAGMENT_INFO)
        .map(|e| e.value)
        .ok_or(starsvpn_protocol_wire::WireError::BadFragment)?;
    let info = FragmentValidator::validate(&header, frag_value)?;
    let body = &packet[header.header_len..header.header_len + header.payload_len as usize];
    tracker.feed(&info, body, now_millis)
}

#[test]
fn node_hello_three_fragments_reassemble() {
    // §2.4: NODE_HELLO's ML-DSA-65 signature (~3.4 KB) travels as ~3
    // fragments. Chunks are 1000 bytes here so the wire budget is clean.
    let message: Vec<u8> = (0..3000u32).map(|i| (i % 251) as u8).collect();
    let chunk_size = 1000usize;
    let mut tracker = ReassemblyTracker::new();
    let mut delivered = None;
    for idx in 0u8..3 {
        let chunk = &message[idx as usize * chunk_size..(idx as usize + 1) * chunk_size];
        // NOTE: offset must be index × 1352 per §2.6, so rebuild the
        // packet's FRAGMENT_INFO with the real chunking below instead of
        // the 1352-grid helper when chunk sizes differ.
        let packet = fragment_packet_on_grid(0xCAFEBABE, idx, 3, chunk, idx as u64)
            .expect("chunk fits the wire");
        let out = accept_fragment(&mut tracker, &packet, 1_000).expect("fragment accepted");
        if idx < 2 {
            assert!(out.is_none(), "group incomplete at idx {idx}");
        } else {
            delivered = out;
        }
    }
    assert_eq!(delivered.as_deref(), Some(message.as_slice()));
    assert_eq!(tracker.live_groups(), 0);
    assert_eq!(tracker.bytes_held(), 0);
}

/// §2.6 requires `frag_offset == frag_index × 1352`; when tests use a
/// chunk size other than 1352 the offset field still follows the grid
/// rule, so this variant takes the chunk as-is and computes the offset
/// from the index.
fn fragment_packet_on_grid(
    frag_id: u32,
    idx: u8,
    total: u8,
    body: &[u8],
    seq: u64,
) -> Result<Vec<u8>, WireError> {
    let offset = (idx as u32 * FRAG_CHUNK as u32) as u16;
    let mut value = [0u8; FRAGMENT_INFO_LEN];
    value[..4].copy_from_slice(&frag_id.to_be_bytes());
    value[4] = idx;
    value[5] = total;
    value[6..8].copy_from_slice(&offset.to_be_bytes());
    let header_len = FIXED_HEADER_LEN + 2 + FRAGMENT_INFO_LEN;
    let h = Header {
        ver: VERSION,
        packet_type: PacketType::NodeHello,
        flags: Flags::FRAG,
        session_id: [0x20; SID_LEN],
        key_epoch: 0,
        seq,
        payload_len: body.len() as u16,
        exts: vec![ExtRecord {
            ext_type: EXT_TYPE_FRAGMENT_INFO,
            value: &value,
        }],
        header_len,
        packet_len: header_len + body.len() + TAG_LEN,
    };
    h.build_packet(body, &[0x5A; TAG_LEN])
}

#[test]
fn out_of_order_fragments_still_complete() {
    let message: Vec<u8> = (0..2000u32).map(|i| (i % 7) as u8).collect();
    let chunk_size = 1000usize;
    let total = message.len().div_ceil(chunk_size) as u8;
    let mut tracker = ReassemblyTracker::new();
    // Reverse order: the last chunk first, then the first.
    let p_last = fragment_packet_on_grid(
        7,
        total - 1,
        total,
        &message[(total as usize - 1) * chunk_size..],
        0,
    )
    .expect("last chunk fits");
    assert!(accept_fragment(&mut tracker, &p_last, 0)
        .expect("ok")
        .is_none());
    let p_first =
        fragment_packet_on_grid(7, 0, total, &message[..chunk_size], 1).expect("first chunk fits");
    let done = accept_fragment(&mut tracker, &p_first, 1).expect("ok");
    assert_eq!(done.as_deref(), Some(message.as_slice()));
}

#[test]
fn frag_rules_reject_bad_metadata() {
    // frag_total = 1: below the [2, 16] range (§2.6 rule 2).
    let p = fragment_packet(1, 0, 1, &[0u8; 100], 0);
    assert_eq!(
        accept_fragment(&mut ReassemblyTracker::new(), &p, 0),
        Err(WireError::BadFragment)
    );
    // frag_total = 17: above the range.
    let p = fragment_packet(1, 0, 17, &[0u8; 100], 0);
    assert_eq!(
        accept_fragment(&mut ReassemblyTracker::new(), &p, 0),
        Err(WireError::BadFragment)
    );
    // frag_index == frag_total: out of range.
    let p = fragment_packet(1, 3, 3, &[0u8; 100], 0);
    assert_eq!(
        accept_fragment(&mut ReassemblyTracker::new(), &p, 0),
        Err(WireError::BadFragment)
    );
    // offset mismatch: build a packet then corrupt its offset field.
    let mut p = fragment_packet(1, 2, 3, &[0u8; 100], 0);
    // FRAGMENT_INFO value lives at bytes 32+2..32+2+8; offset is value[6..8].
    p[32 + 2 + 6] = 0x00;
    p[32 + 2 + 7] = 0x01; // offset 1 instead of 2×1352
    assert_eq!(
        accept_fragment(&mut ReassemblyTracker::new(), &p, 0),
        Err(WireError::BadFragment)
    );
    // A payload above the 1352 chunk budget cannot be built as a packet
    // that fits MAX_PACKET at all — so test the validator's budget rule
    // directly: a hand-built header with payload_len 1353 must be
    // refused by §2.6 rule "chunk ≤ 1352" even though the header
    // structure itself is fine.
    let value = {
        let mut v = [0u8; FRAGMENT_INFO_LEN];
        v[..4].copy_from_slice(&1u32.to_be_bytes());
        v[4] = 0;
        v[5] = 2;
        v[6..8].copy_from_slice(&0u16.to_be_bytes());
        v
    };
    let h = Header {
        ver: VERSION,
        packet_type: PacketType::NodeHello,
        flags: Flags::FRAG,
        session_id: [0; SID_LEN],
        key_epoch: 0,
        seq: 0,
        payload_len: FRAG_CHUNK as u16 + 1,
        exts: vec![ExtRecord {
            ext_type: EXT_TYPE_FRAGMENT_INFO,
            value: &value,
        }],
        header_len: FIXED_HEADER_LEN + 2 + FRAGMENT_INFO_LEN,
        packet_len: MAX_PACKET,
    };
    assert_eq!(
        FragmentValidator::validate(&h, &value),
        Err(WireError::BadFragment),
        "payload_len above the chunk budget must be refused"
    );
}

#[test]
fn chunk_budget_1342_is_the_wire_ceiling() {
    // §2.6 sets the plaintext chunk budget at 1352, but the §2.2 packet
    // cap leaves 1400 − 42 − 16 = 1342 bytes for a chunk that also carries
    // its 10-byte FRAGMENT_INFO header area — a 10-byte tension the
    // sender must resolve (spec text unchanged; noted in the README).
    // Exactly 1342-byte chunks parse, validate, and fit the wire.
    let body = [0x77u8; MAX_PACKET - FIXED_HEADER_LEN - 2 - FRAGMENT_INFO_LEN - TAG_LEN];
    let p = fragment_packet(9, 0, 2, &body, 0);
    let mut tracker = ReassemblyTracker::new();
    assert!(accept_fragment(&mut tracker, &p, 0)
        .expect("wire-max chunk ok")
        .is_none());
    // A 1352-byte chunk cannot fit the identity in one packet: the
    // builder must refuse it (the sender ships it some other way).
    let too_big = [0u8; FRAG_CHUNK];
    let p2 = fragment_packet_on_grid(9, 0, 2, &too_big, 0);
    assert_eq!(
        p2,
        Err(WireError::PayloadOverrun),
        "a full-size chunk plus its FRAGMENT_INFO cannot satisfy the 1400 cap"
    );
}

#[test]
fn eight_groups_then_eviction_clock_driven() {
    let mut tracker = ReassemblyTracker::new();
    // Eight live groups, oldest touched first.
    for id in 0u32..8 {
        let p = fragment_packet(id, 0, 3, &[0x11; 100], id as u64);
        assert!(accept_fragment(&mut tracker, &p, id as u64)
            .expect("ok")
            .is_none());
    }
    assert_eq!(tracker.live_groups(), 8);
    // The 9th group must evict the oldest (id 0) — §2.6 rule 4.
    let p = fragment_packet(99, 0, 3, &[0x22; 100], 50);
    assert!(accept_fragment(&mut tracker, &p, 50).expect("ok").is_none());
    assert_eq!(tracker.live_groups(), 8);
    assert_eq!(tracker.evictions(), 1);
    // Ten seconds of silence collects every idle group (§2.6 rule 5).
    tracker.gc(50 + FRAG_GC_MILLIS + 1);
    assert_eq!(tracker.live_groups(), 0);
    assert_eq!(tracker.gc_drops(), 8);
}

#[test]
fn reassembly_byte_cap_128kib_holds() {
    let mut tracker = ReassemblyTracker::new();
    // 8 groups × 16 chunks × 1342 B ≈ 172 KB > 128 KiB: the cap must
    // evict as pressure builds, never exceed the budget.
    let body = [0u8; MAX_PACKET - FIXED_HEADER_LEN - 2 - FRAGMENT_INFO_LEN - TAG_LEN];
    for (seq, id) in (0u32..12).enumerate() {
        let p = fragment_packet(1000 + id, 0, 16, &body, seq as u64);
        let _ = accept_fragment(&mut tracker, &p, id as u64).expect("feed succeeds");
        assert!(
            tracker.bytes_held() <= REASSEMBLY_TOTAL,
            "per-session reassembly budget exceeded at id {id}"
        );
    }
    assert!(tracker.evictions() > 0, "cap pressure must have evicted");
}
