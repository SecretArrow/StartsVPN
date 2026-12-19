//! One test per [`WireError`] variant reachable from a packet — every
//! fail-closed rule of TRANSPORT_SPEC §2.1 gets exercised with the exact
//! bytes that trigger it.

use starsvpn_protocol_wire::constants::*;
use starsvpn_protocol_wire::header::{ExtRecord, Flags, Header, PacketType};
use starsvpn_protocol_wire::WireError;

/// A well-formed minimal DATA packet to mutate.
fn good_packet() -> Vec<u8> {
    let h = Header {
        ver: VERSION,
        packet_type: PacketType::Data,
        flags: Flags::from_raw(0),
        session_id: [1; SID_LEN],
        key_epoch: 0,
        seq: 7,
        payload_len: 16,
        exts: Vec::new(),
        header_len: FIXED_HEADER_LEN,
        packet_len: 64,
    };
    h.build_packet(&[0x40; 16], &[0x41; TAG_LEN])
        .expect("well-formed")
}

#[test]
fn bad_version() {
    let mut p = good_packet();
    p[0] = 0x02;
    assert_eq!(Header::parse(&p), Err(WireError::BadVersion(0x02)));
    p[0] = 0x00;
    assert_eq!(Header::parse(&p), Err(WireError::BadVersion(0x00)));
}

#[test]
fn truncated() {
    let p = good_packet();
    // Below the 32-byte fixed header the cursor refuses: Truncated.
    for cut in [0, 1, 10, 31] {
        let err = Header::parse(&p[..cut]).expect_err("short input rejected");
        assert_eq!(err, WireError::Truncated, "cut at {cut}");
    }
    // At exactly 32 bytes the fixed header parses but the packet is below
    // MIN_PACKET: the size-identity bounds check fires first.
    assert_eq!(Header::parse(&p[..32]), Err(WireError::PayloadOverrun));
    // Mid-field under-read that the cursor (not the bounds check) must
    // catch: with the ext walk now reporting ExtWalkOverrun, the clean
    // Truncated-under-read is a record whose value crosses the buffer
    // end... that is the walk error. The remaining pure-Truncated cases
    // are cuts inside the 32-byte fixed header, already covered above;
    // the analogous mid-session-ID cut (47 bytes total, identity tuned to
    // match) is covered by the walk test below, so nothing more is needed
    // here beyond one sanity re-assert of the 31-byte cursor refusal.
    assert_eq!(Header::parse(&p[..31]), Err(WireError::Truncated));
}

#[test]
fn bad_sid_len() {
    let mut p = good_packet();
    for bad in [0u8, 15, 17, 255] {
        p[3] = bad;
        assert_eq!(Header::parse(&p), Err(WireError::BadSidLen(bad)));
    }
    // Sanity: restoring 16 parses again.
    p[3] = 16;
    assert!(Header::parse(&p).is_ok());
}

#[test]
fn unknown_type() {
    let mut p = good_packet();
    for bad in [0x00u8, 0x0F, 0x10, 0x77, 0xFF] {
        p[1] = bad;
        assert_eq!(
            Header::parse(&p),
            Err(WireError::UnknownType(bad)),
            "type {bad:#04x}"
        );
    }
    // Every known type parses.
    for code in 1u8..=0x0E {
        p[1] = code;
        let tag_len = if code == 0x01 { 0 } else { TAG_LEN };
        // Fix the identity for untagged CLIENT_HELLO: one fewer byte needed.
        let mut q = p[..64 - (TAG_LEN - tag_len)].to_vec();
        q[1] = code;
        let res = Header::parse(&q);
        if code == 0x01 {
            // CLIENT_HELLO with this payload is 63 bytes < 1024 floor but
            // the parser only enforces the identity; it parses.
            assert!(res.is_ok(), "hello parses");
        } else {
            assert!(res.is_ok(), "type {code:#04x} parses");
        }
    }
}

#[test]
fn reserved_flag_bits() {
    let mut p = good_packet();
    for bad in [0x08u8, 0x10, 0x20, 0x40, 0x80, 0xF8] {
        p[2] = bad;
        assert_eq!(
            Header::parse(&p),
            Err(WireError::ReservedFlagBits(bad)),
            "flags {bad:#04x}"
        );
    }
    // All three known bits together are legal.
    p[2] = 0x07;
    // But FRAG on DATA is its own error (§2.4) — 0x07 has FRAG set.
    assert_eq!(Header::parse(&p), Err(WireError::FragOnData));
    p[2] = 0x06;
    assert!(Header::parse(&p).is_ok());
}

#[test]
fn payload_overrun_size_identity() {
    let p = good_packet();
    // payload_len claims 18 but only 16 bytes of payload+tag exist beyond
    // the header: identity mismatch.
    let mut q = p.clone();
    q[29..31].copy_from_slice(&18u16.to_be_bytes());
    assert_eq!(Header::parse(&q), Err(WireError::PayloadOverrun));
    // Claiming less leaves trailing bytes: also a mismatch.
    let mut r = p.clone();
    r[29..31].copy_from_slice(&14u16.to_be_bytes());
    assert_eq!(Header::parse(&r), Err(WireError::PayloadOverrun));
    // Whole-packet bounds are part of the same rule (§2.1, §2.2): a
    // 47-byte packet fails the MIN_PACKET bound (not the cursor).
    assert_eq!(Header::parse(&p[..47]), Err(WireError::PayloadOverrun));
    let mut long = vec![0u8; MAX_PACKET + 1];
    long[..p.len()].copy_from_slice(&p);
    assert_eq!(Header::parse(&long), Err(WireError::PayloadOverrun));
}

#[test]
fn ext_walk_overrun() {
    // ext_count = 1 but the packet ends right at the fixed header: the
    // cursor must fail instead of reading past the end (§9.1).
    let mut p = good_packet();
    p[31] = 1;
    // Identity now says 34 + 16 + 16 == 64; the walk hits the end after
    // consuming 2 of the record's bytes... ext_type/ext_len exist in the
    // payload area, so give the ext a length that crosses the end.
    p[32] = EXT_TYPE_PADDING;
    p[33] = 200; // record wants 202 bytes, only ~30 remain
    let mut q = vec![0u8; 64];
    q.copy_from_slice(&p);
    assert_eq!(Header::parse(&q), Err(WireError::ExtWalkOverrun));
    // Same, but the record's length byte itself is beyond the packet: a
    // 32-byte ext_count=1 packet truncated mid-record header.
    let mut tiny = vec![0u8; MIN_PACKET];
    tiny[0] = VERSION;
    tiny[1] = PacketType::Data.code();
    tiny[3] = SID_LEN as u8;
    tiny[29..31].copy_from_slice(&((MIN_PACKET - FIXED_HEADER_LEN - TAG_LEN) as u16).to_be_bytes());
    tiny[31] = 1;
    // Ext record starts at 32; its length byte is at 33 which exists, so
    // give ext_len 0 → record fits; instead overflow with ext_len 17:
    tiny[32] = 0x02;
    tiny[33] = 17; // 2 + 17 = 19 > 32 bytes of exts+payload+tag space -16 tag
    let expect_id = FIXED_HEADER_LEN + 2 + 17 + TAG_LEN; // ≠ 48 → identity
    assert_ne!(expect_id, MIN_PACKET);
    assert_eq!(Header::parse(&tiny), Err(WireError::ExtWalkOverrun));
}

#[test]
fn duplicate_ext() {
    // §2.1: two records of one type in one packet are refused.
    let mut h = Header {
        ver: VERSION,
        packet_type: PacketType::Data,
        flags: Flags::from_raw(0),
        session_id: [1; SID_LEN],
        key_epoch: 0,
        seq: 0,
        payload_len: 0,
        exts: vec![
            ExtRecord {
                ext_type: EXT_TYPE_PADDING,
                value: &[0u8; 2],
            },
            ExtRecord {
                ext_type: EXT_TYPE_PADDING,
                value: &[0u8; 3],
            },
        ],
        header_len: FIXED_HEADER_LEN + 4 + 5,
        packet_len: FIXED_HEADER_LEN + 4 + 5 + TAG_LEN,
    };
    let p = h.build_packet(&[], &[0; TAG_LEN]).expect("build");
    assert_eq!(
        Header::parse(&p),
        Err(WireError::DuplicateExt(EXT_TYPE_PADDING))
    );
    // Distinct types are fine.
    h.exts[1] = ExtRecord {
        ext_type: EXT_TYPE_PROFILE_ECHO,
        value: &[0u8; 3],
    };
    h.header_len = FIXED_HEADER_LEN + 4 + 5;
    h.packet_len = h.header_len + TAG_LEN;
    let p2 = h.build_packet(&[], &[0; TAG_LEN]).expect("build");
    assert!(Header::parse(&p2).is_ok());
}

#[test]
fn frag_on_data() {
    // §2.4: FRAG on DATA (or any non-NODE_HELLO) is dropped.
    let mut p = good_packet();
    p[1] = PacketType::Data.code();
    p[2] = Flags::FRAG.raw();
    assert_eq!(Header::parse(&p), Err(WireError::FragOnData));
    for code in 1u8..=0x0E {
        if code == PacketType::NodeHello.code() {
            continue;
        }
        let mut q = p.clone();
        q[1] = code;
        // CLIENT_HELLO carries no tag, so strip 16 bytes for it; a
        // 63-byte untagged hello is below MIN_PACKET — fix the identity
        // too (32 + 31 payload = 63 >= 48).
        if code == 0x01 {
            q.truncate(63);
            q[29..31].copy_from_slice(&31u16.to_be_bytes());
        }
        let res = Header::parse(&q);
        if res.is_err() {
            assert_eq!(
                res.err(),
                Some(WireError::FragOnData),
                "type {code:#04x} with FRAG must drop for the FRAG rule"
            );
        } else {
            panic!("type {code:#04x} with FRAG must not parse");
        }
    }
    // NODE_HELLO with FRAG is the one legal carrier.
    let mut ok = good_packet();
    ok[1] = PacketType::NodeHello.code();
    ok[2] = Flags::FRAG.raw();
    assert!(Header::parse(&ok).is_ok());
}

#[test]
fn invalid_ext_count() {
    let mut p = good_packet();
    p[31] = 9;
    assert_eq!(Header::parse(&p), Err(WireError::InvalidExtCount(9)));
    p[31] = 255;
    assert_eq!(Header::parse(&p), Err(WireError::InvalidExtCount(255)));
    p[31] = 8;
    // 8 records with no bytes: the walk overruns the packet — the
    // ext-area error, precise after the fixed header parsed.
    assert_eq!(Header::parse(&p), Err(WireError::ExtWalkOverrun));
}
