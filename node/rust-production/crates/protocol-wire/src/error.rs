//! Typed errors for STVP wire parsing — no panics, no strings-as-errors.
//!
//! Every variant corresponds to one fail-closed rule of TRANSPORT_SPEC §2.1,
//! §2.4, §2.6, §4.7 or §9.1, so a rejection can always be named exactly.

use core::fmt;

/// All ways a packet, frame, or fragment can be refused.
///
/// The parser never rejects silently at the library boundary: it returns one
/// of these typed values. Callers translate them into the generic
/// pre-authentication close code (`HANDSHAKE_FAILED`, TRANSPORT_SPEC §2.8,
/// §7.8) when a response is warranted at all; most rejections are silent
/// drops per §2.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// `version` is not 0x01 (TRANSPORT_SPEC §2.1). Checked first, before
    /// any other byte is interpreted.
    BadVersion(u8),
    /// The buffer is shorter than the 32-byte fixed header, or a cursor
    /// read would cross the end of the packet (TRANSPORT_SPEC §2.1, §9.1).
    Truncated,
    /// `sid_len` is not 16 in v1 (TRANSPORT_SPEC §2.1).
    BadSidLen(u8),
    /// `type` is outside the 0x01..=0x0E table (TRANSPORT_SPEC §2.4:
    /// unknown types MUST be dropped without response).
    UnknownType(u8),
    /// Any of flag bits 3–7 is nonzero (TRANSPORT_SPEC §2.1: MUST be 0 on
    /// send, nonzero means drop).
    ReservedFlagBits(u8),
    /// The §2.1 size identity `header_len + payload_len + tag_len ==
    /// packet_len` failed, or the packet is outside `[MIN_PACKET,
    /// MAX_PACKET]`.
    PayloadOverrun,
    /// The extension-area cursor walk crossed the end of the packet, or the
    /// walked header would not leave room for the payload and tag
    /// (TRANSPORT_SPEC §2.1, §9.1).
    ExtWalkOverrun,
    /// Two extension records share one `ext_type` (TRANSPORT_SPEC §2.1:
    /// parsers must reject duplicates in one packet).
    DuplicateExt(u8),
    /// The `FRAG` flag is set on a non-fragmentable type — `DATA` today
    /// (TRANSPORT_SPEC §2.4: a fragmented DATA MUST be dropped; §2.6 rule 1).
    FragOnData,
    /// A TCP frame declared `frame_len` of 0 or above 1400
    /// (TRANSPORT_SPEC §4.7: fail-closed).
    BadFrameLen(u16),
    /// A TCP frame declared a `frame_type` other than 0x0001
    /// (TRANSPORT_SPEC §4.7).
    BadFrameType(u16),
    /// `ext_count` is above 8 (TRANSPORT_SPEC §2.1: 0–8 records). Checked
    /// before the extension walk so the walk cannot run away.
    InvalidExtCount(u8),
    /// A fragment rule was violated: bad `frag_total`, `frag_index` out of
    /// range, or `frag_offset != frag_index × 1352` (TRANSPORT_SPEC §2.6
    /// rules 2–3).
    BadFragment,
    /// A non-fragmentable packet or flood pushed reassembly state past the
    /// 128 KiB per-session cap or the 8-group cap (TRANSPORT_SPEC §2.6
    /// rule 4). Rejection carries an eviction decision, not a state leak.
    ReassemblyCapExceeded,
    /// Replay window: `seq` is at or left of `highest − 1024`
    /// (TRANSPORT_SPEC §3.5: too-old, dropped).
    StaleSeq,
    /// Replay window: `seq` is inside the window but its bit is already set
    /// — a replay of a received packet (TRANSPORT_SPEC §3.5).
    ReplaySeq,
    /// `CLIENT_HELLO` failed the §2.5 padding floor (senders MUST pad to
    /// ≥ 1024 bytes). Parser-side this is advisory for receivers that
    /// implement the amplification policy of §9.4.
    HelloTooSmall,
}

impl WireError {
    /// Short machine-readable name, stable for logs and the CLI. These names
    /// are also what the vector harness prints next to a rejection.
    pub const fn name(&self) -> &'static str {
        match self {
            WireError::BadVersion(_) => "bad_version",
            WireError::Truncated => "truncated",
            WireError::BadSidLen(_) => "sid_len_not_16",
            WireError::UnknownType(_) => "unknown_type",
            WireError::ReservedFlagBits(_) => "reserved_flag_bit_set",
            WireError::PayloadOverrun => "payload_overrun",
            WireError::ExtWalkOverrun => "ext_walk_overrun",
            WireError::DuplicateExt(_) => "duplicate_ext",
            WireError::FragOnData => "frag_on_data",
            WireError::BadFrameLen(_) => "bad_frame_len",
            WireError::BadFrameType(_) => "bad_frame_type",
            WireError::InvalidExtCount(_) => "ext_count_above_8",
            WireError::BadFragment => "bad_fragment",
            WireError::ReassemblyCapExceeded => "reassembly_cap_exceeded",
            WireError::StaleSeq => "stale_seq",
            WireError::ReplaySeq => "replay_seq",
            WireError::HelloTooSmall => "hello_too_small",
        }
    }
}

impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WireError::BadVersion(v) => write!(f, "unsupported version 0x{v:02x}"),
            WireError::Truncated => write!(f, "packet truncated before a fixed field ended"),
            WireError::BadSidLen(n) => write!(f, "sid_len {n} (v1 requires 16)"),
            WireError::UnknownType(t) => write!(f, "unknown packet type 0x{t:02x}"),
            WireError::ReservedFlagBits(fl) => write!(f, "reserved flag bits set in 0x{fl:02x}"),
            WireError::PayloadOverrun => write!(
                f,
                "size identity failed: header + payload + tag != packet, or outside 48..=1400"
            ),
            WireError::ExtWalkOverrun => write!(f, "extension area overruns the packet"),
            WireError::DuplicateExt(t) => write!(f, "duplicate extension type 0x{t:02x}"),
            WireError::FragOnData => write!(f, "FRAG flag on non-fragmentable packet type"),
            WireError::BadFrameLen(n) => write!(f, "frame_len {n} outside 1..=1400"),
            WireError::BadFrameType(t) => write!(f, "frame_type 0x{t:04x} is not STVP"),
            WireError::InvalidExtCount(n) => write!(f, "ext_count {n} above 8"),
            WireError::BadFragment => write!(f, "fragment header violated TRANSPORT_SPEC 2.6"),
            WireError::ReassemblyCapExceeded => {
                write!(f, "reassembly cap exceeded (128 KiB or 8 groups)")
            }
            WireError::StaleSeq => write!(f, "sequence number left of the replay window"),
            WireError::ReplaySeq => write!(f, "sequence number already received (replay)"),
            WireError::HelloTooSmall => write!(f, "CLIENT_HELLO below the 1024-byte padding floor"),
        }
    }
}

impl std::error::Error for WireError {}
