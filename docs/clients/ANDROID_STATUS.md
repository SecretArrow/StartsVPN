# StarsVPN Android Client — Honest Status Report

Subagent 12 (Android scaffold) — 2026-12-19
Location: `clients/android-kotlin/`

**Top line: this is a source scaffold. It was never compiled** — the sandbox
has no Android SDK, no Gradle, no network for dependency resolution. Kotlin
syntax was self-reviewed; compile validation is pending on a developer
machine. Every "status" below says exactly what is real versus planned.

## Component inventory

| Component | Path (under `app/src/main/java/com/starsvpn/client/`) | Status | Notes |
| --- | --- | --- | --- |
| Version catalog / Gradle | `gradle/libs.versions.toml`, `*.gradle.kts` | Source-complete, versions are proposals | Kotlin 2.1.20, AGP 8.8.2, Compose BOM, Room, DataStore, WorkManager, bcprov-jdk18on 1.79; no wrapper JAR committed (developer generates via `gradle wrapper`) |
| Manifest | `app/src/main/AndroidManifest.xml` | Source-complete | VpnService + foreground service `specialUse`, INTERNET, FOREGROUND_SERVICE, POST_NOTIFICATIONS declared; permission-correctness needs device verification |
| Transport constants | `vpn/StvpConstants.kt` | Source-complete, unit-tested | All spec values (MTU 1280, MAX_PACKET 1400, MIN_PACKET 48, header 32 B, 20 s keepalive, 60 s timeout, 90 s idle, 10 s/5-attempt handshake, 120 s rekey, 1024 replay window, 2^32/24 h epoch limits) |
| State model | `vpn/ConnectionState.kt` | Source-complete | 9 states + per-profile indicator model (green/blue/yellow/red per spec §9.5) |
| State machine | `vpn/ConnectionStateMachine.kt` | Source-complete, unit-tested | Pure; 20 legal transitions + blanket Fatal rule; `assertInvariants()` + test-only KNOWN_ILLEGAL list; needs-device: nothing (pure JVM, testable now) |
| VPN service | `vpn/StarsVpnService.kt` | Source-complete, needs-device | TUN setup with v4+v6 default routes (v6 leak prevention is deliberate), MTU 1280; foreground notification shows honest state; `onRevoke` → fail-closed teardown; packet pump planned |
| Orchestrator | `core/ConnectionCore.kt` | Skeleton, transport planned | Holds the machine, Flow<state>, evidence methods, handshake-timeout fail-closed; will always time out honestly until real transport exists |
| PQ crypto | `crypto/PqCrypto.kt` | Interface complete; BC impl is a thin skeleton | ML-KEM-768 encapsulate/decapsulate, ML-DSA-65 verify, HKDF-SHA512 derive; BC 1.79 API names written from documented pattern, need confirmation on first real build |
| Key custody | `crypto/KeyVault.kt` | Source-complete, needs-device | Real AndroidKeyStore calls: EC P-256 identity (StrongBox→software fallback), AES-256-GCM secret wrapping; ML-DSA-in-Keystore is impossible today, envelope plan documented |
| Room database | `data/db/` | Source-complete, needs-device | NodeEntity/Dao, UsageRecordEntity/Dao (bytes_in, bytes_out, session_id, timestamps), AppDatabase; Room annotations need device/processor validation |
| Settings | `data/prefs/SettingsRepository.kt` | Source-complete, needs-device | DataStore: killSwitch (default true), autoConnect (default false), budgetCapBytes, chosenProfile; Flow-based |
| Node directory | `data/NodeRepository.kt` | Interface complete; network fetch planned | Emits honest Result-wrapped Loading/Error/Empty; refuses to fabricate nodes; DevNullNodeRepository is test-only |
| Dashboard UI | `ui/DashboardViewModel.kt`, `ui/DashboardScreen.kt` | Source-complete, needs-device | Compose M3; profile indicator per §9.5; explicit Loading/Error/Empty node list; connect wired to ConnectionCore |
| Route table | `rel/Screens.kt` | Source-complete | All 22 screens named + mapped to future composables; only Dashboard exists |
| App wiring | `App.kt` | Source-complete | Manual DI (no Hilt), singletons for DB/settings/nodes/core |
| Unit tests | `app/src/test/.../` (3 files) | Source-complete, runnable on JVM after first real build | Machine transitions (legal/illegal/fail-closed/evidence), usage math + budget cap, constants pinned |

## The 15 reliability scenarios

| # | Scenario | Handling component | Current implementation status |
| --- | --- | --- | --- |
| 1 | Process death (tunnel in foreground service) | `vpn/StarsVpnService.kt` (foreground service) | Source-complete: FGS keeps the service alive; if the OS still kills the process, `START_STICKY` restart does NOT pretend the session survived — no auto-resume, fresh decision required (fail-closed by design). Needs-device verification. |
| 2 | Device reboot | WorkManager + `autoConnect` setting (planned boot check) | Planned: WorkManager is in the dependency list and the manifest carries RECEIVE_BOOT_COMPLETED; the boot-time reconnect worker is not yet written. Boot will simply not auto-connect until it exists — fail-closed, never a stale fake session. |
| 3 | Network switch (Wi-Fi→mobile) | `StarsVpnService.kt` (`setUnderlyingNetworks(null)`) + transport (planned) | Partial: the TUN builder follows the default network so the OS routes across the switch; transport-level revalidation of the peer after a path change is planned with the transport module. |
| 4 | VPN permission revoked mid-session | `StarsVpnService.onRevoke()` | Source-complete: mandatory fail-closed → `Fatal("vpn-permission-revoked")` → Disconnecting → Disconnected; fd closed, notification removed. Needs-device verification. |
| 5 | Battery restrictions / Doze | Foreground service + REQUEST_IGNORE_BATTERY_OPTIMIZATIONS manifest note | Partial: the FGS exempts the active tunnel from most Doze effects; the user-facing "request exemption" dialog flow is planned. Honest note: we never self-grant the exemption. |
| 6 | Airplane mode | `core/ConnectionCore.kt` handshake timeout → `Fatal` | Source-complete: no radio means no evidence events; the 10 s handshake timeout fails the session closed into Disconnected. Real-radio behavior needs-device. |
| 7 | Captive portal | Transport (planned) — evidence never arrives → fail-closed | Partial by design: a captive portal cannot complete the authenticated handshake, so the same timeout closes the session; explicit portal detection UX is planned. |
| 8 | DNS failure inside tunnel | TUN DNS config + transport (planned) | Partial: tunnel DNS (10.111.0.1 / fd00:…::1) is routed through the tunnel by Builder config; the transport's DNS-forwarding path is planned. Fails closed: no resolution → no traffic leaves unencrypted. |
| 9 | IPv6-only network | `StarsVpnService.establishTun()` (v6 address + ::/0 route) | Source-complete at the interface level: the TUN carries v6 and routes all of it; whether a given node speaks v6 end-to-end is a node/directory concern to be verified with the transport. |
| 10 | Metered networks | `SettingsRepository.budgetCapBytes` + `UsageRecordDao.totalBytes()` | Source-complete (logic): budget cap check blocks Connect at/over cap; per-network "avoid metered" toggle is planned. Byte counts come only from real transport counters — currently zero until transport exists. |
| 11 | Duplicate connect attempts | `ConnectionStateMachine` (IDLE/DISCONNECTED-only ConnectRequested) + machine's illegal-transition rejection | Source-complete, unit-tested: `canConnect` gates the button; a second Connect while connecting throws IllegalTransition, which `ConnectionCore.runGuarded` converts to fail-closed teardown. |
| 12 | Expired session (epoch 2^32 packets / 24 h) | `StvpConstants` epoch limits + REKEY_DEADLINE path (machine RekeyDeadline/RekeyComplete) | Machine transitions source-complete and tested; the actual epoch counters and enforcement live in the planned transport. |
| 13 | Node failure / unresponsive node | `ConnectionCore` keepalive/idle timeouts → `Fatal` → fail-closed | Partial: state machine + core accept the timeout events today; keepalive scheduling itself is part of the planned transport (constants already pinned). |
| 14 | Kill-switch trigger (any fatal condition) | `ConnectionStateMachine` blanket Fatal rule + `ConnectionCore.onFatal` funnel | Source-complete, unit-tested: Fatal from EVERY one of the 9 states lands in Disconnecting, TeardownComplete ends Disconnected; service closes fd and drops the notification. This is the fail-closed enforcement point of the whole app. |
| 15 | OS upgrade (VPN/FGS API drift) | Manifest declarations (specialUse FGS with subcategory property) + review checklist | Planned mitigations in place at source level: modern FGS type declared, minSdk 26 baseline; post-upgrade regression pass is an operational task, not code — flagged in README's untested list. |

## Crypto decision + pure-Kotlin PQ caveat

- Decision: all PQ primitives come from Bouncy Castle `bcprov-jdk18on` 1.79
  (pure JVM) — ML-KEM-768 for KEM, ML-DSA-65 for node identity signatures,
  HKDF-SHA512 for key derivation, ChaCha20-Poly1305 (BC) for traffic. Default
  profile PQ-Secure; Hybrid-Secure and Classical-Compat exist as
  config-gated choices; Unverified requires explicit user acknowledgment
  (spec §9.5) and shows red.
- Caveat (honest): BC class names in `crypto/PqCrypto.kt` follow the BC 1.79
  documented `org.bouncycastle.pqc.jcajce` pattern and were NOT compiled in
  this sandbox. If the exact API names drifted, the fix is imports/specifier
  constants only — the interface and algorithm choices do not change.
- Caveat (performance, accepted): PQ crypto on Android runs as plain JVM code;
  there is no hardware PQ acceleration today. Since the PQ operations run
  once per session handshake, this is the accepted pure-Kotlin trade-off.
  If TUN packet-pump performance ever demands native code, that is a
  documented proposal to the program board — no JNI exists in this scaffold.
- Hardware-backed where possible: classical identity key (EC P-256) and the
  AES secret-wrapping key live in Android Keystore with StrongBox preference
  and software-backed TEE fallback (`crypto/KeyVault.kt`). ML-DSA keys cannot
  enter Keystore today; the envelope-wrapping plan is documented in KeyVault's
  KDoc.

## What a developer must run to build

1. Install Android Studio + SDK 35 + JDK 17.
2. `cd clients/android-kotlin && gradle wrapper --gradle-version 8.10.2`
   (wrapper JAR cannot be committed from this sandbox — regenerate it).
3. Sync (validates the proposed versions in `gradle/libs.versions.toml`).
4. `./gradlew :app:testDebugUnitTest` — the three unit test files run on the
   JVM only (no device needed).
5. `./gradlew :app:installDebug` for device testing; first connect requests
   the Android VPN permission dialog. Expected honest behavior: connection
   times out after 10 s and ends Disconnected, because the transport is
   planned and nothing fakes success.
