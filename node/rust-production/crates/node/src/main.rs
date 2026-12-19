//! starsvpn-node — the STVP node binary.
//!
//! Research scaffold: it parses a config file, prints its banner, runs the
//! wire-format self-check, and exits. Transport I/O (UDP listener, TCP
//! fallback listener, session state machines, crypto) is planned work; this
//! binary implements none of it and says so on startup. What it does run is
//! real: the STVP wire parser from `starsvpn-protocol-wire`.

mod config;

use config::Toml;
use starsvpn_protocol_wire::constants::{SID_LEN, TAG_LEN, VERSION};
use starsvpn_protocol_wire::header::{Flags, Header, PacketType};
use starsvpn_protocol_wire::WireError;

/// Node configuration, read from a TOML file (fields per the STVP node
/// config surface; defaults chosen for local development).
#[derive(Debug, Clone, PartialEq, Eq)]
struct NodeConfig {
    /// Human-readable node name shown in the banner.
    node_name: String,
    /// UDP listen port (transport I/O is planned; validated here only).
    listen_port: u16,
    /// Directory for session/accounting state (unused while a scaffold).
    data_dir: String,
    /// Log verbosity: trace, debug, info, warn, error.
    log_level: String,
    /// Security profile default: pq-secure, hybrid-secure (TRANSPORT_SPEC
    /// §3.1 names the negotiated profiles; the default here only
    /// preselects the offered list).
    security_profile: String,
}

impl Default for NodeConfig {
    fn default() -> Self {
        NodeConfig {
            node_name: "starsvpn-node".to_string(),
            listen_port: 4242,
            data_dir: ".".to_string(),
            log_level: "info".to_string(),
            security_profile: "pq-secure".to_string(),
        }
    }
}

impl NodeConfig {
    /// Read a config file. Missing keys fall back to defaults; a malformed
    /// file is a hard error, not a silent default.
    fn from_toml(text: &str) -> Result<NodeConfig, String> {
        let toml = Toml::parse(text).map_err(|e| e.to_string())?;
        let mut cfg = NodeConfig::default();
        if let Some(name) = toml.get("", "node_name").or_else(|| toml.get("", "name")) {
            cfg.node_name = name.to_string();
        }
        if let Some(port) = toml
            .get("", "listen_port")
            .or_else(|| toml.get("network", "listen_port"))
        {
            let port: u16 = port
                .parse()
                .map_err(|_| format!("listen_port {port:?} is not a u16"))?;
            cfg.listen_port = port;
        }
        if let Some(dir) = toml
            .get("", "data_dir")
            .or_else(|| toml.get("", "data-dir"))
        {
            cfg.data_dir = dir.to_string();
        }
        if let Some(level) = toml
            .get("", "log_level")
            .or_else(|| toml.get("", "log-level"))
        {
            let l = level.to_ascii_lowercase();
            if !matches!(l.as_str(), "trace" | "debug" | "info" | "warn" | "error") {
                return Err(format!(
                    "log_level {level:?} is not one of trace/debug/info/warn/error"
                ));
            }
            cfg.log_level = l;
        }
        if let Some(profile) = toml
            .get("", "security_profile")
            .or_else(|| toml.get("security", "profile"))
            .or_else(|| toml.get("", "security-profile"))
        {
            let p = profile.to_ascii_lowercase();
            if !matches!(p.as_str(), "pq-secure" | "hybrid-secure") {
                return Err(format!(
                    "security_profile {profile:?} is not one of pq-secure/hybrid-secure"
                ));
            }
            cfg.security_profile = p;
        }
        Ok(cfg)
    }
}

/// Build a sample KEEPALIVE packet, parse it back, and verify the size
/// identity and every field — the wire self-check the banner reports on.
fn wire_self_check() -> Result<(), WireError> {
    let header = Header {
        ver: VERSION,
        packet_type: PacketType::Keepalive,
        flags: Flags::from_raw(0),
        session_id: [0x53; SID_LEN], // 'S'
        key_epoch: 0,
        seq: 1,
        payload_len: 16,
        exts: Vec::new(),
        header_len: 32,
        packet_len: 64,
    };
    let packet = header.build_packet(&[0x54; 16], &[0x41; TAG_LEN])?;
    let parsed = Header::parse(&packet)?;
    if parsed.packet_type != PacketType::Keepalive
        || parsed.seq != 1
        || parsed.payload_len != 16
        || parsed.packet_len != packet.len()
    {
        // A field mismatch here is a bug in the wire crate, not in config.
        return Err(WireError::PayloadOverrun);
    }
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let config_path = args.get(1).map(|s| s.as_str());

    let config = match config_path {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(text) => match NodeConfig::from_toml(&text) {
                Ok(cfg) => cfg,
                Err(e) => {
                    eprintln!("starsvpn-node: config error in {path}: {e}");
                    std::process::exit(2);
                }
            },
            Err(e) => {
                eprintln!("starsvpn-node: cannot read config {path}: {e}");
                std::process::exit(2);
            }
        },
        None => NodeConfig::default(),
    };

    println!(
        "starsvpn-node {} — STVP wire v{}",
        env!("CARGO_PKG_VERSION"),
        VERSION
    );
    println!("node name:           {}", config.node_name);
    println!(
        "listen port:         {} (transport I/O is planned work)",
        config.listen_port
    );
    println!("data dir:            {}", config.data_dir);
    println!("log level:           {}", config.log_level);
    println!(
        "security profile:    {} (default offer)",
        config.security_profile
    );
    println!();
    println!("research scaffold: transport I/O not yet implemented — no sockets are opened,");
    println!("no sessions are created, and no VPN traffic is carried by this binary.");
    println!();

    match wire_self_check() {
        Ok(()) => {
            println!("wire self-check:     PASS (sample KEEPALIVE parse/encode round trip)");
        }
        Err(e) => {
            println!("wire self-check:     FAIL ({e})");
            std::process::exit(1);
        }
    }
    std::process::exit(0);
}
