//! Replay protection: the 1024-entry sliding window (TRANSPORT_SPEC §3.5).
//!
//! Pure membership arithmetic over a 1024-bit bitmap plus the highest
//! received `seq`. No counters that could overflow: all comparisons are
//! done with explicit `checked_*`/`wrapping_*` u64 arithmetic so the window
//! behaves identically near `u64::MAX` (see vector r09).
//!
//! Verdict vocabulary (matches the shared vector corpus):
//! - `seq > highest`            → accept + slide (skipped values become stale)
//! - `highest − 1023 ≤ seq ≤ highest` and bit clear → accept + mark
//! - same range, bit set        → reject as replay
//! - `seq ≤ highest − 1024`    → reject as stale (too old)

use crate::constants::REPLAY_WINDOW;

/// Verdict of one membership check, before any state change (TRANSPORT_SPEC
/// §3.5). The names are the ones the vector corpus uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayVerdict {
    /// `seq` is above `highest`: the window must advance, all skipped
    /// values' bits are cleared, then `seq` is marked.
    AcceptSlide,
    /// `seq` is inside the window and unseen: accept and set its bit.
    AcceptMark,
    /// `seq` is inside the window but already seen: replay (TRANSPORT_SPEC
    /// error code `REPLAY_DETECTED`, §2.8).
    RejectReplay,
    /// `seq` is at or left of `highest − 1024`: too old (TRANSPORT_SPEC §3.5).
    RejectStale,
}

impl ReplayVerdict {
    /// Whether this verdict admits the packet.
    pub const fn is_accept(self) -> bool {
        matches!(self, ReplayVerdict::AcceptSlide | ReplayVerdict::AcceptMark)
    }

    /// Corpus spelling of the verdict.
    pub const fn as_str(self) -> &'static str {
        match self {
            ReplayVerdict::AcceptSlide => "accept_slide",
            ReplayVerdict::AcceptMark => "accept_mark",
            ReplayVerdict::RejectReplay => "reject_replay",
            ReplayVerdict::RejectStale => "reject_stale",
        }
    }
}

/// The per-direction, per-epoch sliding window (TRANSPORT_SPEC §3.5).
///
/// Layout: 1024 bits = 16 lanes × 64 bits, stored as `[u64; 16]` with a
/// hand-rolled bitmap (no external bitvec). Bit for `seq == highest` is
/// lane `highest / 64`, bit `highest % 64`. A lane u64 keeps the shift
/// amounts in `0..64` with masks, so nothing can panic.
///
/// An empty window accepts the first packet of an epoch at any `seq`
/// (handshake resumption must not require seq 0); after that, standard
/// §3.5 semantics apply, u64-wrap-safe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplayWindow {
    /// 1024-bit seen bitmap, one bit per sequence number.
    bitmap: [u64; REPLAY_WINDOW / 64],
    /// Highest sequence number admitted so far; `None` until the first
    /// packet of this epoch arrives (the window then anchors there).
    highest: Option<u64>,
}

impl Default for ReplayWindow {
    fn default() -> Self {
        ReplayWindow::new()
    }
}

impl ReplayWindow {
    /// A fresh, empty window: nothing seen, no anchor yet.
    pub fn new() -> ReplayWindow {
        ReplayWindow {
            bitmap: [0u64; REPLAY_WINDOW / 64],
            highest: None,
        }
    }

    /// Highest admitted sequence, if any.
    pub fn highest(&self) -> Option<u64> {
        self.highest
    }

    /// Build a window already anchored at `highest` with `seen` marked.
    /// Provided for tests, vector replay, and state restoration; the
    /// sequence numbers must fit the window or they are ignored (they are
    /// stale by §3.5 anyway). The anchor itself is marked too: by
    /// definition of "highest-received seq" (§3.5) that value has
    /// arrived — a window whose right edge is unset would accept an
    /// immediate duplicate, which the corpus's r01 case forbids.
    pub fn from_state(highest: u64, seen: &[u64]) -> ReplayWindow {
        let mut w = ReplayWindow::new();
        w.highest = Some(highest);
        w.mark_seen(highest);
        for &s in seen {
            w.mark_seen(s);
        }
        w
    }

    /// Is `seq` marked seen? False for anything outside the window — those
    /// values cannot be checked, which is exactly the stale case.
    /// In-window means `highest − 1023 ≤ seq ≤ highest` (TRANSPORT_SPEC
    /// §3.5), i.e. wrapping distance in `[0, 1023]`.
    pub fn is_seen(&self, seq: u64) -> bool {
        match self.highest {
            None => false,
            Some(h) => {
                if seq > h {
                    return false;
                }
                let dist = h.wrapping_sub(seq);
                if dist >= REPLAY_WINDOW as u64 {
                    return false;
                }
                let lane = (dist / 64) as usize;
                let bit = (dist % 64) as u32;
                (self.bitmap[lane] >> bit) & 1 == 1
            }
        }
    }

    /// Set the bit for `seq` if it lies inside the window; no-op otherwise.
    fn mark_seen(&mut self, seq: u64) {
        if let Some(h) = self.highest {
            if seq <= h {
                let dist = h.wrapping_sub(seq);
                if dist < REPLAY_WINDOW as u64 {
                    let lane = (dist / 64) as usize;
                    let bit = (dist % 64) as u32;
                    self.bitmap[lane] |= 1u64 << bit;
                }
            }
        }
    }

    /// Classify `seq` without touching state (TRANSPORT_SPEC §3.5).
    pub fn classify(&self, seq: u64) -> ReplayVerdict {
        let highest = match self.highest {
            // Empty window: any first packet anchors the window here.
            None => return ReplayVerdict::AcceptSlide,
            Some(h) => h,
        };

        if seq == highest {
            // Right edge: accepted once (bit set on admission), replay after.
            return if self.is_seen(seq) {
                ReplayVerdict::RejectReplay
            } else {
                ReplayVerdict::AcceptMark
            };
        }

        // seq > highest (u64-order, no wraparound in an epoch; the window
        // anchors far below the 2^32 epoch packet limit, §4.3).
        if seq > highest {
            return ReplayVerdict::AcceptSlide;
        }

        // Below highest: in-window iff highest - 1023 <= seq <= highest - 1,
        // i.e. wrapping distance in [1, 1023].
        let dist = highest.wrapping_sub(seq);
        if dist >= REPLAY_WINDOW as u64 {
            // dist == 1024 would be exactly highest - 1024: stale per §3.5
            // ("seq ≤ highest − 1024: drop as too-old").
            ReplayVerdict::RejectStale
        } else if self.is_seen(seq) {
            ReplayVerdict::RejectReplay
        } else {
            ReplayVerdict::AcceptMark
        }
    }

    /// Slide the window so that `new_highest` becomes the new right edge.
    ///
    /// Every already-seen value whose distance to the new right edge is
    /// still in `[0, 1023]` keeps its bit (its evidence must survive);
    /// values the slide skipped get fresh, clear bits (TRANSPORT_SPEC §3.5:
    /// "advance the window, clear bits for skipped values"); values that
    /// fall out on the left vanish. Implemented as a lane-wise shift of
    /// the 1024-bit bitmap, so nothing is reallocated and no bit is
    /// recomputed from scratch.
    fn slide_to(&mut self, new_highest: u64) {
        let old_highest = self.highest.unwrap_or(new_highest);
        // Advance distance; a jump ≥ 1024 empties the window entirely,
        // and a zero jump (first packet anchoring the window) keeps the
        // bitmap untouched.
        let jump = new_highest.wrapping_sub(old_highest);
        if jump == 0 {
            self.highest = Some(new_highest);
            self.mark_seen(new_highest);
            return;
        }
        if jump >= REPLAY_WINDOW as u64 {
            self.bitmap = [0u64; REPLAY_WINDOW / 64];
            self.highest = Some(new_highest);
            self.mark_seen(new_highest);
            return;
        }
        // Shift the bitmap LEFT by `jump` bits in the 1024-bit distance
        // space: a value at distance d from the OLD highest sits at
        // distance d + jump from the NEW highest, and its evidence must
        // survive (§3.5 keeps already-seen in-window values rejected).
        // `jump` < 1024 here, so split it into whole lanes and a sub-64
        // bit remainder — `u64 << 64` would overflow.
        let lane_shift = (jump / 64) as usize;
        let bit_shift = (jump % 64) as u32;
        let mut shifted = [0u64; REPLAY_WINDOW / 64];
        for (dst, slot) in shifted.iter_mut().enumerate() {
            // Bits land in lane `dst` from source lane `dst - lane_shift`,
            // possibly straddling one lane boundary.
            let src = dst as isize - lane_shift as isize;
            if src < 0 {
                continue;
            }
            let src = src as usize;
            if bit_shift == 0 {
                *slot = self.bitmap[src];
            } else {
                *slot = self.bitmap[src] << bit_shift;
                if src > 0 {
                    *slot |= self.bitmap[src - 1] >> (64 - bit_shift);
                }
            }
        }
        self.bitmap = shifted;
        self.highest = Some(new_highest);
        self.mark_seen(new_highest);
    }

    /// Classify and, on accept, apply the state change: the full
    /// admission step of §3.5. Rejected sequences never touch state, so a
    /// rejected packet cannot evict evidence.
    pub fn admit(&mut self, seq: u64) -> ReplayVerdict {
        let verdict = self.classify(seq);
        match verdict {
            ReplayVerdict::AcceptSlide => {
                self.slide_to(seq);
            }
            ReplayVerdict::AcceptMark => {
                self.mark_seen(seq);
            }
            ReplayVerdict::RejectReplay | ReplayVerdict::RejectStale => {}
        }
        verdict
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_packet_anchors_anywhere() {
        let mut w = ReplayWindow::new();
        assert_eq!(w.admit(5_000), ReplayVerdict::AcceptSlide);
        assert_eq!(w.highest(), Some(5_000));
    }

    #[test]
    fn window_edges_per_spec() {
        let mut w = ReplayWindow::from_state(5000, &[]);
        // Oldest in-window: highest - 1023.
        assert_eq!(w.admit(3977), ReplayVerdict::AcceptMark);
        // highest - 1024: stale.
        let mut w2 = ReplayWindow::from_state(5000, &[]);
        assert_eq!(w2.admit(3976), ReplayVerdict::RejectStale);
    }

    #[test]
    fn slide_clears_skipped() {
        let mut w = ReplayWindow::from_state(100, &[99]);
        assert_eq!(w.admit(150), ReplayVerdict::AcceptSlide);
        // 99 slid out (distance 51 stays in-window) — check it is still
        // marked; 101..149 were skipped and must NOT be marked.
        assert!(w.is_seen(99));
        assert!(!w.is_seen(149));
        assert!(!w.is_seen(101));
        // 150 is now marked.
        assert!(w.is_seen(150));
    }

    #[test]
    fn near_u64_max_is_arithmetic() {
        let mut w = ReplayWindow::from_state(u64::MAX, &[u64::MAX - 1]);
        assert_eq!(w.admit(u64::MAX - 2), ReplayVerdict::AcceptMark);
        assert_eq!(w.admit(u64::MAX - 1), ReplayVerdict::RejectReplay);
        // The anchor is marked by from_state (highest was received by
        // definition), so the right edge is a replay.
        assert_eq!(w.admit(u64::MAX), ReplayVerdict::RejectReplay);
        assert!(w.is_seen(u64::MAX));
    }
}
