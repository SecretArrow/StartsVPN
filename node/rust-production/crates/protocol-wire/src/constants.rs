//! Spec constants for the STVP v1 wire format.
//!
//! Every constant cites the section of `docs/protocol/TRANSPORT_SPEC.md`
//! (referred to as TRANSPORT_SPEC below) that defines it. Values are compile-
//! time `const` items so the compiler enforces their use sites.

/// Wire protocol version accepted by this parser (TRANSPORT_SPEC §2.1:
/// `version` MUST be `0x01`).
pub const VERSION: u8 = 0x01;

/// Session ID length in v1 (TRANSPORT_SPEC §2.1: `sid_len` MUST be `16`;
/// the field is variable-length by design so future versions can enlarge it,
/// but v1 permits exactly one value).
pub const SID_LEN: usize = 16;

/// Fixed part of the common header before the extension area:
/// 1 + 1 + 1 + 1 + 16 + 1 + 8 + 2 + 1 = 32 bytes (TRANSPORT_SPEC §2.1).
pub const FIXED_HEADER_LEN: usize = 32;

/// AEAD tag length in bytes; Poly1305 / GCM (TRANSPORT_SPEC §2.1, §2.3).
/// The tag is absent only for `CLIENT_HELLO` (TRANSPORT_SPEC §2.5).
pub const TAG_LEN: usize = 16;

/// Smallest legal whole packet: 32-byte header + 16-byte tag + empty payload
/// (TRANSPORT_SPEC §2.2: `MIN_PACKET = 48`).
pub const MIN_PACKET: usize = 48;

/// Largest legal whole UDP datagram (TRANSPORT_SPEC §2.2: `MAX_PACKET =
/// 1400`, chosen below worst-case path MTUs with nesting headroom).
pub const MAX_PACKET: usize = 1400;

/// Inner (tunneled) link MTU, fixed at the IPv6 minimum (TRANSPORT_SPEC §2.2).
pub const INNER_MTU: usize = 1280;

/// Largest accepted `ext_count` (TRANSPORT_SPEC §2.1: 0–8 extension records).
pub const MAX_EXT_COUNT: u8 = 8;

/// Per-extension-record overhead: `u8 ext_type` + `u8 ext_len`
/// (TRANSPORT_SPEC §2.1, §2.7). The extension length field is one byte
/// (0–255), matching the vectors and the Rattle reference parser.
pub const EXT_HEADER_LEN: usize = 2;

/// Extension type: `FRAGMENT_INFO` — u32 `frag_id`, u8 `frag_index`,
/// u8 `frag_total`, u16 `frag_offset` (TRANSPORT_SPEC §2.6, §2.7).
pub const EXT_TYPE_FRAGMENT_INFO: u8 = 0x01;

/// Value length of a well-formed `FRAGMENT_INFO` extension (TRANSPORT_SPEC
/// §2.6, §2.7): 4 + 1 + 1 + 2 = 8 bytes. (An earlier §2.6 prose draft said
/// "7 bytes" but its own field list sums to 8, and the shared vector corpus
/// encodes 8; the field list and the vectors are authoritative.)
pub const FRAGMENT_INFO_LEN: usize = 8;

/// Extension type: `PADDING` — all-zero bytes, 0–255 of them; the receiver
/// MUST NOT act on the length (TRANSPORT_SPEC §2.7).
pub const EXT_TYPE_PADDING: u8 = 0x02;

/// Extension type: `COOKIE` — server-issued HMAC, 16–32 bytes
/// (TRANSPORT_SPEC §2.7, §3.6).
pub const EXT_TYPE_COOKIE: u8 = 0x03;

/// Extension type: `PROFILE_ECHO` — 8-byte truncated transcript hash
/// (TRANSPORT_SPEC §2.7).
pub const EXT_TYPE_PROFILE_ECHO: u8 = 0x04;

/// Extension type: `SUPPORTED_VERSIONS` — 2–8 bytes of major versions
/// (TRANSPORT_SPEC §2.7, §3.7).
pub const EXT_TYPE_SUPPORTED_VERSIONS: u8 = 0x05;

/// Senders MUST pad `CLIENT_HELLO` to at least this many bytes via `PADDING`
/// so the response amplification factor stays bounded (TRANSPORT_SPEC §2.5).
/// Parser-side this is a SHOULD for senders; the parser itself only enforces
/// the size identity, so this constant is provided for builders.
pub const CLIENT_HELLO_MIN_PAD: usize = 1024;

/// Replay window size in packets (TRANSPORT_SPEC §3.5: 1024-entry sliding
/// window; power of two for mask arithmetic).
pub const REPLAY_WINDOW: usize = 1024;

/// Keepalive interval in seconds (TRANSPORT_SPEC §4.1: `KEEPALIVE_INTERVAL
/// = 20 s`, below common 30–60 s NAT UDP binding timeouts).
pub const KEEPALIVE_INTERVAL_SECS: u64 = 20;

/// Idle timeout in seconds: no packet exchanged for this long, keepalives
/// included, destroys state silently (TRANSPORT_SPEC §2.8, §4.1).
pub const IDLE_TIMEOUT_SECS: u64 = 90;

/// Path declared dead after 3 missed keepalives (TRANSPORT_SPEC §4.1:
/// `KEEPALIVE_TIMEOUT = 60 s`).
pub const KEEPALIVE_TIMEOUT_SECS: u64 = 60;

/// Per-session total reassembly memory cap (TRANSPORT_SPEC §2.6, §4.1:
/// `REASSEMBLY_TOTAL = 128 KiB`).
pub const REASSEMBLY_TOTAL: usize = 128 * 1024;

/// Largest fragment chunk in plaintext bytes (TRANSPORT_SPEC §2.6: chunks
/// are ≤ 1352 bytes, uniform so `frag_offset == frag_index × 1352`).
pub const FRAG_CHUNK: usize = 1352;

/// Legal `frag_total` range, inclusive: at least 2 fragments or there is no
/// fragmentation at all, at most 16 (TRANSPORT_SPEC §2.6 rule 2).
pub const FRAG_TOTAL_MIN: u8 = 2;
/// Largest legal `frag_total`: at most 16 fragments per message
/// (TRANSPORT_SPEC §2.6 rule 2).
pub const FRAG_TOTAL_MAX: u8 = 16;

/// At most this many concurrent `frag_id` groups per session before the
/// oldest incomplete group is evicted (TRANSPORT_SPEC §2.6 rule 4).
pub const MAX_CONCURRENT_FRAG_IDS: usize = 8;

/// Incomplete fragment groups are garbage-collected after this many
/// milliseconds (TRANSPORT_SPEC §2.6 rule 5: 10 s).
pub const FRAG_GC_MILLIS: u64 = 10_000;

/// Per-session reliable-plane reorder buffer capacity (TRANSPORT_SPEC §3.5:
/// out-of-order reliable packets are buffered, cap 64).
pub const RELIABLE_BUFFER: usize = 64;

/// TCP fallback frame magic: `frame_type` 0x0001 carries one whole STVP
/// packet (TRANSPORT_SPEC §4.7). Any other `frame_type` is rejected.
pub const FRAME_TYPE_STVP: u16 = 0x0001;

/// Fixed part of a TCP frame header: u16 `frame_len` + u16 `frame_type`
/// (TRANSPORT_SPEC §4.7).
pub const FRAME_HEADER_LEN: usize = 4;

/// Frame layer rejects `frame_len` of 0 or above `MAX_PACKET`
/// (TRANSPORT_SPEC §4.7: fail-closed).
pub const FRAME_LEN_MIN: usize = 1;
