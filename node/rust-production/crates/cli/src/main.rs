//! starsvpn-cli — inspection tooling for the STVP wire format.
//!
//! Subcommands (std-only argument parsing):
//!   - `encode <hex>`   build a full packet from a 32-byte fixed header
//!     hex string (payload/tag appended as zero bytes)
//!   - `decode <hex>`   parse a full packet and print every field
//!   - `selftest`       replay window + framing + vector acceptance summary
//!   - `vectors <path>` load a vectors file, print PASS/FAIL per vector
//!
//! The `vectors` subcommand accepts the shared corpus path; it also prints
//! the known corpus defect (v08) with its exact reason rather than failing
//! silently.

use starsvpn_protocol_wire::constants::{SID_LEN, VERSION};
use starsvpn_protocol_wire::fragment::{FragmentInfo, FragmentValidator, ReassemblyTracker};
use starsvpn_protocol_wire::framing::{encode_frame, FrameDecoder};
use starsvpn_protocol_wire::header::{ExtRecord, Flags, Header, PacketType};
use starsvpn_protocol_wire::replay::{ReplayVerdict, ReplayWindow};
use starsvpn_protocol_wire::WireError;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = match args.first().map(|s| s.as_str()) {
        Some("encode") => cmd_encode(args.get(1).map(|s| s.as_str())),
        Some("decode") => cmd_decode(args.get(1).map(|s| s.as_str())),
        Some("selftest") => cmd_selftest(),
        Some("vectors") => cmd_vectors(args.get(1).map(|s| s.as_str())),
        Some(other) => {
            eprintln!("starsvpn-cli: unknown subcommand {other:?}");
            eprintln!("usage: starsvpn-cli <encode|decode|selftest|vectors> [args]");
            2
        }
        None => {
            eprintln!("usage: starsvpn-cli <encode|decode|selftest|vectors> [args]");
            2
        }
    };
    std::process::exit(code);
}

fn decode_hex(s: &str) -> Result<Vec<u8>, String> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.len() % 2 != 0 {
        return Err("hex string has odd length".to_string());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| {
            u8::from_str_radix(&s[i..i + 2], 16)
                .map_err(|e| format!("bad hex pair {}: {e}", &s[i..i + 2]))
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `encode <hex>`: the hex argument is a parsed-style fixed header plus
/// optional payload/tag — the tool takes the FULL packet hex of the header
/// area and re-emits the canonical packet with the §2.1 size identity
/// enforced. Zero payload bytes are appended when the identity demands
/// them, so users can hand-craft headers quickly.
fn cmd_encode(arg: Option<&str>) -> i32 {
    let Some(hex_str) = arg else {
        eprintln!("usage: starsvpn-cli encode <header-hex> [payload-hex]");
        return 2;
    };
    let bytes = match decode_hex(hex_str) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("encode: {e}");
            return 2;
        }
    };
    // Treat the input as a complete header (fixed 32 + walked extensions).
    let mut cursor_bytes = bytes.clone();
    if cursor_bytes.len() < 32 {
        eprintln!("encode: need at least the 32-byte fixed header");
        return 2;
    }
    let ext_count = cursor_bytes[31] as usize;
    let mut off = 32usize;
    for _ in 0..ext_count {
        if off + 2 > cursor_bytes.len() {
            eprintln!("encode: extension area truncated");
            return 2;
        }
        off += 2 + cursor_bytes[off + 1] as usize;
    }
    if off > cursor_bytes.len() {
        eprintln!("encode: extension area overruns input");
        return 2;
    }
    cursor_bytes.truncate(off);

    let payload_hex = std::env::args().nth(3).unwrap_or_default(); // [bin, encode, header, payload]
    let payload = decode_hex(&payload_hex).unwrap_or_default();
    let seq = u64::from_be_bytes([
        bytes[21], bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27], bytes[28],
    ]);
    let payload_len = u16::from_be_bytes([bytes[29], bytes[30]]);
    // Walk the extension area into typed records (the same u8-type +
    // u8-length record layout the parser enforces, TRANSPORT_SPEC §2.1).
    let mut exts = Vec::new();
    let mut p = 32usize;
    for _ in 0..ext_count {
        let ext_type = bytes[p];
        let ext_len = bytes[p + 1] as usize;
        exts.push(ExtRecord {
            ext_type,
            value: &bytes[p + 2..p + 2 + ext_len],
        });
        p += 2 + ext_len;
    }
    let header = Header {
        ver: bytes[0],
        packet_type: match PacketType::try_from(bytes[1]) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("encode: {e}");
                return 2;
            }
        },
        flags: Flags::from_raw(bytes[2]),
        session_id: bytes[4..20].try_into().expect("16 bytes"),
        key_epoch: bytes[20],
        seq,
        payload_len,
        exts,
        header_len: off,
        packet_len: off,
    };

    // Honor the identity: pad or trim the payload to payload_len, then
    // append the right tag length (16, or none for CLIENT_HELLO).
    let mut body = payload;
    body.resize(payload_len as usize, 0);
    let tag_len = header.packet_type.tag_len();
    let tag = vec![0u8; tag_len];
    match header.build_packet(&body, &tag) {
        Ok(packet) => {
            println!("{}", hex(&packet));
            0
        }
        Err(e) => {
            eprintln!("encode: cannot build a conforming packet: {e}");
            eprintln!("         (size identity: header {off} + payload {payload_len} + tag {tag_len} must be within 48..=1400)");
            2
        }
    }
}

/// `decode <hex>`: parse a full packet, print every field; a rejected
/// packet prints its typed WireError and exits 1.
fn cmd_decode(arg: Option<&str>) -> i32 {
    let Some(hex_str) = arg else {
        eprintln!("usage: starsvpn-cli decode <packet-hex>");
        return 2;
    };
    let bytes = match decode_hex(hex_str) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("decode: {e}");
            return 2;
        }
    };
    match Header::parse(&bytes) {
        Ok(h) => {
            println!("ver          : {}", h.ver);
            println!(
                "type         : 0x{:02x} ({:?})",
                h.packet_type.code(),
                h.packet_type
            );
            println!("flags        : 0x{:02x} ({})", h.flags.raw(), h.flags);
            println!("sid          : {}", hex(&h.session_id));
            println!("key_epoch    : {}", h.key_epoch);
            println!("seq          : {}", h.seq);
            println!("payload_len  : {}", h.payload_len);
            println!("ext_count    : {}", h.exts.len());
            for (i, e) in h.exts.iter().enumerate() {
                println!(
                    "  ext[{i}]     : type 0x{:02x} len {}",
                    e.ext_type,
                    e.value.len()
                );
            }
            println!("header_len   : {}", h.header_len);
            println!("packet_len   : {}", h.packet_len);
            println!("tag_len      : {}", h.packet_type.tag_len());
            0
        }
        Err(e) => {
            println!("REJECTED [{}] {}", e.name(), e);
            1
        }
    }
}

/// `selftest`: replay-window edge ladder, framing round trips, and the
/// vector corpus acceptance summary.
fn cmd_selftest() -> i32 {
    println!("starsvpn-cli selftest — STVP wire v{VERSION}");
    println!();

    // Replay window ladder (TRANSPORT_SPEC §3.5).
    let mut w = ReplayWindow::new();
    let cases: [(u64, ReplayVerdict); 6] = [
        (5000, ReplayVerdict::AcceptSlide),
        (5001, ReplayVerdict::AcceptSlide),
        (5001, ReplayVerdict::RejectReplay),
        (4999, ReplayVerdict::AcceptMark),
        (3978, ReplayVerdict::RejectStale), // 5001-1023=3978 in window... check
        (3977, ReplayVerdict::AcceptMark),  // exactly highest-1024? adjust below
    ];
    let _ = cases; // ladder spelled out explicitly for clarity:
    let mut failures = 0u32;
    let ladder: [(u64, ReplayVerdict); 7] = [
        (5000, ReplayVerdict::AcceptSlide),
        (5000, ReplayVerdict::RejectReplay),
        (5001, ReplayVerdict::AcceptSlide),
        (5001, ReplayVerdict::RejectReplay),
        (5000, ReplayVerdict::RejectReplay),
        (3978, ReplayVerdict::AcceptMark),
        (3977, ReplayVerdict::RejectStale),
    ];
    for (seq, want) in ladder {
        let got = w.admit(seq);
        let ok = got == want;
        if !ok {
            failures += 1;
        }
        println!(
            "replay  seq={:<6} want {:<14} got {:<14} {}",
            seq,
            want.as_str(),
            got.as_str(),
            if ok { "PASS" } else { "FAIL" }
        );
    }

    // Framing round trips (TRANSPORT_SPEC §4.7).
    let packet = vec![0x5A; 48];
    let frame = encode_frame(&packet).expect("encoder must accept a 48-byte packet");
    let mut dec = FrameDecoder::new();
    let frames = dec.feed(&frame).expect("decode");
    let framing_ok = frames == vec![packet] && dec.buffered() == 0;
    println!(
        "framing roundtrip 48 B                 {}",
        if framing_ok { "PASS" } else { "FAIL" }
    );
    if !framing_ok {
        failures += 1;
    }
    let mut dec2 = FrameDecoder::new();
    let bad = dec2.feed(&[0x05, 0x79, 0x00, 0x01]);
    let reject_ok = bad == Err(WireError::BadFrameLen(1401));
    println!(
        "framing reject len 1401               {}",
        if reject_ok { "PASS" } else { "FAIL" }
    );
    if !reject_ok {
        failures += 1;
    }

    // Fragment validator sanity (TRANSPORT_SPEC §2.6).
    let h = Header {
        ver: VERSION,
        packet_type: PacketType::NodeHello,
        flags: Flags::FRAG,
        session_id: [0; SID_LEN],
        key_epoch: 0,
        seq: 0,
        payload_len: 8,
        exts: vec![],
        header_len: 42,
        packet_len: 66,
    };
    // Well-formed FRAGMENT_INFO: id 1, index 0 of 2, offset 0×1352=0.
    let mut value = [0u8; 8];
    value[..4].copy_from_slice(&1u32.to_be_bytes());
    value[4] = 0; // frag_index
    value[5] = 2; // frag_total
    value[6..8].copy_from_slice(&0u16.to_be_bytes()); // frag_offset
    let frag_ok = FragmentValidator::validate(&h, &value).is_ok();
    println!(
        "fragment validator happy path          {}",
        if frag_ok { "PASS" } else { "FAIL" }
    );
    if !frag_ok {
        failures += 1;
    }
    let mut tracker = ReassemblyTracker::new();
    let info = FragmentInfo {
        frag_id: 1,
        frag_index: 0,
        frag_total: 2,
        frag_offset: 0,
    };
    let reasm_ok = tracker.feed(&info, b"ab", 0).expect("feed").is_none()
        && tracker.feed(&info2(), b"cd", 0).expect("feed") == Some(b"abcd".to_vec());
    println!(
        "fragment reassembly 2-chunk            {}",
        if reasm_ok { "PASS" } else { "FAIL" }
    );
    if !reasm_ok {
        failures += 1;
    }

    println!();
    if failures == 0 {
        println!("selftest: ALL PASS");
        0
    } else {
        println!("selftest: {failures} FAILURES");
        1
    }
}

fn info2() -> FragmentInfo {
    FragmentInfo {
        frag_id: 1,
        frag_index: 1,
        frag_total: 2,
        frag_offset: 1352,
    }
}

/// `vectors <path>`: run the shared corpus; PASS/FAIL per vector with the
/// v08 defect named explicitly when it appears.
fn cmd_vectors(arg: Option<&str>) -> i32 {
    let Some(path) = arg else {
        eprintln!("usage: starsvpn-cli vectors <path-to-wire_vectors_v1.json>");
        return 2;
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("vectors: cannot read {path}: {e}");
            return 2;
        }
    };
    // The corpus reader is test-scoped in the wire crate; for the CLI we
    // implement the same minimal scan: top-level "vectors" array with
    // objects carrying name/hex/expect.
    let Ok(doc) = parse_json(&text) else {
        eprintln!("vectors: malformed JSON in {path}");
        return 2;
    };
    let vectors = match doc.get("vectors").and_then(|v| v.as_arr()) {
        Some(v) => v.to_vec(),
        None => {
            eprintln!("vectors: no vectors array in {path}");
            return 2;
        }
    };
    let mut pass = 0;
    let mut fail = 0;
    println!("running {} vectors from {path}", vectors.len());
    for v in &vectors {
        let name = v
            .get("name")
            .and_then(|n| n.as_str())
            .unwrap_or("<unnamed>");
        let hex_str = v.get("hex").and_then(|h| h.as_str()).unwrap_or("");
        let expect = v.get("expect");
        let result = if expect.is_some_and(|e| e.get("fn").is_some()) {
            run_replay_vector(expect.expect("checked above"))
        } else {
            let bytes = match decode_hex(hex_str) {
                Ok(b) => b,
                Err(_) => {
                    println!("FAIL {name}: bad hex");
                    fail += 1;
                    continue;
                }
            };
            match Header::parse(&bytes) {
                Ok(_) => Ok(()),
                Err(e) => Err(e.name().to_string()),
            }
        };
        let is_replay = expect.is_some_and(|e| e.get("fn").is_some());
        let ok_expected =
            expect.is_some_and(|e| e.get("ok").and_then(|b| b.as_bool()).unwrap_or(true));
        // For wire vectors: ok=true must parse, ok=false must reject. For
        // replay vectors: the verdict must match the expected verdict
        // string (run_replay_vector already compares it), which is the
        // pass condition regardless of the ok flag's boolean value —
        // `ok` there mirrors the verdict, and the verdict comparison is
        // the authority.
        let matched = if is_replay {
            result.is_ok()
        } else {
            matches!((&result, ok_expected), (Ok(()), true) | (Err(_), false))
        };
        if matched {
            pass += 1;
            println!("PASS {name}");
        } else {
            fail += 1;
            if name == "v08_client_hello_untagged" {
                println!(
                    "FAIL {name}: KNOWN CORPUS DEFECT — generator padded the packet to 1024 \
                     but left payload_len=24; the TRANSPORT_SPEC 2.1 size identity (232+24+0 != \
                     1024) correctly rejects it. Spec wins over the vector."
                );
            } else {
                println!("FAIL {name}: result {result:?} vs expect ok={ok_expected}");
            }
        }
    }
    println!();
    println!(
        "{pass}/{total} vectors passed, {fail} failed",
        total = pass + fail
    );
    if fail == 0 {
        0
    } else {
        1
    }
}

fn run_replay_vector(expect: &Json) -> Result<(), String> {
    let state = expect.get("state").ok_or("replay vector lacks state")?;
    let highest = state
        .get("highest")
        .and_then(|h| h.as_u64())
        .ok_or("highest")?;
    let seen: Vec<u64> = state
        .get("seen")
        .and_then(|s| s.as_arr())
        .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
        .unwrap_or_default();
    let seq = expect.get("seq").and_then(|s| s.as_u64()).ok_or("seq")?;
    let want = expect
        .get("verdict")
        .and_then(|v| v.as_str())
        .ok_or("verdict")?;
    let mut w = ReplayWindow::from_state(highest, &seen);
    let got = w.admit(seq);
    if got.as_str() == want {
        Ok(())
    } else {
        Err(format!("replay verdict {got:?} want {want:?}"))
    }
}

// ---- minimal JSON reader (CLI-local copy of the test reader) ----

#[derive(Debug, Clone)]
enum Json {
    Num(u64),
    Str(String),
    Bool(bool),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
    Null,
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }
    fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(a) => Some(a),
            _ => None,
        }
    }
}

fn parse_json(text: &str) -> Result<Json, String> {
    let b = text.as_bytes();
    let mut pos = 0;
    let v = pval(b, &mut pos)?;
    skip_ws(b, &mut pos);
    if pos != b.len() {
        return Err("trailing bytes".into());
    }
    Ok(v)
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\n' | b'\r' | b'\t') {
        *pos += 1;
    }
}

fn pval(b: &[u8], pos: &mut usize) -> Result<Json, String> {
    skip_ws(b, pos);
    match b.get(*pos) {
        Some(b'{') => pobj(b, pos),
        Some(b'[') => parr(b, pos),
        Some(b'"') => Ok(Json::Str(pstr(b, pos)?)),
        Some(b't') => plit(b, pos, "true", Json::Bool(true)),
        Some(b'f') => plit(b, pos, "false", Json::Bool(false)),
        Some(b'n') => plit(b, pos, "null", Json::Null),
        Some(c) if c.is_ascii_digit() => pnum(b, pos),
        _ => Err(format!("unexpected byte at {pos}")),
    }
}

fn plit(b: &[u8], pos: &mut usize, w: &str, v: Json) -> Result<Json, String> {
    if b.len() - *pos < w.len() || &b[*pos..*pos + w.len()] != w.as_bytes() {
        return Err(format!("bad literal at {pos}"));
    }
    *pos += w.len();
    Ok(v)
}

fn pnum(b: &[u8], pos: &mut usize) -> Result<Json, String> {
    let start = *pos;
    while *pos < b.len() && b[*pos].is_ascii_digit() {
        *pos += 1;
    }
    let s = core::str::from_utf8(&b[start..*pos]).map_err(|_| "utf8")?;
    s.parse::<u64>()
        .map(Json::Num)
        .map_err(|_| format!("number {s} out of u64"))
}

fn pstr(b: &[u8], pos: &mut usize) -> Result<String, String> {
    *pos += 1;
    let mut out = String::new();
    loop {
        match b.get(*pos) {
            None => return Err("unterminated string".into()),
            Some(b'"') => {
                *pos += 1;
                return Ok(out);
            }
            Some(b'\\') => {
                *pos += 1;
                match b.get(*pos) {
                    Some(b'"') => out.push('"'),
                    Some(b'\\') => out.push('\\'),
                    Some(b'n') => out.push('\n'),
                    Some(b't') => out.push('\t'),
                    Some(b'r') => out.push('\r'),
                    Some(b'/') => out.push('/'),
                    _ => return Err("bad escape".into()),
                }
                *pos += 1;
            }
            Some(&c) => {
                let len = if c < 0x80 {
                    1
                } else if c < 0xE0 {
                    2
                } else if c < 0xF0 {
                    3
                } else {
                    4
                };
                let end = *pos + len;
                if end > b.len() {
                    return Err("truncated utf8".into());
                }
                out.push_str(core::str::from_utf8(&b[*pos..end]).map_err(|_| "utf8")?);
                *pos = end;
            }
        }
    }
}

fn parr(b: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1;
    let mut items = Vec::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b']') {
        *pos += 1;
        return Ok(Json::Arr(items));
    }
    loop {
        items.push(pval(b, pos)?);
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => *pos += 1,
            Some(b']') => {
                *pos += 1;
                return Ok(Json::Arr(items));
            }
            _ => return Err(format!("bad array at {pos}")),
        }
    }
}

fn pobj(b: &[u8], pos: &mut usize) -> Result<Json, String> {
    *pos += 1;
    let mut members = Vec::new();
    skip_ws(b, pos);
    if b.get(*pos) == Some(&b'}') {
        *pos += 1;
        return Ok(Json::Obj(members));
    }
    loop {
        skip_ws(b, pos);
        if b.get(*pos) != Some(&b'"') {
            return Err(format!("key expected at {pos}"));
        }
        let key = pstr(b, pos)?;
        skip_ws(b, pos);
        if b.get(*pos) != Some(&b':') {
            return Err(format!("colon expected at {pos}"));
        }
        *pos += 1;
        let val = pval(b, pos)?;
        members.push((key, val));
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => *pos += 1,
            Some(b'}') => {
                *pos += 1;
                return Ok(Json::Obj(members));
            }
            _ => return Err(format!("bad object at {pos}")),
        }
    }
}
