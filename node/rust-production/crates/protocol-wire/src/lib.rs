//! # starsvpn-protocol-wire
//!
//! Zero-dependency, `no-panic` implementation of the **STVP v1 wire format**
//! (`docs/protocol/TRANSPORT_SPEC.md`): the 32-byte common header (§2.1),
//! packet types (§2.4), extensions (§2.7), the size identity and
//! validation-before-allocation rules (§2.1, §9.1), the 1024-entry replay
//! window (§3.5), fragmentation and bounded reassembly (§2.6), and the TCP
//! fallback framing (§4.7).
//!
//! Scope boundary, stated plainly: this crate parses and **validates** the
//! wire format. It performs no cryptography, keeps no sockets, and runs no
//! sessions — the AEAD, handshake, and transport I/O live in other layers
//! per the STVP architecture. That is why it needs no external crates at
//! all: nothing in §2 or §3.5 requires crypto to parse.
//!
//! ## Design rules carried from the spec
//!
//! - **Cursor discipline (§9.1):** every read decrements a remaining-count
//!   first and fails closed on underflow; no allocation before the whole
//!   size identity has been checked.
//! - **Fail-closed order (§2.1):** version → type → flags → sid_len →
//!   extension walk → size identity; each step before the next is trusted.
//! - **No panics:** library code returns [`Result`] with the typed
//!   [`WireError`] everywhere; there is no `unwrap` on input-derived data.
//!
//! ## Parse / encode round trip
//!
//! ```
//! use starsvpn_protocol_wire::header::{Header, PacketType, Flags, ExtRecord};
//! use starsvpn_protocol_wire::constants::TAG_LEN;
//!
//! // Build a KEEPALIVE header: no extensions, 16-byte encrypted payload.
//! let header = Header {
//!     ver: 1,
//!     packet_type: PacketType::Keepalive,
//!     flags: Flags::from_raw(0),
//!     session_id: [7; 16],
//!     key_epoch: 0,
//!     seq: 42,
//!     payload_len: 16,
//!     exts: Vec::new(),
//!     header_len: 32,
//!     packet_len: 64,
//! };
//! // Serialize header + payload + tag into a full packet...
//! let packet = header
//!     .build_packet(&[0u8; 16], &[0xAA; TAG_LEN])
//!     .expect("size identity holds");
//! assert_eq!(packet.len(), 64);
//!
//! // ...and parse it back: every field survives the round trip exactly.
//! let parsed = Header::parse(&packet).expect("round trip");
//! assert_eq!(parsed.packet_type, PacketType::Keepalive);
//! assert_eq!(parsed.seq, 42);
//! assert_eq!(parsed.payload_len, 16);
//! assert_eq!(parsed.header_len, 32);
//! assert_eq!(parsed.packet_len, 64);
//! assert_eq!(parsed.session_id, [7; 16]);
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod constants;
pub mod error;
pub mod fragment;
pub mod framing;
pub mod header;
pub mod replay;

pub use constants::*;
pub use error::WireError;
pub use fragment::{FragmentInfo, FragmentValidator, ReassemblyTracker};
pub use framing::{encode_frame, FrameDecoder};
pub use header::{ExtRecord, Flags, Header, PacketType};
pub use replay::{ReplayVerdict, ReplayWindow};
