//! Minimal TOML subset parser for the node config file (TRANSPORT_SPEC
//! references no config format; this crate defines its own small one).
//!
//! Supported: comments (`#`), `[section]` headers, bare or quoted keys,
//! string / integer / boolean values — one key per line. No tables of
//! tables, no arrays, no multi-line strings, no dates: the node needs a
//! handful of scalars, and a hand-rolled reader keeps the workspace at
//! zero external dependencies. Unknown keys are kept verbatim so the
//! config surface can grow without touching the parser.

use std::collections::BTreeMap;

/// One parsed config file: section name → (key → value string).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Toml {
    /// Parsed tables, including the root table under `""`.
    pub tables: BTreeMap<String, BTreeMap<String, String>>,
}

/// Parse failure, reported with the offending line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TomlError {
    /// 1-based line number in the file.
    pub line: usize,
    /// What went wrong.
    pub message: String,
}

impl std::fmt::Display for TomlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "config line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for TomlError {}

impl Toml {
    /// Parse config text.
    pub fn parse(text: &str) -> Result<Toml, TomlError> {
        let mut out = Toml::default();
        let mut section = String::new();
        out.tables.insert(String::new(), BTreeMap::new());
        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let line = strip_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
                section = name.trim().trim_matches('"').to_string();
                out.tables.entry(section.clone()).or_default();
                continue;
            }
            let (key, value) = line.split_once('=').ok_or_else(|| TomlError {
                line: line_no,
                message: "expected key = value".into(),
            })?;
            let key = unquote(key.trim());
            let value = unquote(value.trim());
            out.tables
                .entry(section.clone())
                .or_default()
                .insert(key, value);
        }
        Ok(out)
    }

    /// Get a value from the root table (or any single-section config).
    pub fn get(&self, section: &str, key: &str) -> Option<&str> {
        self.tables
            .get(section)
            .and_then(|t| t.get(key))
            .map(|v| v.as_str())
    }
}

fn strip_comment(line: &str) -> &str {
    // A '#' inside a quoted string is not a comment; scan with quote state.
    let bytes = line.as_bytes();
    let mut in_quote = false;
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'"' => in_quote = !in_quote,
            b'#' if !in_quote => return &line[..i],
            _ => {}
        }
    }
    line
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_node_config_shape() {
        let text = "# StarsVPN node\nname = \"alpha-1\"\nlisten_port = 4242\n\
                    data_dir = \"/var/lib/starsvpn\"\nlog_level = \"info\"\n\
                    security_profile = \"pq-secure\"\n\n[network]\nmtu = 1280\n";
        let t = Toml::parse(text).expect("parse");
        assert_eq!(t.get("", "name"), Some("alpha-1"));
        assert_eq!(t.get("", "listen_port"), Some("4242"));
        assert_eq!(t.get("", "log_level"), Some("info"));
        assert_eq!(t.get("network", "mtu"), Some("1280"));
    }

    #[test]
    fn comment_hash_inside_quotes_survives() {
        let text = "reason = \"not # a comment\"\nflag = true";
        let t = Toml::parse(text).expect("parse");
        assert_eq!(t.get("", "reason"), Some("not # a comment"));
        assert_eq!(t.get("", "flag"), Some("true"));
    }

    #[test]
    fn bad_line_reports_number() {
        let err = Toml::parse("a = 1\nbroken line").expect_err("must fail");
        assert_eq!(err.line, 2);
        assert!(err.message.contains("key = value"));
    }
}
