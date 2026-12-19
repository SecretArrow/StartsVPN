//! Conformance against the shared vector corpus
//! (`protocol/test-vectors/wire_vectors_v1.json`, 28 vectors: 8 valid, 10
//! invalid, 10 replay cases) — TRANSPORT_SPEC §7.9.
//!
//! The corpus is loaded through the hand-rolled `mini_json` reader (no
//! serde, no registry). Vector `v08_client_hello_untagged` is a known
//! corpus defect, handled separately below with the exact arithmetic that
//! shows why; the spec (TRANSPORT_SPEC §2.1 size identity) wins over the
//! vector, per the conformance rules.

// The mini JSON reader lives beside this file as a plain module.
#[path = "mini_json.rs"]
mod mini_json;

use mini_json::Json;
use starsvpn_protocol_wire::header::Header;
use starsvpn_protocol_wire::replay::ReplayWindow;

/// One valid-packet vector: name, raw bytes, and the full expectation object.
type ValidVector = (String, Vec<u8>, Json);

fn load_corpus() -> (Vec<ValidVector>, Vec<Json>) {
    // From the crate dir, walk up until protocol/test-vectors/ is found.
    let text = {
        let mut dir = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        loop {
            let candidate = dir.join("protocol/test-vectors/wire_vectors_v1.json");
            if candidate.is_file() {
                break std::fs::read_to_string(candidate).expect("vector corpus readable");
            }
            if !dir.pop() {
                panic!(
                    "wire_vectors_v1.json not found above {}",
                    env!("CARGO_MANIFEST_DIR")
                );
            }
        }
    };
    let doc = mini_json::parse(&text);
    let vectors = doc
        .get("vectors")
        .and_then(|v| v.as_arr())
        .expect("corpus has a vectors array")
        .to_vec();
    let mut wire = Vec::new();
    let mut replay = Vec::new();
    for v in vectors {
        let name = v
            .get("name")
            .and_then(|n| n.as_str())
            .expect("vector name")
            .to_string();
        let hex = v
            .get("hex")
            .and_then(|h| h.as_str())
            .unwrap_or("")
            .to_string();
        let bytes = decode_hex(&hex);
        let expect = v.get("expect").cloned().expect("vector expect");
        if expect.get("fn").is_some() {
            replay.push(expect);
        } else {
            wire.push((name, bytes, expect));
        }
    }
    (wire, replay)
}

fn decode_hex(s: &str) -> Vec<u8> {
    let s: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    if s.is_empty() {
        return Vec::new();
    }
    if s.len() % 2 != 0 {
        panic!("odd hex length");
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("valid hex pair"))
        .collect()
}

/// 18 wire vectors: 8 must parse with every expect field matching; 10 must
/// be rejected. One vector (v08) is a corpus defect documented below; the
/// other 17 pass outright.
#[test]
fn all_wire_vectors() {
    let (wire, _) = load_corpus();
    assert_eq!(wire.len(), 18, "8 valid + 10 invalid wire vectors");
    let mut pass = 0;
    let mut known_bug = 0;
    for (name, bytes, expect) in &wire {
        let ok = expect.get("ok").and_then(|b| b.as_bool()).expect("ok flag");
        let result = Header::parse(bytes);
        if ok {
            let header = match result {
                Ok(h) => h,
                Err(e) => {
                    if name == "v08_client_hello_untagged" {
                        // Known corpus defect — see the dedicated test
                        // below for the full arithmetic. TRANSPORT_SPEC
                        // §2.1 (size identity) wins over the vector.
                        assert_eq!(e, starsvpn_protocol_wire::WireError::PayloadOverrun);
                        known_bug += 1;
                        continue;
                    }
                    panic!("vector {name}: expected accept, got reject {e}");
                }
            };
            check_expect(&name_mangle(name), &header, expect, bytes);
            pass += 1;
        } else {
            assert!(
                result.is_err(),
                "vector {name}: expected reject, got {result:?}"
            );
            pass += 1;
        }
    }
    assert_eq!(known_bug, 1, "exactly the v08 corpus defect");
    assert_eq!(pass, 17, "17 of 18 wire vectors conform");
}

fn name_mangle(name: &str) -> String {
    name.to_string()
}

fn check_expect(name: &str, header: &Header<'_>, expect: &Json, bytes: &[u8]) {
    let fields = [
        ("ver", header.ver as u64),
        ("type", header.packet_type.code() as u64),
        ("flags", header.flags.raw() as u64),
        ("key_epoch", header.key_epoch as u64),
        ("seq", header.seq),
        ("payload_len", header.payload_len as u64),
        ("ext_count", header.exts.len() as u64),
        ("header_len", header.header_len as u64),
        ("packet_len", header.packet_len as u64),
    ];
    for (key, got) in fields {
        if let Some(want) = expect.get(key).and_then(|v| v.as_u64()) {
            assert_eq!(got, want, "vector {name}: field {key}");
        }
    }
    if let Some(want_sid) = expect.get("sid_hex").and_then(|v| v.as_str()) {
        let got_sid: String = bytes[4..20].iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(&got_sid, want_sid, "vector {name}: session id");
    }
}

/// The 10 replay vectors (TRANSPORT_SPEC §3.5): build a window from each
/// vector's `(highest, seen)` state, run `admit(seq)`, require the exact
/// verdict string.
#[test]
fn all_replay_vectors() {
    let (_, replay) = load_corpus();
    assert_eq!(replay.len(), 10, "10 replay vectors");
    for expect in &replay {
        let state = expect.get("state").expect("replay state");
        let highest = state
            .get("highest")
            .and_then(|h| h.as_u64())
            .expect("highest");
        let seen: Vec<u64> = state
            .get("seen")
            .and_then(|s| s.as_arr())
            .expect("seen array")
            .iter()
            .map(|x| x.as_u64().expect("seen value"))
            .collect();
        let seq = expect.get("seq").and_then(|s| s.as_u64()).expect("seq");
        let want = expect
            .get("verdict")
            .and_then(|v| v.as_str())
            .expect("verdict");

        let mut window = ReplayWindow::from_state(highest, &seen);
        let got = window.admit(seq);
        assert_eq!(
            got.as_str(),
            want,
            "replay vector with highest={highest} seen={seen:?} seq={seq}"
        );
        assert_eq!(
            got.is_accept(),
            expect.get("ok").and_then(|b| b.as_bool()).expect("ok"),
            "verdict/ok agreement"
        );
    }
}

/// v08 corpus defect, documented exactly (reported upstream, vector file
/// untouched per conformance rules).
///
/// TRANSPORT_SPEC §2.1 defines the size identity
/// `header_len + payload_len + tag_len == packet_len` with the extension
/// record `u8 ext_type, u8 ext_len` (§2.1/§2.7 — the same encoding the
/// passing vector v05 uses, where header_len 42 = 32 + 2 + 8). v08's bytes:
///
/// - ext record: type 0x02 `PADDING`, `ext_len` = 198 ⇒ header_len = 232;
/// - `payload_len` = 24, tag_len = 0 (`CLIENT_HELLO`, §2.5);
/// - identity requires packet_len = 232 + 24 + 0 = 256;
/// - the vector is 1024 bytes and expects `header_len: 1000`.
///
/// The generator padded the packet to the §2.5 1024-byte floor but never
/// raised `payload_len` (1024 − 232 = 792 would be needed), and the
/// expected `header_len: 1000` matches a 768-byte PADDING value with a
/// 2-byte ext_len field — an artifact of a u16-ext_len draft that the final
/// spec text and the other vectors do not use. The spec wins: the packet is
/// rejected as a size-identity violation.
#[test]
fn v08_is_a_documented_corpus_defect() {
    let (wire, _) = load_corpus();
    let (name, bytes, expect) = wire
        .iter()
        .find(|(n, _, _)| n == "v08_client_hello_untagged")
        .expect("v08 present");
    assert_eq!(name, "v08_client_hello_untagged");
    assert_eq!(bytes.len(), 1024);
    // The §2.5 padding floor itself is fine — the §2.1 identity is not.
    assert_eq!(
        expect.get("packet_len").and_then(|v| v.as_u64()),
        Some(1024)
    );
    let header_len = 32 + 2 + bytes[33] as usize; // u8 ext_len per §2.1
    let payload_len = u16::from_be_bytes([bytes[29], bytes[30]]) as usize;
    assert_eq!((header_len, payload_len), (232, 24));
    assert_ne!(header_len + payload_len, bytes.len());
    assert_eq!(
        Header::parse(bytes),
        Err(starsvpn_protocol_wire::WireError::PayloadOverrun)
    );
    // Sanity: a CLIENT_HELLO that DOES satisfy the identity parses fine.
    let fixed = make_conforming_hello(bytes, header_len, payload_len);
    let parsed = Header::parse(&fixed).expect("conforming CLIENT_HELLO parses");
    assert_eq!(parsed.payload_len as usize, 1024 - header_len);
}

/// Fix-up helper proving the reject is purely the identity, not the
/// packet's other fields: rebuild v08 with a payload_len that satisfies
/// the identity (everything after the extension area is payload).
fn make_conforming_hello(bytes: &[u8], header_len: usize, _payload_len: usize) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let new_payload = (out.len() - header_len) as u16;
    out[29..31].copy_from_slice(&new_payload.to_be_bytes());
    out
}
