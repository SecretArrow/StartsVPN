//! Replay-window semantics beyond the corpus (TRANSPORT_SPEC §3.5):
//! window edges, duplicates, gaps, slide behavior preserving rejections,
//! near-`u64::MAX` arithmetic, and first-packet anchoring.

use starsvpn_protocol_wire::replay::{ReplayVerdict, ReplayWindow};

#[test]
fn empty_window_accepts_first_packet_at_any_seq() {
    let mut w = ReplayWindow::new();
    assert_eq!(w.admit(0), ReplayVerdict::AcceptSlide);
    assert_eq!(w.admit(1), ReplayVerdict::AcceptSlide);
    let mut w2 = ReplayWindow::new();
    // Handshake resumption: first packet of an epoch need not be seq 0.
    assert_eq!(w2.admit(5000), ReplayVerdict::AcceptSlide);
    assert_eq!(w2.highest(), Some(5000));
}

#[test]
fn in_order_stream_all_slide() {
    let mut w = ReplayWindow::new();
    for seq in 0..5000u64 {
        assert_eq!(w.admit(seq), ReplayVerdict::AcceptSlide, "seq {seq}");
    }
    assert_eq!(w.highest(), Some(4999));
}

#[test]
fn right_edge_duplicate_rejected() {
    let mut w = ReplayWindow::from_state(5000, &[5000]);
    assert_eq!(w.admit(5000), ReplayVerdict::RejectReplay);
    // Also for a window built by feeding.
    let mut w2 = ReplayWindow::new();
    w2.admit(100);
    assert_eq!(w2.admit(100), ReplayVerdict::RejectReplay);
    assert_eq!(w2.admit(100), ReplayVerdict::RejectReplay);
}

#[test]
fn left_edge_boundary_is_exactly_1023_back() {
    let mut w = ReplayWindow::from_state(5000, &[]);
    assert_eq!(w.admit(3977), ReplayVerdict::AcceptMark); // highest-1023
    let mut w2 = ReplayWindow::from_state(5000, &[]);
    assert_eq!(w2.admit(3976), ReplayVerdict::RejectStale); // highest-1024
    let mut w3 = ReplayWindow::from_state(5000, &[]);
    assert_eq!(w3.admit(0), ReplayVerdict::RejectStale);
}

#[test]
fn gaps_fill_once_then_replay() {
    let mut w = ReplayWindow::from_state(100, &[]);
    // Gap fill inside the window: accept, then duplicate: replay.
    assert_eq!(w.admit(95), ReplayVerdict::AcceptMark);
    assert_eq!(w.admit(95), ReplayVerdict::RejectReplay);
    assert_eq!(w.admit(100), ReplayVerdict::RejectReplay); // was marked at slide
                                                           // Still-unseen gaps accept.
    assert_eq!(w.admit(97), ReplayVerdict::AcceptMark);
    assert_eq!(w.admit(97), ReplayVerdict::RejectReplay);
}

#[test]
fn slide_preserves_and_expires_rejections() {
    // Vector r10's scenario: after sliding, a stale stays stale.
    let mut w = ReplayWindow::from_state(6000, &[4975]);
    assert_eq!(w.admit(4975), ReplayVerdict::RejectStale);
    // Slide far: everything old falls out; a new duplicate of the highest
    // is still caught.
    assert_eq!(w.admit(7000), ReplayVerdict::AcceptSlide);
    assert_eq!(w.admit(7000), ReplayVerdict::RejectReplay);
    // 7000-1023 = 5977 is the new left edge; 5976 is stale.
    assert_eq!(w.admit(5977), ReplayVerdict::AcceptMark);
    let mut w2 = ReplayWindow::from_state(7000, &[]);
    assert_eq!(w2.admit(5976), ReplayVerdict::RejectStale);
}

#[test]
fn slide_clears_skipped_bits() {
    // from_state marks the anchor (highest was received by §3.5
    // definition), so an immediate duplicate of it is a replay.
    let mut w = ReplayWindow::from_state(100, &[99]);
    assert_eq!(w.admit(100), ReplayVerdict::RejectReplay);
    assert_eq!(w.admit(150), ReplayVerdict::AcceptSlide);
    // 99 and 100 keep their evidence (distances 51 and 50 from 150);
    // 101..149 were skipped by the slide and stay fresh; 150 is marked.
    assert!(w.is_seen(99));
    assert!(w.is_seen(100));
    assert!(!w.is_seen(149));
    assert!(!w.is_seen(101));
    assert!(w.is_seen(150));
}

#[test]
fn slide_clears_skipped_bits_exact() {
    // The anchor is marked (it was received), a duplicate replays.
    let mut w = ReplayWindow::from_state(100, &[]);
    assert_eq!(w.admit(100), ReplayVerdict::RejectReplay);

    // Slide 1500 forward: the whole old window falls out (jump ≥ 1024),
    // and every skipped value in the new window is fresh.
    assert_eq!(w.admit(1600), ReplayVerdict::AcceptSlide);
    assert_eq!(w.admit(577), ReplayVerdict::AcceptMark); // 1600-1023
    assert_eq!(w.admit(1600), ReplayVerdict::RejectReplay); // highest marked on slide
    assert_eq!(w.admit(576), ReplayVerdict::RejectStale); // 1600-1024

    // A moderate jump preserves evidence that stays in-window.
    let mut w2 = ReplayWindow::from_state(1000, &[998]);
    assert_eq!(w2.admit(2000), ReplayVerdict::AcceptSlide);
    // 998: distance 1002 < 1024 → still in window and still marked.
    assert_eq!(w2.admit(998), ReplayVerdict::RejectReplay);
    // 1000 (old anchor): distance 1000 < 1024 → in window, still marked.
    assert_eq!(w2.admit(1000), ReplayVerdict::RejectReplay);
    // 999 was skipped by the slide: fresh.
    assert_eq!(w2.admit(999), ReplayVerdict::AcceptMark);
    // 976 (2000-1024): left of the window, stale.
    assert_eq!(w2.admit(976), ReplayVerdict::RejectStale);
}

#[test]
fn near_u64_max_wrap_safe() {
    let mut w = ReplayWindow::new();
    // Anchor near the top of u64 and run the full edge ladder: all
    // arithmetic must be wrapping/checked, never overflow-panicking.
    assert_eq!(w.admit(u64::MAX - 10), ReplayVerdict::AcceptSlide);
    assert_eq!(w.admit(u64::MAX), ReplayVerdict::AcceptSlide);
    assert_eq!(w.admit(u64::MAX - 1023), ReplayVerdict::AcceptMark);
    assert_eq!(w.admit(u64::MAX - 1023), ReplayVerdict::RejectReplay);
    assert_eq!(w.admit(u64::MAX - 1024), ReplayVerdict::RejectStale);
    assert_eq!(w.admit(u64::MAX), ReplayVerdict::RejectReplay);
    assert_eq!(w.admit(0), ReplayVerdict::RejectStale); // far "below"
                                                        // seen() stays coherent at the very top.
    assert!(w.is_seen(u64::MAX));
    assert!(w.is_seen(u64::MAX - 1023));
    assert!(!w.is_seen(u64::MAX - 1024));
}

#[test]
fn classification_is_side_effect_free() {
    // classify() never mutates: a probe cannot prime or clear bits.
    let mut w = ReplayWindow::from_state(1000, &[]);
    assert_eq!(w.classify(999), ReplayVerdict::AcceptMark);
    assert_eq!(w.classify(999), ReplayVerdict::AcceptMark); // still fresh
    assert_eq!(w.admit(999), ReplayVerdict::AcceptMark);
    assert_eq!(w.classify(999), ReplayVerdict::RejectReplay);
    assert_eq!(w.admit(999), ReplayVerdict::RejectReplay);
}

#[test]
fn verdict_strings_match_corpus_vocabulary() {
    assert_eq!(ReplayVerdict::AcceptSlide.as_str(), "accept_slide");
    assert_eq!(ReplayVerdict::AcceptMark.as_str(), "accept_mark");
    assert_eq!(ReplayVerdict::RejectReplay.as_str(), "reject_replay");
    assert_eq!(ReplayVerdict::RejectStale.as_str(), "reject_stale");
    assert!(ReplayVerdict::AcceptSlide.is_accept());
    assert!(ReplayVerdict::AcceptMark.is_accept());
    assert!(!ReplayVerdict::RejectReplay.is_accept());
    assert!(!ReplayVerdict::RejectStale.is_accept());
}
