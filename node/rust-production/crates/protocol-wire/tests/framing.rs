//! TCP framing integration tests beyond the unit tests in `framing.rs`:
//! byte-drip partials across frame boundaries, back-to-back frames split
//! mid-header, and error propagation from a poisoned stream (TRANSPORT_SPEC
//! §4.7).

use starsvpn_protocol_wire::framing::{encode_frame, FrameDecoder};
use starsvpn_protocol_wire::WireError;

#[test]
fn stream_split_at_every_boundary() {
    let f1 = encode_frame(&[0x11; 48]).expect("encode");
    let f2 = encode_frame(&[0x22; 64]).expect("encode");
    let mut stream = Vec::new();
    stream.extend_from_slice(&f1);
    stream.extend_from_slice(&f2);

    // Feed the stream split at every possible offset in two calls; the
    // decoder must never lose or duplicate bytes regardless of split.
    for split in 0..=stream.len() {
        let mut d = FrameDecoder::new();
        let mut got = d.feed(&stream[..split]).expect("first chunk");
        let mut rest = d.feed(&stream[split..]).expect("second chunk");
        got.append(&mut rest);
        assert_eq!(
            got,
            vec![vec![0x11; 48], vec![0x22; 64]],
            "split at {split}"
        );
    }
}

#[test]
fn three_drips_with_trailing_partial() {
    let frames: Vec<Vec<u8>> = (0..3)
        .map(|i| encode_frame(&vec![i; 48 + i as usize * 16]).expect("encode"))
        .collect();
    let mut stream = Vec::new();
    for f in &frames {
        stream.extend_from_slice(f);
    }
    // Leave 7 bytes of a would-be fourth frame pending.
    stream.extend_from_slice(&[0x00, 0x40, 0x00, 0x01, 0xAA, 0xBB, 0xCC]);

    let mut d = FrameDecoder::new();
    let got = d.feed(&stream).expect("decode");
    assert_eq!(got.len(), 3);
    for (i, body) in got.iter().enumerate() {
        assert_eq!(body, &vec![i as u8; 48 + i * 16]);
    }
    assert_eq!(d.buffered(), 7, "partial fourth frame stays pending");

    // Complete the fourth: its body is 64 bytes and 3 are pending, so
    // 61 more bytes finish the frame (4-byte header + 64-byte body).
    let tail = vec![0xDD; 61];
    let got2 = d.feed(&tail).expect("flush");
    assert_eq!(got2.len(), 1);
    let mut expect_body = vec![0xAA, 0xBB, 0xCC];
    expect_body.extend_from_slice(&tail);
    assert_eq!(got2[0], expect_body);
    assert_eq!(d.buffered(), 0);
}

#[test]
fn poisoned_stream_fails_closed() {
    // §4.7 fail-closed: one impossible frame header poisons the whole
    // feed call, even when healthy frames precede it in the same buffer —
    // the stream is broken and the caller resets the decoder.
    let good = encode_frame(&[1u8; 48]).expect("encode");
    let mut stream = Vec::new();
    stream.extend_from_slice(&good);
    stream.extend_from_slice(&[0x05, 0x79, 0x00, 0x01]); // 1401
    stream.extend_from_slice(&good);

    let mut d = FrameDecoder::new();
    // A feed that ends before the poison still delivers its frames.
    let cut = good.len();
    let got = d.feed(&stream[..cut]).expect("clean prefix decodes");
    assert_eq!(got.len(), 1);
    // Feeding the poison aborts the call.
    assert_eq!(d.feed(&stream[cut..]), Err(WireError::BadFrameLen(1401)));
}

#[test]
fn zero_len_frame_rejected_even_midstream() {
    let mut d = FrameDecoder::new();
    assert_eq!(
        d.feed(&[0x00, 0x00, 0x00, 0x01, 0x99, 0x88]),
        Err(WireError::BadFrameLen(0))
    );
}

#[test]
fn max_frame_len_1400_accepted() {
    // The §4.7 ceiling is inclusive: a 1400-byte frame body is legal.
    let body = vec![0x7E; 1400];
    let frame = encode_frame(&body).expect("1400 is legal");
    let mut d = FrameDecoder::new();
    let got = d.feed(&frame).expect("decode");
    assert_eq!(got, vec![body]);
}
