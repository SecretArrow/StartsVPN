//! Common header (TRANSPORT_SPEC §2.1) — cursor-based parse, exact encode.
//!
//! Parse order is fail-closed, exactly as the spec prescribes: version, then
//! type, then flags, then `sid_len`, then the extension walk, then the size
//! identity — and all of it before any allocation beyond the returned
//! struct. No slice indexing without a preceding bounds check (§9.1).

use crate::constants::*;
use crate::error::WireError;

/// Packet type codes 0x01..=0x0E (TRANSPORT_SPEC §2.4). Unknown codes are
/// dropped by the parser, never mapped to a fallback variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PacketType {
    /// 0x01 — first flight, plaintext, no AEAD tag (TRANSPORT_SPEC §2.5).
    ClientHello,
    /// 0x02 — carries the ML-DSA-65 signature; the only fragmentable type
    /// (TRANSPORT_SPEC §2.4, §2.6).
    NodeHello,
    /// 0x03 — MAC confirmation (TRANSPORT_SPEC §2.4).
    ClientFinished,
    /// 0x04 — inner IP packets; FRAG forbidden (TRANSPORT_SPEC §2.4).
    Data,
    /// 0x05 — liveness probe, payload ≥ 16 bytes CSPRNG (§2.4, §4.5).
    Keepalive,
    /// 0x06 — error code + optional reason, secure termination (§2.8).
    ConnectionClose,
    /// 0x07 — initiates the next key epoch (§4.3).
    RekeyUpdate,
    /// 0x08 — confirms the epoch switch (§4.3).
    RekeyAck,
    /// 0x09 — flow-control byte credits (§4.4).
    FlowCredit,
    /// 0x0A — PLPMTUD probe + RTT measurement (§4.6).
    PathProbe,
    /// 0x0B — echoes probe nonce + size (§4.6).
    PathProbeAck,
    /// 0x0C — multi-hop failure signaling (§5.5).
    RouteError,
    /// 0x0D — secure route replacement (§5.6).
    RouteReattach,
    /// 0x0E — in-session usage summary (§6).
    AccountingRecord,
}

impl PacketType {
    /// The wire code of this type (TRANSPORT_SPEC §2.4).
    pub const fn code(self) -> u8 {
        match self {
            PacketType::ClientHello => 0x01,
            PacketType::NodeHello => 0x02,
            PacketType::ClientFinished => 0x03,
            PacketType::Data => 0x04,
            PacketType::Keepalive => 0x05,
            PacketType::ConnectionClose => 0x06,
            PacketType::RekeyUpdate => 0x07,
            PacketType::RekeyAck => 0x08,
            PacketType::FlowCredit => 0x09,
            PacketType::PathProbe => 0x0A,
            PacketType::PathProbeAck => 0x0B,
            PacketType::RouteError => 0x0C,
            PacketType::RouteReattach => 0x0D,
            PacketType::AccountingRecord => 0x0E,
        }
    }

    /// Whether this type may carry the `FRAG` flag (TRANSPORT_SPEC §2.4
    /// "Fragmentable" column: only `NODE_HELLO` today; §2.6 rule 1).
    pub const fn is_fragmentable(self) -> bool {
        matches!(self, PacketType::NodeHello)
    }

    /// Whether this packet travels on the reliable plane, which requires
    /// strict ordering (TRANSPORT_SPEC §2.4 "Reliable plane" column, §3.5).
    pub const fn is_reliable_plane(self) -> bool {
        !matches!(
            self,
            PacketType::Data
                | PacketType::Keepalive
                | PacketType::PathProbe
                | PacketType::PathProbeAck
        )
    }

    /// AEAD tag length for this type: 0 only for `CLIENT_HELLO`
    /// (TRANSPORT_SPEC §2.1, §2.5).
    pub const fn tag_len(self) -> usize {
        match self {
            PacketType::ClientHello => 0,
            _ => TAG_LEN,
        }
    }
}

impl TryFrom<u8> for PacketType {
    type Error = WireError;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        match code {
            0x01 => Ok(PacketType::ClientHello),
            0x02 => Ok(PacketType::NodeHello),
            0x03 => Ok(PacketType::ClientFinished),
            0x04 => Ok(PacketType::Data),
            0x05 => Ok(PacketType::Keepalive),
            0x06 => Ok(PacketType::ConnectionClose),
            0x07 => Ok(PacketType::RekeyUpdate),
            0x08 => Ok(PacketType::RekeyAck),
            0x09 => Ok(PacketType::FlowCredit),
            0x0A => Ok(PacketType::PathProbe),
            0x0B => Ok(PacketType::PathProbeAck),
            0x0C => Ok(PacketType::RouteError),
            0x0D => Ok(PacketType::RouteReattach),
            0x0E => Ok(PacketType::AccountingRecord),
            other => Err(WireError::UnknownType(other)),
        }
    }
}

/// Header flag bits (TRANSPORT_SPEC §2.1). Hand-rolled: a plain `u8` newtype
/// with const constructors and predicates — no external bitflags crate, no
/// unsafe, and the reserved-bit rule stays visible at the call site.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Flags(u8);

impl Flags {
    /// Bit 0 `FRAG`: this packet is one fragment of a larger message
    /// (TRANSPORT_SPEC §2.1, §2.6).
    pub const FRAG: Flags = Flags(0x01);
    /// Bit 1 `REKEY`: carries rekey initiation (TRANSPORT_SPEC §2.1).
    pub const REKEY: Flags = Flags(0x02);
    /// Bit 2 `PATH`: multi-hop forwarding (TRANSPORT_SPEC §2.1, §5).
    pub const PATH: Flags = Flags(0x04);

    /// Wrap a raw byte. The reserved-bit check is NOT applied here; use
    /// [`Flags::validate`] or let [`Header::parse`] fail-closed on it.
    pub const fn from_raw(raw: u8) -> Flags {
        Flags(raw)
    }

    /// Raw wire byte.
    pub const fn raw(self) -> u8 {
        self.0
    }

    /// True when any of bits 3–7 is set — such packets MUST be dropped
    /// (TRANSPORT_SPEC §2.1).
    pub const fn has_reserved_bits(self) -> bool {
        self.0 & 0xF8 != 0
    }

    /// TRANSPORT_SPEC §2.1: bits 3–7 MUST be 0 on send.
    pub const fn is_valid(self) -> bool {
        self.0 & 0xF8 == 0
    }

    /// Fail-closed reserved-bit check.
    pub fn validate(self) -> Result<Flags, WireError> {
        if self.is_valid() {
            Ok(self)
        } else {
            Err(WireError::ReservedFlagBits(self.0))
        }
    }

    /// Bit 0 `FRAG` set? (TRANSPORT_SPEC §2.1.)
    pub const fn frag(self) -> bool {
        self.0 & 0x01 != 0
    }

    /// Bit 1 `REKEY` set? (TRANSPORT_SPEC §2.1.)
    pub const fn rekey(self) -> bool {
        self.0 & 0x02 != 0
    }

    /// Bit 2 `PATH` set? (TRANSPORT_SPEC §2.1.)
    pub const fn path(self) -> bool {
        self.0 & 0x04 != 0
    }

    /// Union of two flag sets (bits ORed). Reserved bits survive untouched
    /// so validation still catches them.
    pub const fn union(self, other: Flags) -> Flags {
        Flags(self.0 | other.0)
    }

    /// True when no known bit is set.
    pub const fn is_empty(self) -> bool {
        self.0 & 0x07 == 0
    }
}

impl core::fmt::Display for Flags {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        if self.is_empty() {
            return f.write_str("none");
        }
        let mut first = true;
        for (bit, name) in [
            (self.frag(), "FRAG"),
            (self.rekey(), "REKEY"),
            (self.path(), "PATH"),
        ] {
            if bit {
                if !first {
                    f.write_str("|")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        if self.has_reserved_bits() {
            if !first {
                f.write_str("|")?;
            }
            write!(f, "reserved(0x{:02x})", self.0 & 0xF8)?;
        }
        Ok(())
    }
}

/// One decoded extension record (TRANSPORT_SPEC §2.7). The value is NOT
/// copied out by the parser — records borrow the input packet — so parsing
/// allocates nothing beyond the header struct itself (§9.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtRecord<'a> {
    /// Extension type byte; 0x01..=0x05 are defined by TRANSPORT_SPEC §2.7,
    /// unknown types are skipped by the walker, not rejected.
    pub ext_type: u8,
    /// Value bytes, length 0..=255 (the wire `ext_len` field is one byte).
    pub value: &'a [u8],
}

/// The decoded common header of one STVP packet (TRANSPORT_SPEC §2.1).
///
/// `header_len` is the cursor position after the extension area — the AAD
/// length for the later AEAD check (§2.3). `packet_len` is the whole
/// datagram the header was parsed from. Both are carried in the struct so
/// the size identity stays checkable without re-reading the buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header<'a> {
    /// Wire version; always 0x01 after a successful parse (§2.1).
    pub ver: u8,
    /// Packet type (§2.4).
    pub packet_type: PacketType,
    /// Flag bits (§2.1).
    pub flags: Flags,
    /// Session ID, 16 bytes in v1 (§2.1).
    pub session_id: [u8; SID_LEN],
    /// Key epoch, 0 at establishment, +1 per completed rekey (§4.3).
    pub key_epoch: u8,
    /// Sequence number, per direction, per epoch (§2.1, §3.5).
    pub seq: u64,
    /// Length of the AEAD ciphertext that follows the extensions (§2.1).
    pub payload_len: u16,
    /// Extension records as walked (§2.1, §2.7). Duplicates already
    /// rejected; unknown types kept and skipped, not rejected.
    pub exts: Vec<ExtRecord<'a>>,
    /// Bytes from offset 0 through the end of the extension area (§2.1).
    pub header_len: usize,
    /// Whole packet length the header was parsed from (§2.1).
    pub packet_len: usize,
}

/// Walk-cursor over a byte slice: every read decrements `remaining`
/// first and fails closed on underflow (TRANSPORT_SPEC §9.1). All
/// header reads go through this type; no direct slice indexing.
struct Cursor<'b> {
    buf: &'b [u8],
    pos: usize,
}

impl<'b> Cursor<'b> {
    fn new(buf: &'b [u8]) -> Cursor<'b> {
        Cursor { buf, pos: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len() - self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'b [u8], WireError> {
        if self.remaining() < n {
            return Err(WireError::Truncated);
        }
        let out = &self.buf[self.pos..self.pos + n];
        self.pos += n;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, WireError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn u64(&mut self) -> Result<u64, WireError> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }
}

impl<'a> Header<'a> {
    /// Parse and validate one whole STVP packet (TRANSPORT_SPEC §2.1).
    ///
    /// Fail-closed order, each check before the next byte is interpreted:
    ///   1. fixed 32 bytes present (§9.1 cursor discipline);
    ///   2. `version == 0x01` (§2.1);
    ///   3. `type` in the §2.4 table (unknown ⇒ drop);
    ///   4. flag bits 3–7 zero (§2.1);
    ///   5. `sid_len == 16` (§2.1);
    ///   6. extension walk with duplicate rejection (§2.1, §2.7);
    ///   7. size identity `header_len + payload_len + tag_len ==
    ///      packet_len` within `[MIN_PACKET, MAX_PACKET]` (§2.1, §2.2).
    ///
    /// The `FRAG`-on-`DATA` prohibition (§2.4) is enforced here too, so a
    /// caller cannot accidentally accept a fragmented DATA before the
    /// fragment module runs.
    pub fn parse(packet: &'a [u8]) -> Result<Header<'a>, WireError> {
        // 0. Whole-packet bounds first: validation before any allocation
        //    (§9.1). These two comparisons decide everything below, so the
        //    walk can never read out of a legal-size buffer.
        let packet_len = packet.len();
        if packet_len > MAX_PACKET {
            return Err(WireError::PayloadOverrun);
        }
        if packet_len < FIXED_HEADER_LEN {
            // Below the fixed header there is nothing to walk (and such a
            // length is also below MIN_PACKET, since 32 < 48); below
            // MIN_PACKET the size identity can never hold. Report the more
            // precise of the two for short inputs.
            return Err(WireError::Truncated);
        }
        if packet_len < MIN_PACKET {
            return Err(WireError::PayloadOverrun);
        }

        let mut cur = Cursor::new(packet);

        // 1. version (§2.1)
        let ver = cur.u8()?;
        if ver != VERSION {
            return Err(WireError::BadVersion(ver));
        }

        // 2. type (§2.4)
        let type_code = cur.u8()?;
        let packet_type = PacketType::try_from(type_code)?;

        // 3. flags (§2.1)
        let flags = Flags::from_raw(cur.u8()?);
        flags.validate()?;

        // 4. sid_len (§2.1)
        let sid_len_field = cur.u8()?;
        if sid_len_field as usize != SID_LEN {
            return Err(WireError::BadSidLen(sid_len_field));
        }

        // 5. session_id, key_epoch, seq, payload_len, ext_count (§2.1)
        let sid_bytes = cur.take(SID_LEN)?;
        let mut session_id = [0u8; SID_LEN];
        let mut i = 0;
        while i < SID_LEN {
            session_id[i] = sid_bytes[i];
            i += 1;
        }
        let key_epoch = cur.u8()?;
        let seq = cur.u64()?;
        let payload_len = cur.u16()?;
        let ext_count = cur.u8()?;

        // ext_count is bounded before the walk (§2.1: 0–8).
        if ext_count > MAX_EXT_COUNT {
            return Err(WireError::InvalidExtCount(ext_count));
        }

        // 6. extension walk: u8 ext_type, u8 ext_len, ext_len value bytes
        //    per record (§2.1, §2.7). Duplicate types rejected; unknown
        //    types skipped, not rejected. A record that crosses the end
        //    of the packet is an extension-area overrun, reported as
        //    such (the fixed header already parsed cleanly).
        let mut exts = Vec::with_capacity(ext_count as usize);
        let mut seen: [bool; 256] = [false; 256];
        for _ in 0..ext_count {
            let ext_type = match cur.u8() {
                Ok(t) => t,
                Err(WireError::Truncated) => return Err(WireError::ExtWalkOverrun),
                Err(e) => return Err(e),
            };
            let ext_len = match cur.u8() {
                Ok(l) => l,
                Err(WireError::Truncated) => return Err(WireError::ExtWalkOverrun),
                Err(e) => return Err(e),
            };
            let value = match cur.take(ext_len as usize) {
                Ok(v) => v,
                Err(WireError::Truncated) => return Err(WireError::ExtWalkOverrun),
                Err(e) => return Err(e),
            };
            if seen[ext_type as usize] {
                return Err(WireError::DuplicateExt(ext_type));
            }
            seen[ext_type as usize] = true;
            exts.push(ExtRecord { ext_type, value });
        }
        let header_len = cur.pos;

        // 7. size identity (§2.1, §2.2), including the per-type tag rule
        //    (§2.5: tag absent only for CLIENT_HELLO).
        let tag_len = packet_type.tag_len();
        if header_len + payload_len as usize + tag_len != packet_len {
            return Err(WireError::PayloadOverrun);
        }

        // 8. §2.4/§2.6: FRAG is forbidden on non-fragmentable types.
        if flags.frag() && !packet_type.is_fragmentable() {
            return Err(WireError::FragOnData);
        }

        Ok(Header {
            ver,
            packet_type,
            flags,
            session_id,
            key_epoch,
            seq,
            payload_len,
            exts,
            header_len,
            packet_len,
        })
    }

    /// Encode the fixed 32 header bytes plus the extension area of this
    /// header into `out`, which must be at least [`Self::encoded_len`]
    /// bytes. Returns the number of bytes written — the round-trip exact
    /// counterpart of the cursor walk (TRANSPORT_SPEC §1.4: canonical
    /// serialization, byte-identical across implementations).
    ///
    /// Fails rather than writing a partial header on any violation:
    /// bad version, reserved flag bits, or `ext_count` above 8.
    pub fn encode_into(&self, out: &mut [u8]) -> Result<usize, WireError> {
        if self.ver != VERSION {
            return Err(WireError::BadVersion(self.ver));
        }
        self.flags.validate()?;
        if self.exts.len() as u8 as usize != self.exts.len()
            || self.exts.len() > MAX_EXT_COUNT as usize
        {
            return Err(WireError::InvalidExtCount(self.exts.len() as u8));
        }
        for value in self.exts.iter().map(|e| e.value) {
            if value.len() > u8::MAX as usize {
                return Err(WireError::ExtWalkOverrun);
            }
        }
        let need = self.encoded_len();
        if out.len() < need {
            return Err(WireError::Truncated);
        }

        let mut w = 0usize;
        out[w] = self.ver;
        out[w + 1] = self.packet_type.code();
        out[w + 2] = self.flags.raw();
        out[w + 3] = SID_LEN as u8;
        w += 4;
        out[w..w + SID_LEN].copy_from_slice(&self.session_id);
        w += SID_LEN;
        out[w] = self.key_epoch;
        w += 1;
        out[w..w + 8].copy_from_slice(&self.seq.to_be_bytes());
        w += 8;
        out[w..w + 2].copy_from_slice(&self.payload_len.to_be_bytes());
        w += 2;
        out[w] = self.exts.len() as u8;
        w += 1;
        for ext in &self.exts {
            out[w] = ext.ext_type;
            out[w + 1] = ext.value.len() as u8;
            w += 2;
            out[w..w + ext.value.len()].copy_from_slice(ext.value);
            w += ext.value.len();
        }
        Ok(w)
    }

    /// Encoded size of header + extension area (not including payload or
    /// tag).
    pub fn encoded_len(&self) -> usize {
        FIXED_HEADER_LEN
            + self
                .exts
                .iter()
                .map(|e| EXT_HEADER_LEN + e.value.len())
                .sum::<usize>()
    }

    /// Encode into a fresh `Vec`. Validation identical to
    /// [`Header::encode_into`].
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        let mut out = vec![0u8; self.encoded_len()];
        let n = self.encode_into(&mut out)?;
        out.truncate(n);
        Ok(out)
    }

    /// Build a full wire packet from this header, payload, and (for tagged
    /// types) a 16-byte AEAD tag. `payload.len()` must equal `payload_len`
    /// and the result must satisfy the §2.1 size identity; both are checked
    /// so a bad builder cannot ship a packet the parser would drop.
    pub fn build_packet(&self, payload: &[u8], tag: &[u8]) -> Result<Vec<u8>, WireError> {
        if payload.len() != self.payload_len as usize {
            return Err(WireError::PayloadOverrun);
        }
        if tag.len() != self.packet_type.tag_len() {
            return Err(WireError::PayloadOverrun);
        }
        let mut head = self.encode()?;
        head.extend_from_slice(payload);
        head.extend_from_slice(tag);
        if head.len() < MIN_PACKET || head.len() > MAX_PACKET {
            return Err(WireError::PayloadOverrun);
        }
        Ok(head)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn type_codes_are_bidirectional() {
        for code in 1u8..=0x0E {
            let t = PacketType::try_from(code).expect("known code");
            assert_eq!(t.code(), code);
        }
        assert!(PacketType::try_from(0x00).is_err());
        assert!(PacketType::try_from(0x0F).is_err());
        assert!(PacketType::try_from(0xFF).is_err());
    }

    #[test]
    fn only_node_hello_is_fragmentable() {
        assert!(PacketType::NodeHello.is_fragmentable());
        for code in 1u8..=0x0E {
            if code != 0x02 {
                assert!(!PacketType::try_from(code).expect("known").is_fragmentable());
            }
        }
    }

    #[test]
    fn tag_absent_only_for_client_hello() {
        assert_eq!(PacketType::ClientHello.tag_len(), 0);
        for code in 2u8..=0x0E {
            assert_eq!(
                PacketType::try_from(code).expect("known").tag_len(),
                TAG_LEN
            );
        }
    }

    #[test]
    fn flags_predicates() {
        assert!(Flags::FRAG.frag());
        assert!(Flags::REKEY.rekey());
        assert!(Flags::PATH.path());
        assert!(Flags::from_raw(0x08).has_reserved_bits());
        assert!(Flags::from_raw(0xF8).validate().is_err());
        assert!(Flags::from_raw(0x07).validate().is_ok());
        assert_eq!(Flags::FRAG.union(Flags::REKEY).raw(), 0x03);
        assert!(Flags::from_raw(0).is_empty());
    }
}
