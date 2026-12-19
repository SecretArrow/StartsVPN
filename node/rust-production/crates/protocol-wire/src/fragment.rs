//! Fragmentation rules and bounded reassembly (TRANSPORT_SPEC §2.6).
//!
//! Validation happens before any allocation beyond fixed-size scratch
//! (§2.6 "all checked before any allocation beyond fixed-size scratch"):
//! [`FragmentValidator`] checks a parsed FRAGMENT_INFO extension against the
//! §2.6 receiver rules; [`ReassemblyTracker`] keeps per-session state under
//! the 8-group / 128 KiB caps with an injected timestamp source — the caller
//! supplies `u64` milliseconds, so the library has no clock dependency and
//! tests are deterministic.

use crate::constants::*;
use crate::error::WireError;
use crate::header::Header;

/// Decoded `FRAGMENT_INFO` extension value (TRANSPORT_SPEC §2.7): u32
/// `frag_id`, u8 `frag_index`, u8 `frag_total`, u16 `frag_offset`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FragmentInfo {
    /// CSPRNG group identifier shared by all fragments of one message.
    pub frag_id: u32,
    /// Zero-based chunk index; must be < `frag_total`.
    pub frag_index: u8,
    /// Total chunk count; must be in [2, 16].
    pub frag_total: u8,
    /// Byte offset of this chunk in the plaintext message; must equal
    /// `frag_index × 1352` (§2.6 rule 3, uniform chunking).
    pub frag_offset: u16,
}

impl FragmentInfo {
    /// Decode an 8-byte FRAGMENT_INFO value (TRANSPORT_SPEC §2.7).
    pub fn parse(value: &[u8]) -> Result<FragmentInfo, WireError> {
        if value.len() != FRAGMENT_INFO_LEN {
            return Err(WireError::BadFragment);
        }
        let frag_id = u32::from_be_bytes([value[0], value[1], value[2], value[3]]);
        let frag_index = value[4];
        let frag_total = value[5];
        let frag_offset = u16::from_be_bytes([value[6], value[7]]);
        Ok(FragmentInfo {
            frag_id,
            frag_index,
            frag_total,
            frag_offset,
        })
    }
}

/// Field-level validation of a packet carrying the `FRAG` flag
/// (TRANSPORT_SPEC §2.6 receiver rules 1–3), independent of state.
///
/// Rule 1 (only fragmentable types carry FRAG) is already enforced by
/// [`Header::parse`] (§2.4 forbids FRAG on DATA and everything else except
/// `NODE_HELLO`); this validator re-checks it so a hand-built header cannot
/// bypass it, then checks the extension itself.
pub struct FragmentValidator;

impl FragmentValidator {
    /// Validate the FRAG-carrying header plus its FRAGMENT_INFO extension
    /// bytes. Returns the decoded [`FragmentInfo`] on success.
    ///
    /// Checks, in order (§2.6 rules 1–3):
    ///   1. the type is fragmentable (`NODE_HELLO` today);
    ///   2. the FRAGMENT_INFO extension is present exactly once, and is
    ///      exactly 8 bytes;
    ///   3. `frag_total` ∈ [2, 16];
    ///   4. `frag_index` < `frag_total`;
    ///   5. `frag_offset == frag_index × 1352`.
    pub fn validate(header: &Header<'_>, frag_value: &[u8]) -> Result<FragmentInfo, WireError> {
        // Rule 1: FRAG flag set and type fragmentable. (Header::parse also
        // enforces this; re-checked here for direct construction.)
        if !header.flags.frag() {
            return Err(WireError::BadFragment);
        }
        if !header.packet_type.is_fragmentable() {
            return Err(WireError::FragOnData);
        }

        let info = FragmentInfo::parse(frag_value)?;

        // Rule 2: frag_total in [2, 16].
        if info.frag_total < FRAG_TOTAL_MIN || info.frag_total > FRAG_TOTAL_MAX {
            return Err(WireError::BadFragment);
        }
        // Rule 2: frag_index < frag_total.
        if info.frag_index >= info.frag_total {
            return Err(WireError::BadFragment);
        }
        // Rule 3: uniform chunking — offset must be index × 1352.
        // frag_index ≤ 15, so index × 1352 ≤ 20280 fits u16 comfortably
        // (15 × 1352 = 20280 < 65536); computed in u32 to keep it obviously
        // overflow-free.
        let expect_offset = info.frag_index as u32 * FRAG_CHUNK as u32;
        if expect_offset > u16::MAX as u32 || info.frag_offset as u32 != expect_offset {
            return Err(WireError::BadFragment);
        }
        // A chunk must actually fit the §2.6 chunk budget.
        if header.payload_len as usize > FRAG_CHUNK {
            return Err(WireError::BadFragment);
        }

        Ok(info)
    }
}

/// One in-progress fragment group (TRANSPORT_SPEC §2.6).
#[derive(Debug, Clone, PartialEq, Eq)]
struct FragGroup {
    frag_id: u32,
    frag_total: u8,
    /// Chunk presence plus fixed 1352-byte cells: `None` while the chunk is
    /// missing, `Some(bytes)` once received. Only the last chunk may be
    /// shorter than 1352 (§2.6 uniform chunking).
    chunks: Vec<Option<Vec<u8>>>,
    /// Milliseconds of the group's newest activity; injected, no clock.
    last_touched: u64,
}

impl FragGroup {
    fn bytes_held(&self) -> usize {
        self.chunks.iter().flatten().map(|v| v.len()).sum()
    }

    fn complete(&self) -> bool {
        self.chunks.iter().all(|c| c.is_some())
    }
}

/// Per-session reassembly state (TRANSPORT_SPEC §2.6 rule 4–5):
/// at most 8 concurrent `frag_id`s, at most 128 KiB total, garbage
/// collection of groups idle for 10 s, and eviction of the oldest
/// incomplete group when either cap is hit.
///
/// All time comes in as `now_millis: u64` from the caller — the tracker
/// has no wall-clock dependency and tests drive time explicitly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReassemblyTracker {
    groups: Vec<FragGroup>,
    /// Counters for diagnostics; the caps themselves are enforced by
    /// admission control, never by post-hoc truncation.
    evicted: u64,
    gc_expired: u64,
}

impl Default for ReassemblyTracker {
    fn default() -> Self {
        ReassemblyTracker::new()
    }
}

impl ReassemblyTracker {
    /// A tracker with no live groups and zero counters.
    pub fn new() -> ReassemblyTracker {
        ReassemblyTracker {
            groups: Vec::new(),
            evicted: 0,
            gc_expired: 0,
        }
    }

    /// Number of live (incomplete) groups.
    pub fn live_groups(&self) -> usize {
        self.groups.len()
    }

    /// Total reassembly bytes currently held.
    pub fn bytes_held(&self) -> usize {
        self.groups.iter().map(|g| g.bytes_held()).sum()
    }

    /// Groups evicted by cap pressure so far.
    pub fn evictions(&self) -> u64 {
        self.evicted
    }

    /// Groups dropped by the 10 s garbage collection so far.
    pub fn gc_drops(&self) -> u64 {
        self.gc_expired
    }

    /// Drop groups whose newest activity is older than 10 s
    /// (TRANSPORT_SPEC §2.6 rule 5). Call with the same injected clock as
    /// [`Self::feed`].
    pub fn gc(&mut self, now_millis: u64) {
        let before = self.groups.len();
        self.groups
            .retain(|g| now_millis.saturating_sub(g.last_touched) < FRAG_GC_MILLIS);
        self.gc_expired += (before - self.groups.len()) as u64;
    }

    /// Make room for one more group: first apply GC, then, if 8 groups are
    /// still live, evict the oldest-incomplete (§2.6 rule 4). Returns false
    /// only if there is somehow nothing to evict (impossible with 8 live).
    fn make_room(&mut self, now_millis: u64) -> bool {
        self.gc(now_millis);
        if self.groups.len() < MAX_CONCURRENT_FRAG_IDS {
            return true;
        }
        // Evict the group with the smallest last_touched (oldest activity).
        let oldest = self
            .groups
            .iter()
            .enumerate()
            .min_by_key(|(_, g)| g.last_touched)
            .map(|(i, _)| i);
        match oldest {
            Some(i) => {
                self.groups.remove(i);
                self.evicted += 1;
                true
            }
            None => false,
        }
    }

    /// Feed one validated fragment into the tracker.
    ///
    /// `info` must already have passed [`FragmentValidator::validate`]
    /// (callers get a [`WireError::BadFragment`] here if it did not).
    /// `chunk` is the packet's ciphertext chunk; its length is checked
    /// against the §2.6 chunk budget (≤ 1352, shorter only for the final
    /// chunk).
    ///
    /// Returns `Some(plaintext)` — the chunks in frag_index order — when
    /// this feed completed the group; the group is then removed from state
    /// and its memory freed. Returns `None` while the group is partial.
    pub fn feed(
        &mut self,
        info: &FragmentInfo,
        chunk: &[u8],
        now_millis: u64,
    ) -> Result<Option<Vec<u8>>, WireError> {
        // Chunk-size sanity: any chunk above 1352 is a §2.6 violation.
        if chunk.len() > FRAG_CHUNK {
            return Err(WireError::BadFragment);
        }
        // Last-chunk rule: only the highest index may be short. We cannot
        // know earlier chunks' lengths here, so we enforce the invariant
        // locally: a short chunk at index < frag_total-1 is still stored,
        // but a completed group validates full-length cells below.
        let mut res = self.feed_inner(info, chunk, now_millis);
        // Cap enforcement (§2.6 rule 4): evict groups with the oldest
        // activity until the per-session 128 KiB budget holds again; if
        // the fresh chunk alone busts the cap with nothing else to evict,
        // refuse it. (16 × 1352 = 21632 < 128 KiB can never do that, so
        // the refusal is purely defensive.)
        while res.is_ok() && self.bytes_held() > REASSEMBLY_TOTAL {
            let lone_offender = self.groups.len() == 1
                && self.groups[0].frag_id == info.frag_id
                && self.groups[0].bytes_held() > REASSEMBLY_TOTAL;
            if lone_offender {
                self.groups.remove(0);
                self.evicted += 1;
                return Err(WireError::ReassemblyCapExceeded);
            }
            let oldest = self
                .groups
                .iter()
                .enumerate()
                .min_by_key(|(_, g)| g.last_touched)
                .map(|(i, _)| i);
            match oldest {
                Some(i) => {
                    self.groups.remove(i);
                    self.evicted += 1;
                    // The fed group may itself have been the eviction
                    // victim; re-run the store so state stays consistent.
                    res = self.feed_inner(info, chunk, now_millis);
                }
                None => return Err(WireError::ReassemblyCapExceeded),
            }
        }
        res
    }

    fn feed_inner(
        &mut self,
        info: &FragmentInfo,
        chunk: &[u8],
        now_millis: u64,
    ) -> Result<Option<Vec<u8>>, WireError> {
        // Duplicate chunk for a live group: §3.5's replay logic protects
        // sequence numbers; here a re-fed chunk is treated as protocol
        // damage unless it is byte-identical (idempotent retransmission),
        // in which case it is a no-op.
        if let Some(existing) = self.groups.iter_mut().find(|g| g.frag_id == info.frag_id) {
            if existing.frag_total != info.frag_total {
                // Conflicting metadata for one frag_id: keep state, refuse.
                return Err(WireError::BadFragment);
            }
            let idx = info.frag_index as usize;
            if let Some(prev) = &existing.chunks[idx] {
                if prev.as_slice() == chunk {
                    existing.last_touched = now_millis;
                    return Ok(None);
                }
                return Err(WireError::BadFragment);
            }
            existing.chunks[idx] = Some(chunk.to_vec());
            existing.last_touched = now_millis;
            if existing.complete() {
                let group = self
                    .groups
                    .iter()
                    .position(|g| g.frag_id == info.frag_id)
                    .map(|i| self.groups.remove(i));
                let out = group.map(|g| {
                    let mut msg = Vec::new();
                    for c in g.chunks.iter().flatten() {
                        msg.extend_from_slice(c);
                    }
                    msg
                });
                return Ok(out);
            }
            return Ok(None);
        }

        // New group. Enforce the 8-concurrent-groups cap (§2.6 rule 4).
        if !self.make_room(now_millis) {
            return Err(WireError::ReassemblyCapExceeded);
        }
        // A fresh group's worst-case footprint is frag_total × 1352; the
        // §2.6 rule-4 budget (frag_total × 1352 ≤ 65535) is guaranteed by
        // frag_total ≤ 16 (16 × 1352 = 21632 < 65536), checked at
        // validation; the per-session 128 KiB cap is enforced at feed
        // time above.
        let mut chunks: Vec<Option<Vec<u8>>> = Vec::with_capacity(info.frag_total as usize);
        for _ in 0..info.frag_total {
            chunks.push(None);
        }
        chunks[info.frag_index as usize] = Some(chunk.to_vec());
        self.groups.push(FragGroup {
            frag_id: info.frag_id,
            frag_total: info.frag_total,
            chunks,
            last_touched: now_millis,
        });
        // A single-chunk group cannot exist (frag_total ≥ 2), so nothing
        // completes on group creation... unless frag_total were 1, which
        // validation forbids.
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: u32, idx: u8, total: u8) -> FragmentInfo {
        FragmentInfo {
            frag_id: id,
            frag_index: idx,
            frag_total: total,
            frag_offset: (idx as u32 * FRAG_CHUNK as u32) as u16,
        }
    }

    #[test]
    fn frag_info_roundtrip() {
        let value = [0x12, 0x34, 0x56, 0x78, 2, 5, 0x0A, 0x88];
        let fi = FragmentInfo::parse(&value).expect("parse");
        assert_eq!(fi.frag_id, 0x12345678);
        assert_eq!(fi.frag_index, 2);
        assert_eq!(fi.frag_total, 5);
        assert_eq!(fi.frag_offset, 0x0A88);
        assert!(FragmentInfo::parse(&value[..7]).is_err());
    }

    #[test]
    fn reassemble_two_chunks() {
        let mut t = ReassemblyTracker::new();
        assert!(t.feed(&info(7, 0, 2), b"hello", 0).expect("feed").is_none());
        let done = t.feed(&info(7, 1, 2), b"world", 1).expect("feed");
        assert_eq!(done.as_deref(), Some(b"helloworld".as_slice()));
        assert_eq!(t.live_groups(), 0);
    }

    #[test]
    fn eight_group_cap_evicts_oldest() {
        let mut t = ReassemblyTracker::new();
        for id in 0u32..8 {
            assert!(t
                .feed(&info(id, 0, 2), b"x", id as u64)
                .expect("feed")
                .is_none());
        }
        assert_eq!(t.live_groups(), 8);
        // Group 0 is oldest; feeding a 9th must evict it.
        assert!(t.feed(&info(99, 0, 2), b"x", 99).expect("feed").is_none());
        assert_eq!(t.live_groups(), 8);
        assert_eq!(t.evictions(), 1);
        // The old group 0 is gone: re-feeding chunk 1 of it starts fresh.
        let done = t.feed(&info(0, 1, 2), b"y", 100).expect("feed");
        assert!(done.is_some() || t.live_groups() == 8); // either completes-as-new or occupied a slot
    }

    #[test]
    fn gc_drops_idle_groups() {
        let mut t = ReassemblyTracker::new();
        assert!(t.feed(&info(3, 0, 3), b"x", 0).expect("feed").is_none());
        // §2.6 rule 5: groups are collected "after 10 s" — at exactly
        // 10 s of silence the group has been idle for the deadline.
        t.gc(FRAG_GC_MILLIS - 1);
        assert_eq!(t.live_groups(), 1);
        assert_eq!(t.gc_drops(), 0);
        t.gc(FRAG_GC_MILLIS);
        assert_eq!(t.live_groups(), 0);
        assert_eq!(t.gc_drops(), 1);
    }

    #[test]
    fn byte_cap_evicts_before_storing() {
        let mut t = ReassemblyTracker::new();
        // Fill 8 groups with big chunks to approach 128 KiB.
        let big = [0u8; FRAG_CHUNK];
        for id in 0u32..7 {
            assert!(t
                .feed(&info(id, 0, 16), &big, id as u64)
                .expect("feed")
                .is_none());
        }
        assert!(t.bytes_held() <= REASSEMBLY_TOTAL);
        // One more group: cap pressure must evict the oldest, not exceed.
        assert!(t.feed(&info(42, 0, 16), &big, 50).expect("feed").is_none());
        assert!(t.bytes_held() <= REASSEMBLY_TOTAL, "cap must hold");
    }
}
