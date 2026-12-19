// Interop harness for the STVP Rattle PoC — test tooling only, NOT production,
// NOT verified. Feeds the JSON vector corpus to the compiled Rattle
// executable (or, for cross-checking, to any binary speaking the same line
// protocol).
//
// Line protocol (one vector per line, answers on stdout):
//   P <hex>        parse a packet. Answers
//                  "P <ver> <type> <flags> <sid_hex> <key_epoch> <seq>
//                   <payload_len> <ext_count> <header_len> <packet_len>"
//                  on success, or "P - <reason>" on reject.
//   W <highest> <seen-count> <s1> .. <sN> <seq>
//                  replay-window check against state (highest, {seen});
//                  answers "W <verdict>" where verdict is one of
//                  accept_slide | accept_mark | reject_replay | reject_stale.
//
// Usage: cargo run --release -- --vectors <corpus.json> --binary <parser>
// Exit status 0 and "CORPUS MATCHED" iff every vector matched its expect block.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[derive(Debug, serde::Deserialize)]
struct Corpus {
    vectors: Vec<Vector>,
}

#[derive(Debug, serde::Deserialize)]
struct Vector {
    name: String,
    #[serde(default)]
    hex: String,
    expect: serde_json::Value,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut vectors_path = String::new();
    let mut binary = String::new();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--vectors" => vectors_path = args.next().expect("--vectors needs a path"),
            "--binary" => binary = args.next().expect("--binary needs a path"),
            other => panic!("unknown argument {other}"),
        }
    }
    assert!(!vectors_path.is_empty() && !binary.is_empty(), "see header comment for usage");

    let corpus: Corpus =
        serde_json::from_reader(std::fs::File::open(&vectors_path).expect("open vectors"))
            .expect("parse vectors JSON");

    let mut child = Command::new(&binary)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn parser binary");
    let mut stdin = child.stdin.take().expect("stdin");
    let stdout = child.stdout.take().expect("stdout");
    let mut reader = BufReader::new(stdout);

    let mut pass = 0;
    let mut fail = 0;
    for v in &corpus.vectors {
        let expect = &v.expect;
        let answer = if expect.get("fn").is_some() {
            // Replay-window pure-function vector.
            let state = expect.get("state").expect("replay vector has state");
            let highest = state["highest"].as_u64().expect("highest");
            let seen: Vec<u64> = state["seen"].as_array().expect("seen array")
                .iter().map(|x| x.as_u64().expect("seen u64")).collect();
            let seq = expect["seq"].as_u64().expect("seq");
            let mut line = format!("W {highest} {}", seen.len());
            for s in &seen {
                line.push(' ');
                line.push_str(&s.to_string());
            }
            line.push(' ');
            line.push_str(&seq.to_string());
            line.push('\n');
            stdin.write_all(line.as_bytes()).expect("write");
            read_answer(&mut reader)
        } else {
            // Wire-packet vector.
            let line = format!("P {}\n", v.hex);
            stdin.write_all(line.as_bytes()).expect("write");
            read_answer(&mut reader)
        };
        let matched = check(&answer, expect);
        if matched {
            pass += 1;
        } else {
            fail += 1;
            println!("FAIL {}: expected {:?} got {:?}", v.name, expect, answer.trim());
        }
    }
    drop(stdin);
    let _ = child.wait();
    println!("{}/{} vectors matched ({} failed)", pass, corpus.vectors.len(), fail);
    if fail == 0 { println!("CORPUS MATCHED") } else { std::process::exit(1) };
}

fn read_answer(reader: &mut BufReader<std::process::ChildStdout>) -> String {
    let mut answer = String::new();
    reader.read_line(&mut answer).expect("read answer");
    answer
}

fn check(answer: &str, expect: &serde_json::Value) -> bool {
    let a = answer.trim();
    if expect.get("fn").is_some() {
        let want = expect["verdict"].as_str().expect("verdict");
        return a.strip_prefix("W ").map(|rest| rest == want).unwrap_or(false);
    }
    let ok = expect["ok"].as_bool().expect("ok");
    let parts: Vec<&str> = a.split_whitespace().collect();
    if parts.first() != Some(&"P") {
        return false;
    }
    if !ok {
        // Reject answer: "P - <reason>".
        return parts.len() >= 2 && parts[1] == "-";
    }
    if parts.len() != 11 {
        return false;
    }
    // ver type flags sid_hex key_epoch seq payload_len ext_count header_len packet_len
    let names = ["ver", "type", "flags", "sid_hex", "key_epoch", "seq",
                 "payload_len", "ext_count", "header_len", "packet_len"];
    for (i, name) in names.iter().enumerate() {
        if let Some(want) = expect.get(*name) {
            let got = parts[i + 1];
            let want_s = match want {
                serde_json::Value::Number(n) => n.to_string(),
                serde_json::Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            if got != want_s {
                return false;
            }
        }
    }
    true
}
