# StarsVPN Android Client — Privacy Design (No-Logs)

This document states, honestly and in advance of the transport being
implemented, what the Android client stores, what it sends over the network,
and what does not exist at all. It is the contract the implementation must
hold; any PR that violates a "never" line below must be rejected.

## What stays on the device (and only on the device)

| Data | Where | Lifetime |
| --- | --- | --- |
| Node directory cache (id, name, country, city, endpoint, identity key) | Room (`nodes` table) | Until cache clear / app uninstall |
| Session usage records (sessionId, nodeId, bytesIn/bytesOut, timestamps) | Room (`usage_records` table) | Until user clears usage data |
| Settings (kill switch, auto-connect, budget cap, chosen security profile) | DataStore Preferences | Until changed / uninstall |
| Identity signing key (EC P-256) | Android Keystore (StrongBox when available, TEE/software fallback) | Keystore-managed; non-exportable |
| Secret-wrapping key (AES-256-GCM) | Android Keystore | Keystore-managed; non-exportable |
| PQ session keys | Process memory only | Ephemeral; zeroized on disconnect (transport, planned) |
| Connection state | Process memory (state machine) | Never persisted |

There is no analytics SDK, no crash reporter with payload access, no ad SDK,
and no third-party telemetry in the dependency list of this client.

## What is sent over the network

When the transport is implemented, the client will send:

1. **To a relay node only**: the encrypted tunnel traffic itself, plus the
   handshake required to establish it (ML-KEM-768 encapsulation, ML-DSA-65
   signature verification material, encrypted keepalives). The node sees the
   client's source IP (by definition of IP routing) and nothing else — no
   account, no device identifier, no DNS queries in the clear.
2. **To the node directory service**: a fetch of the published node list. The
   client sends no identifier beyond the transport-layer request; there is no
   account system in the protocol.
3. **Nothing else.** No telemetry, no "phone home", no version beacon.

## What never exists

- **No account, no login, no email, no phone number.** The protocol has no
  user identity; the wallet address (future wallet feature) is a network
  identity, not a registration.
- **No connection logs.** The client does not record which sites were
  visited, which IPs were contacted, or which DNS names were resolved.
- **No traffic content storage.** Packet bytes pass through memory and are
  never written to disk.
- **No timestamps of browsing activity.** Usage records contain only
  aggregate byte counts per session for the user's own budget display, stored
  locally, never transmitted.
- **No device fingerprinting.** No advertising ID is read, no build fingerprint
  is transmitted, no persistent installation identifier is generated.
- **No third-party data sharing** — there is no third party in the code paths.
- **No location history.** The map shows node locations (directory data), never
  the user's location. The app does not request the location permission.

## Kill-switch and leak posture

- Default configuration: kill switch ON (`killSwitch = true` in DataStore).
- Fail-closed state machine: any failure, including OS VPN-permission revocation
  (`onRevoke`), routes Disconnecting → Disconnected; the notification then says
  "Disconnected — traffic is NOT protected" rather than staying silent.
- TUN routes include IPv4 `0.0.0.0/0` AND IPv6 `::/0`, so v6 traffic cannot
  silently bypass the tunnel (a classic fail-open leak).
- DNS is routed to the tunnel's own resolvers, not the system's.

## Planned features with privacy implications (disclosed, not hidden)

- Wallet + payments (STV token): when implemented, wallet data is local-first;
  on-chain operations are, by blockchain nature, public. This will be stated
  in the UI, not buried.
- Auto-connect on boot: opt-in only; the default is off because it changes
  device behavior without explicit consent.
- The ML-DSA post-quantum identity: AndroidKeyStore cannot hold ML-DSA keys
  today, so the plan is a Keystore-wrapped envelope (see `KeyVault` KDoc). The
  envelope key stays in hardware; this document will be updated if that plan
  changes.
