# StarsVPN Android Client (Pure Kotlin)

**Status: SOURCE SCAFFOLD — NOT BUILDABLE IN THIS SANDBOX.**
This sandbox has no Android SDK, no Gradle distribution, and no network access
to Google Maven / Maven Central. Nothing here was compiled; Kotlin syntax was
self-reviewed only, and compile validation is pending on a developer machine.

## What this is

A pure-Kotlin Android client scaffold for the StarsVPN decentralized
post-quantum VPN network. Stack (per the program directive):

- Kotlin 2.1.x, Jetpack Compose (Material 3)
- `VpnService` + foreground service (special-use type)
- Room, DataStore Preferences, WorkManager
- Android Keystore for key custody (StrongBox where available)
- Coroutines + Flow everywhere; sealed interfaces + exhaustive `when`
- Bouncy Castle `bcprov-jdk18on` 1.79 for PQ crypto (ML-KEM-768, ML-DSA-65)
- No Flutter, no React Native, no WebView main UI, no Rust JNI engine, no C++
- Package `com.starsvpn.client`, `minSdk 26`, `compileSdk 35`
- Hand-rolled DI in `App` (no Hilt, deliberately, to keep the scaffold light)

## Honesty rules baked into the code

- The app NEVER displays "Connected" unless the state machine is in
  `CONNECTED`, which is reachable only via all three evidence events
  (tunnel up + authenticated handshake + first keepalive ACK — spec).
- Repositories expose explicit `Loading` / `Error` / `Empty` states only.
- No fake node lists, no invented balances, no simulated traffic counters.
- The crypto methods that are not yet implemented throw
  `NotImplementedError("Planned: …")` rather than returning fabricated results.
- `DevNullNodeRepository` is the ONLY non-network node source and exists
  solely for tests; it must never be wired into a build (KDoc guard note).

## Component status (honest)

| Component | Status |
| --- | --- |
| `vpn/StvpConstants.kt` | Source-complete; pinned by unit test |
| `vpn/ConnectionState.kt` | Source-complete |
| `vpn/ConnectionStateMachine.kt` | Source-complete; exhaustive unit tests |
| `vpn/StarsVpnService.kt` | Source-complete; TUN setup + fail-closed paths; packet pump planned |
| `core/ConnectionCore.kt` | Orchestrator skeleton; transport I/O planned (documented in KDoc) |
| `crypto/PqCrypto.kt` | Interface complete; BC impl names need confirmation on real build |
| `crypto/KeyVault.kt` | Source-complete, real Keystore API calls |
| `data/db/*` | Source-complete (Room) |
| `data/prefs/SettingsRepository.kt` | Source-complete (DataStore) |
| `data/NodeRepository.kt` | Interface + honest failure-emitting real impl; network fetch planned |
| `ui/Dashboard*` | Source-complete Compose UI with honest states |
| `rel/Screens.kt` | Route table for all 22 screens; only Dashboard composable exists |

## What is explicitly untested / unverified

1. All of it compiles — no compiler ran in this sandbox.
2. Bouncy Castle class/specifier names (`org.bouncycastle.pqc.jcajce...`) were
   written from the BC 1.79 documented API pattern; if names drifted, only
   imports/specifier constants need fixing, not the design.
3. Room schema correctness (annotations compile + migrations) — needs a device.
4. VpnService route/DNS behavior across OEM variants — needs a device.
5. Keystore StrongBox fallback on real hardware — needs a device.
6. Compose layout at various sizes — needs a device or emulator.
7. Gradle version catalog resolution (all versions are proposals).
8. The transport itself (handshake wire format, framing, keepalives) is not
   implemented at all — it is planned, as documented in the KDoc of
   `ConnectionCore` and `PqCrypto`.

## Gradle wrapper notice

**No binary wrapper JAR is committed from this sandbox** (it cannot be
generated here, and committing binaries from untrusted environments is bad
practice). A developer must generate it locally on first sync:

```bash
# one time, with a local Gradle 8.x installed:
cd clients/android-kotlin
gradle wrapper --gradle-version 8.10.2   # version proposal; must be AGP-8.8-compatible
```

Then use `./gradlew` for everything.

## Developer build steps

1. Install Android Studio (Ladybug or newer) with SDK 35 and JDK 17.
2. Open `clients/android-kotlin/` as the project root.
3. Generate the wrapper (see above) — or let Android Studio offer it on sync.
4. Sync: all versions in `gradle/libs.versions.toml` are proposals and will be
   resolved/validated on this first sync.
5. Run the unit tests (they are JVM-only, no device needed):

```bash
./gradlew :app:testDebugUnitTest
```

6. To install on a device: `./gradlew :app:installDebug`, grant VPN permission
   on first connect, and expect the connection to time out honestly (the
   transport is planned — see above) and end in Disconnected, never a fake
   "Connected".

## Repository layout

```
clients/android-kotlin/
├── settings.gradle.kts, build.gradle.kts, gradle/libs.versions.toml
└── app/
    ├── build.gradle.kts
    ├── src/main/AndroidManifest.xml
    ├── src/main/java/com/starsvpn/client/
    │   ├── App.kt                      manual DI wiring
    │   ├── vpn/                        constants, states, machine, VpnService
    │   ├── core/                       ConnectionCore orchestrator
    │   ├── crypto/                     PqCrypto interface + BC impl, KeyVault
    │   ├── data/                       NodeRepository
    │   │   ├── db/                     Room entities, DAOs, AppDatabase
    │   │   └── prefs/                  SettingsRepository (DataStore)
    │   ├── ui/                         DashboardScreen, DashboardViewModel, MainActivity
    │   └── rel/                        Screens route table (22 screens)
    └── src/test/java/com/starsvpn/client/
        ├── ConnectionStateMachineTest.kt
        ├── StvpConstantsTest.kt
        └── UsageMathTest.kt
```
