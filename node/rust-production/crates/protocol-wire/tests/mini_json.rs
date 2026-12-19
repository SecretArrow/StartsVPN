//! Test-only minimal JSON reader for the shared vector corpus
//! (`protocol/test-vectors/wire_vectors_v1.json`).
//!
//! The corpus is a flat JSON object of strings, numbers, booleans, arrays,
//! and nested objects — no floats, no escapes beyond `\"` `\\` `\n`, no
//! unicode gymnastics. This reader covers exactly that subset, by hand, so
//! the test suite needs neither serde nor network access. It is compiled
//! only for `#[cfg(test)]` use from integration tests via `include!`.

/// A parsed JSON value (the corpus subset).
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(u64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    /// Object member lookup.
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(members) => members.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// u64 for numbers (the corpus holds only integers, including 2^64-1
    /// which needs u64, not i64).
    pub fn as_u64(&self) -> Option<u64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Json::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&[Json]> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }
}

/// Parse a whole JSON document. Fails the test on malformed input; the
/// corpus is generated, so any parse error is a corpus bug worth failing
/// loudly about.
pub fn parse(text: &str) -> Json {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let value = parse_value(bytes, &mut pos);
    skip_ws(bytes, &mut pos);
    if pos != bytes.len() {
        panic!("trailing JSON garbage at byte {pos}");
    }
    value
}

fn skip_ws(b: &[u8], pos: &mut usize) {
    while *pos < b.len() && matches!(b[*pos], b' ' | b'\n' | b'\r' | b'\t') {
        *pos += 1;
    }
}

fn parse_value(b: &[u8], pos: &mut usize) -> Json {
    skip_ws(b, pos);
    if *pos >= b.len() {
        panic!("JSON ended mid-value");
    }
    match b[*pos] {
        b'{' => parse_object(b, pos),
        b'[' => parse_array(b, pos),
        b'"' => Json::Str(parse_string(b, pos)),
        b't' => parse_lit(b, pos, "true", Json::Bool(true)),
        b'f' => parse_lit(b, pos, "false", Json::Bool(false)),
        b'n' => parse_lit(b, pos, "null", Json::Null),
        c if c.is_ascii_digit() => parse_number(b, pos),
        other => panic!("unexpected JSON byte 0x{other:02x} at {pos}"),
    }
}

fn parse_lit(b: &[u8], pos: &mut usize, word: &str, out: Json) -> Json {
    if b.len() - *pos < word.len() || &b[*pos..*pos + word.len()] != word.as_bytes() {
        panic!("bad JSON literal at byte {pos}");
    }
    *pos += word.len();
    out
}

fn parse_number(b: &[u8], pos: &mut usize) -> Json {
    let start = *pos;
    while *pos < b.len() && b[*pos].is_ascii_digit() {
        *pos += 1;
    }
    let digits = core::str::from_utf8(&b[start..*pos]).expect("digits are ASCII");
    // u64::MAX appears in the corpus (r09), so parse as u64.
    match digits.parse::<u64>() {
        Ok(n) => Json::Num(n),
        Err(_) => panic!("JSON number out of u64 range: {digits}"),
    }
}

fn parse_string(b: &[u8], pos: &mut usize) -> String {
    // Caller guarantees b[*pos] == b'"'.
    *pos += 1;
    let mut out = String::new();
    loop {
        if *pos >= b.len() {
            panic!("unterminated JSON string");
        }
        match b[*pos] {
            b'"' => {
                *pos += 1;
                return out;
            }
            b'\\' => {
                *pos += 1;
                if *pos >= b.len() {
                    panic!("unterminated JSON escape");
                }
                match b[*pos] {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b't' => out.push('\t'),
                    b'r' => out.push('\r'),
                    other => panic!("unsupported JSON escape \\{}", other as char),
                }
                *pos += 1;
            }
            c => {
                // Corpus strings are ASCII with UTF-8 notes; pass bytes
                // through as UTF-8 (push the whole char).
                let ch_len = utf8_len(c);
                let end = *pos + ch_len;
                if end > b.len() {
                    panic!("truncated UTF-8 in JSON string");
                }
                out.push_str(core::str::from_utf8(&b[*pos..end]).expect("valid UTF-8"));
                *pos = end;
            }
        }
    }
}

fn utf8_len(first: u8) -> usize {
    if first < 0x80 {
        1
    } else if first < 0xE0 {
        2
    } else if first < 0xF0 {
        3
    } else {
        4
    }
}

fn parse_array(b: &[u8], pos: &mut usize) -> Json {
    *pos += 1; // '['
    let mut items = Vec::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b']' {
        *pos += 1;
        return Json::Arr(items);
    }
    loop {
        items.push(parse_value(b, pos));
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => {
                *pos += 1;
            }
            Some(b']') => {
                *pos += 1;
                return Json::Arr(items);
            }
            _ => panic!("bad JSON array punctuation at byte {pos}"),
        }
    }
}

fn parse_object(b: &[u8], pos: &mut usize) -> Json {
    *pos += 1; // '{'
    let mut members = Vec::new();
    skip_ws(b, pos);
    if *pos < b.len() && b[*pos] == b'}' {
        *pos += 1;
        return Json::Obj(members);
    }
    loop {
        skip_ws(b, pos);
        if b.get(*pos) != Some(&b'"') {
            panic!("JSON object key expected at byte {pos}");
        }
        let key = parse_string(b, pos);
        skip_ws(b, pos);
        if b.get(*pos) != Some(&b':') {
            panic!("JSON colon expected at byte {pos}");
        }
        *pos += 1;
        let value = parse_value(b, pos);
        members.push((key, value));
        skip_ws(b, pos);
        match b.get(*pos) {
            Some(b',') => {
                *pos += 1;
            }
            Some(b'}') => {
                *pos += 1;
                return Json::Obj(members);
            }
            _ => panic!("bad JSON object punctuation at byte {pos}"),
        }
    }
}
