//! Header parse/encode round trips (TRANSPORT_SPEC §2.1, §1.4 canonical
//! serialization): every field survives, byte-identical; boundaries at 47 /
//! 48 / 1400 / 1401 bytes; zero and maximum payloads.

use starsvpn_protocol_wire::constants::*;
use starsvpn_protocol_wire::header::{ExtRecord, Flags, Header, PacketType};

/// A plain 64-byte DATA packet (32 header + 16 payload + 16 tag) for
/// byte-level mutation tests.
fn base_packet_bytes() -> Vec<u8> {
    let mut h = base_header();
    h.payload_len = 16;
    h.packet_len = FIXED_HEADER_LEN + 16 + TAG_LEN;
    h.build_packet(&[0x40; 16], &[0x41; TAG_LEN])
        .expect("well-formed")
}

fn base_header() -> Header<'static> {
    Header {
        ver: VERSION,
        packet_type: PacketType::Data,
        flags: Flags::from_raw(0),
        session_id: [0x42; SID_LEN],
        key_epoch: 0,
        seq: 0,
        payload_len: 0,
        exts: Vec::new(),
        header_len: FIXED_HEADER_LEN,
        packet_len: MIN_PACKET,
    }
}

#[test]
fn roundtrip_every_field() {
    let mut h = base_header();
    h.packet_type = PacketType::RekeyAck;
    h.flags = Flags::REKEY.union(Flags::PATH);
    h.session_id = [0xAB; SID_LEN];
    h.key_epoch = 255;
    h.seq = u64::MAX - 1;
    // Ext area is 5 + 10 + 4 = 19 bytes, so the largest payload that
    // still fits MAX_PACKET is 1400 - 32 - 19 - 16 = 1333.
    h.payload_len = 1333;
    h.exts = vec![
        ExtRecord {
            ext_type: EXT_TYPE_PADDING,
            value: &[0u8; 3],
        },
        ExtRecord {
            ext_type: EXT_TYPE_FRAGMENT_INFO,
            value: &[1, 2, 3, 4, 5, 6, 7, 8],
        },
        ExtRecord {
            ext_type: EXT_TYPE_SUPPORTED_VERSIONS,
            value: &[1, 2],
        },
    ];
    h.header_len = FIXED_HEADER_LEN + 2 * 3 + 13;
    h.packet_len = MAX_PACKET;
    let packet = h
        .build_packet(&[0x77; 1333], &[0x99; TAG_LEN])
        .expect("build");
    assert_eq!(packet.len(), MAX_PACKET);
    let back = Header::parse(&packet).expect("round trip");
    assert_eq!(back.ver, VERSION);
    assert_eq!(back.packet_type, PacketType::RekeyAck);
    assert_eq!(back.flags, Flags::from_raw(0x06));
    assert_eq!(back.session_id, [0xAB; SID_LEN]);
    assert_eq!(back.key_epoch, 255);
    assert_eq!(back.seq, u64::MAX - 1);
    assert_eq!(back.payload_len, 1333);
    assert_eq!(back.exts.len(), 3);
    assert_eq!(back.exts[1].value, &[1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(back.header_len, h.header_len);
    assert_eq!(back.packet_len, MAX_PACKET);
    // Byte-exact re-encode of the walked header area.
    assert_eq!(&packet[..back.header_len], &h.encode().expect("encode")[..]);
}

#[test]
fn roundtrip_all_types_and_zero_payload() {
    for code in 1u8..=0x0E {
        let t = PacketType::try_from(code).expect("known type");
        // CLIENT_HELLO cannot be 32 bytes: MIN_PACKET applies to it too,
        // so the hello gets a 16-byte payload (48 total); every tagged
        // type with an empty payload is exactly 48.
        let hello = t == PacketType::ClientHello;
        let payload_len = if hello { 16 } else { 0 };
        let h = Header {
            packet_type: t,
            payload_len,
            header_len: FIXED_HEADER_LEN,
            packet_len: FIXED_HEADER_LEN + payload_len as usize + t.tag_len(),
            session_id: [code; SID_LEN],
            key_epoch: code,
            seq: code as u64,
            ..base_header()
        };
        let tag = vec![0xEE; t.tag_len()];
        let packet = h
            .build_packet(&vec![0xEE; payload_len as usize], &tag)
            .expect("build");
        let back = Header::parse(&packet).expect("round trip");
        assert_eq!(back.packet_type, t);
        assert_eq!(back.seq, code as u64);
        assert_eq!(back.key_epoch, code);
        assert_eq!(back.payload_len, payload_len);
        assert_eq!(back.packet_len, packet.len());
        // Every type here is exactly 48 bytes on the wire.
        assert_eq!(packet.len(), MIN_PACKET);
    }
}

#[test]
fn boundary_47_48() {
    // 48 bytes with empty payload: the MIN_PACKET floor, parses.
    let h = base_header();
    let packet = h.build_packet(&[], &[0; TAG_LEN]).expect("build");
    assert_eq!(packet.len(), MIN_PACKET);
    assert!(Header::parse(&packet).is_ok());
    // 47 bytes: below MIN_PACKET, the size identity can never hold —
    // rejected up front (the cursor only reports Truncated below 32).
    let short = &packet[..47];
    assert_eq!(Header::parse(short), Err(WireError::PayloadOverrun));
    // A 47-byte buffer claiming a 1-byte payload would satisfy no identity.
    let mut bogus = packet.clone();
    bogus[29..31].copy_from_slice(&1u16.to_be_bytes());
    assert_eq!(Header::parse(&bogus), Err(WireError::PayloadOverrun));
}

#[test]
fn boundary_1400_1401() {
    // 1400: exactly MAX_PACKET with the largest payload_len (1352).
    let mut h = base_header();
    h.seq = 987_654_321;
    // No extensions: the largest payload that fits is
    // 1400 - 32 - 16 = 1352 (vector v04's exact shape).
    h.payload_len = 1352;
    h.packet_len = MAX_PACKET;
    let packet = h
        .build_packet(&[0x11; 1352], &[0x22; TAG_LEN])
        .expect("build");
    assert_eq!(packet.len(), MAX_PACKET);
    let back = Header::parse(&packet).expect("parse");
    assert_eq!(back.payload_len, 1352);
    assert_eq!(back.seq, 987_654_321);
    // 1401: one byte past the ceiling, rejected (TRANSPORT_SPEC §2.2).
    let mut long = packet.clone();
    long.push(0);
    assert_eq!(Header::parse(&long), Err(WireError::PayloadOverrun));
}

use starsvpn_protocol_wire::WireError;

#[test]
fn client_hello_has_no_tag() {
    // §2.5: CLIENT_HELLO travels without an AEAD tag; the parser must
    // accept exactly identity-sized hellos and the builder must refuse a
    // tag on them.
    let mut h = base_header();
    h.packet_type = PacketType::ClientHello;
    h.payload_len = 16;
    h.packet_len = FIXED_HEADER_LEN + 16;
    let packet = h.build_packet(&[0x55; 16], &[]).expect("build");
    assert_eq!(packet.len(), FIXED_HEADER_LEN + 16);
    assert!(Header::parse(&packet).is_ok());
    assert!(h.build_packet(&[0x55; 16], &[0; TAG_LEN]).is_err());
    // And a tagged type refusing an absent tag.
    let mut d = base_header();
    d.packet_type = PacketType::Data;
    d.payload_len = 16;
    d.packet_len = FIXED_HEADER_LEN + 16 + TAG_LEN;
    assert!(d.build_packet(&[0x55; 16], &[]).is_err());
}

#[test]
fn extensions_shape_header_len() {
    // Each record contributes 2 + ext_len bytes (§2.1, u8 ext_len).
    let mut h = base_header();
    h.packet_type = PacketType::NodeHello;
    h.flags = Flags::FRAG;
    h.exts = vec![ExtRecord {
        ext_type: EXT_TYPE_FRAGMENT_INFO,
        value: &[0u8; 8],
    }];
    h.payload_len = 8;
    h.header_len = FIXED_HEADER_LEN + 2 + 8;
    h.packet_len = h.header_len + 8 + TAG_LEN;
    let packet = h.build_packet(&[0x33; 8], &[0x44; TAG_LEN]).expect("build");
    let back = Header::parse(&packet).expect("parse");
    assert_eq!(back.header_len, FIXED_HEADER_LEN + 10);
    assert_eq!(back.exts[0].ext_type, EXT_TYPE_FRAGMENT_INFO);
    assert_eq!(back.exts[0].value.len(), 8);
}

#[test]
fn eight_extensions_parse_nine_fail() {
    // ext_count 0..=8 is the §2.1 range.
    let backing: Vec<[u8; 1]> = (1u8..=8).map(|i| [i]).collect();
    for count in 0usize..=8 {
        let mut h = base_header();
        h.exts = backing
            .iter()
            .take(count)
            .map(|v| ExtRecord {
                ext_type: v[0],
                value: v,
            })
            .collect();
        h.payload_len = 0;
        h.header_len = FIXED_HEADER_LEN + count * 3;
        h.packet_len = h.header_len + TAG_LEN;
        let packet = h.build_packet(&[], &[0; TAG_LEN]).expect("build");
        let back = Header::parse(&packet).expect("count is legal");
        assert_eq!(back.exts.len(), count);
    }
    // Nine records: the encoder refuses to build one (it validates the
    // same rule), so hand-write a legal-size packet with ext_count = 9 in
    // the header byte and confirm the parser rejects before the walk.
    let packet = base_packet_bytes();
    let mut p9 = packet.clone();
    p9[31] = 9;
    assert_eq!(Header::parse(&p9), Err(WireError::InvalidExtCount(9)));
}

#[test]
fn unknown_ext_types_are_skipped_not_rejected() {
    // §2.1: only duplicate types are refused; unknown types ride along.
    let mut h = base_header();
    h.exts = vec![
        ExtRecord {
            ext_type: 0xA7,
            value: &[9, 9, 9],
        },
        ExtRecord {
            ext_type: 0x05,
            value: &[1, 2],
        },
    ];
    h.payload_len = 4;
    h.header_len = FIXED_HEADER_LEN + 5 + 4;
    h.packet_len = h.header_len + 4 + TAG_LEN;
    let packet = h.build_packet(&[0x66; 4], &[0; TAG_LEN]).expect("build");
    let back = Header::parse(&packet).expect("unknown ext accepted");
    assert_eq!(back.exts.len(), 2);
    assert_eq!(back.exts[0].ext_type, 0xA7);
}
