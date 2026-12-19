//! TCP fallback framing (TRANSPORT_SPEC §4.7).
//!
//! A stateful incremental decoder fed raw TCP bytes: it accepts partial
//! input, buffers until a frame is whole, emits one whole STVP packet per
//! frame, and rejects `frame_len` of 0 or above 1400 and `frame_type` other
//! than 0x0001 — fail-closed on the first violation, exactly as §4.7
//! requires. One frame never spans packets and no partial packet ever
//! crosses a frame boundary.

use crate::constants::*;
use crate::error::WireError;

/// Incremental TCP-frame decoder (TRANSPORT_SPEC §4.7).
///
/// Feed arbitrary chunks of stream bytes with [`FrameDecoder::feed`];
/// each call drains as many whole frames as the buffer allows and returns
/// them in order. Bytes of a partially received frame stay buffered until
/// the rest arrives.
#[derive(Debug, Clone)]
pub struct FrameDecoder {
    /// Bytes of a frame header (4) or body received so far.
    pending: Vec<u8>,
}

impl Default for FrameDecoder {
    fn default() -> Self {
        FrameDecoder::new()
    }
}

impl FrameDecoder {
    /// A decoder with an empty buffer.
    pub fn new() -> FrameDecoder {
        FrameDecoder {
            pending: Vec::new(),
        }
    }

    /// Bytes still buffered while a frame is incomplete.
    pub fn buffered(&self) -> usize {
        self.pending.len()
    }

    /// Feed stream bytes; extract every complete frame in order.
    ///
    /// Fail-closed contract (TRANSPORT_SPEC §4.7): the first malformed
    /// frame header aborts the whole call with its [`WireError`] — frames
    /// decoded earlier in the *same* call are dropped with it, since the
    /// caller must treat the stream as broken and reset the decoder.
    /// The caller closes or resets the connection on any error; a stream
    /// that produced one impossible frame cannot be trusted further.
    pub fn feed(&mut self, bytes: &[u8]) -> Result<Vec<Vec<u8>>, WireError> {
        self.pending.extend_from_slice(bytes);
        let mut out = Vec::new();
        loop {
            // Need the 4-byte frame header first (§4.7 layout).
            if self.pending.len() < FRAME_HEADER_LEN {
                return Ok(out);
            }
            let frame_len = u16::from_be_bytes([self.pending[0], self.pending[1]]);
            let frame_type = u16::from_be_bytes([self.pending[2], self.pending[3]]);

            // Fail-closed frame-length rule (§4.7): reject 0 and > 1400.
            if frame_len < FRAME_LEN_MIN as u16 || frame_len as usize > MAX_PACKET {
                return Err(WireError::BadFrameLen(frame_len));
            }
            // Only STVP frames are defined (§4.7: frame_type 0x0001).
            if frame_type != FRAME_TYPE_STVP {
                return Err(WireError::BadFrameType(frame_type));
            }

            // Wait for the whole body; keep partial bytes buffered.
            if self.pending.len() < FRAME_HEADER_LEN + frame_len as usize {
                return Ok(out);
            }
            let body =
                self.pending[FRAME_HEADER_LEN..FRAME_HEADER_LEN + frame_len as usize].to_vec();
            self.pending.drain(..FRAME_HEADER_LEN + frame_len as usize);
            out.push(body);
        }
    }
}

/// Encode one STVP packet into a TCP frame: u16 `frame_len` (1..=1400) +
/// u16 `frame_type` 0x0001 + the packet bytes (TRANSPORT_SPEC §4.7).
pub fn encode_frame(packet: &[u8]) -> Result<Vec<u8>, WireError> {
    let len = packet.len();
    if !(FRAME_LEN_MIN..=MAX_PACKET).contains(&len) {
        return Err(WireError::BadFrameLen(len as u16));
    }
    let mut out = Vec::with_capacity(FRAME_HEADER_LEN + len);
    out.extend_from_slice(&(len as u16).to_be_bytes());
    out.extend_from_slice(&FRAME_TYPE_STVP.to_be_bytes());
    out.extend_from_slice(packet);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_one_frame() {
        let packet: Vec<u8> = (0..64u8).collect();
        let frame = encode_frame(&packet).expect("encode");
        let mut d = FrameDecoder::new();
        let got = d.feed(&frame).expect("decode");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0], packet);
        assert_eq!(d.buffered(), 0);
    }

    #[test]
    fn partial_input_buffers() {
        let packet = vec![0xABu8; 48];
        let frame = encode_frame(&packet).expect("encode");
        let mut d = FrameDecoder::new();
        // Drip one byte at a time: nothing emits until the last byte.
        let mut delivered = Vec::new();
        for b in frame.iter() {
            delivered.extend(d.feed(&[*b]).expect("drip"));
        }
        assert_eq!(delivered, vec![packet]);
        // The buffer is fully drained after the frame.
        assert_eq!(d.buffered(), 0);
        // A further empty feed returns nothing new.
        assert!(d.feed(&[]).expect("final").is_empty());
    }

    #[test]
    fn multiple_frames_one_buffer() {
        let f1 = encode_frame(&[1u8; 48]).expect("e1");
        let f2 = encode_frame(&[2u8; 64]).expect("e2");
        let f3 = encode_frame(&vec![3u8; 1400]).expect("e3");
        let mut stream = Vec::new();
        for f in [&f1, &f2, &f3] {
            stream.extend_from_slice(f);
        }
        let mut d = FrameDecoder::new();
        let got = d.feed(&stream).expect("decode");
        assert_eq!(got.len(), 3);
        assert_eq!(got[0], vec![1u8; 48]);
        assert_eq!(got[1], vec![2u8; 64]);
        assert_eq!(got[2], vec![3u8; 1400]);
    }

    #[test]
    fn zero_and_oversized_len_rejected() {
        let mut d = FrameDecoder::new();
        assert_eq!(
            d.feed(&[0x00, 0x00, 0x00, 0x01]),
            Err(WireError::BadFrameLen(0))
        );
        let mut d2 = FrameDecoder::new();
        // 1401 = 0x0579.
        assert_eq!(
            d2.feed(&[0x05, 0x79, 0x00, 0x01]),
            Err(WireError::BadFrameLen(1401))
        );
        // Encoding side refuses the same sizes.
        assert!(encode_frame(&[0u8; 0]).is_err());
        assert!(encode_frame(&vec![0u8; 1401]).is_err());
    }

    #[test]
    fn wrong_frame_type_rejected() {
        let mut d = FrameDecoder::new();
        assert_eq!(
            d.feed(&[0x00, 0x30, 0x00, 0x02]),
            Err(WireError::BadFrameType(0x0002))
        );
    }
}
