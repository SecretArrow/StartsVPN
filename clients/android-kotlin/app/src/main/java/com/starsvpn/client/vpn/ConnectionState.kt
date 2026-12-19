package com.starsvpn.client.vpn

import androidx.compose.ui.graphics.Color

/**
 * Security profiles defined by TRANSPORT_SPEC §"Security profiles" and §9.5.
 *
 * The profile dictates the negotiated cryptographic primitives and the color
 * the UI must show next to the connection state (spec §9.5 display rules:
 * what to surface and the acknowledgment requirement; the colors are a
 * client-side design decision — the spec mandates what must be visible,
 * not specific hues).
 * [PQ_SECURE] is the default and the only profile the client connects with
 * unless the user explicitly configures otherwise.
 *
 * @property displayName Human-readable name shown in the UI indicator.
 * @property indicatorColor The indicator color chosen by the client design
 *   (green / blue / yellow / red for the four profiles).
 * @property requiresAcknowledgment True when the profile may only be used after
 *   the user has explicitly acknowledged a warning dialog (Unverified).
 */
enum class SecurityProfile(
    val displayName: String,
    val indicatorColor: Color,
    val requiresAcknowledgment: Boolean,
) {
    /** ML-KEM-768 + ML-DSA-65, ChaCha20-Poly1305, SHA-512. DEFAULT profile. */
    PQ_SECURE("PQ-Secure", Color(0xFF2E7D32), false),

    /** PQ-Secure plus classical X25519/Ed25519ph for defense-in-depth. */
    HYBRID_SECURE("Hybrid-Secure", Color(0xFF1565C0), false),

    /** Classical-only: X25519/Ed25519ph, SHA-384. Config-gated; UI must show it as weaker (yellow). */
    CLASSICAL_COMPAT("Classical-Compat", Color(0xFFF9A825), false),

    /** Node identity could not be verified. Red indicator; requires explicit user acknowledgment per spec §9.5. */
    UNVERIFIED("Unverified", Color(0xFFC62828), true);

    companion object {
        /** The profile the app uses when the user has not chosen one. */
        val DEFAULT: SecurityProfile = PQ_SECURE
    }
}

/**
 * Connection lifecycle states of the tunnel.
 *
 * "Connected" (spec: kill-switch fail-closed section) means ALL of:
 *  1. the OS tunnel interface is up (reached [TUNNEL_UP]),
 *  2. the authenticated handshake completed ([HANDSHAKING] observed the ack), and
 *  3. the first keepalive ACK was received (the [CONNECTED] entry event).
 *
 * [CONNECTED] is reachable ONLY from [HANDSHAKING] and only via the evidence
 * event carrying tunnel-up + handshake-complete + first-keepalive-ack; the
 * state machine in [ConnectionStateMachine] enforces this.
 *
 * Terminal-ish states: [DISCONNECTING] and [DISCONNECTED]. Any failure in any
 * state must transition to [DISCONNECTING] and then [DISCONNECTED] — the app
 * must never appear "connected but unprotected" (fail-closed, spec §Kill-switch).
 */
enum class ConnectionState {
    /** Nothing has been requested yet; no tunnel resources exist. */
    IDLE,

    /** A connect request was accepted; resolving node, preparing keys. */
    ESTABLISHING,

    /** The OS VpnService.Builder.establish() returned a file descriptor. */
    TUNNEL_UP,

    /** Handshake packets are in flight (bounded by HANDSHAKE_TIMEOUT / 5 attempts). */
    HANDSHAKING,

    /** Tunnel up + handshake done + first keepalive ACK received. Traffic protected on path. */
    CONNECTED,

    /** Session keys are being renegotiated before REKEY_DEADLINE; traffic continues. */
    REKEYING,

    /** Still protected but at reduced assurance (e.g. node identity issue detected mid-session). */
    DEGRADED,

    /** Teardown in progress; all traffic is blocked by the OS kill-switch. */
    DISCONNECTING,

    /** Terminal. The previous failure reason (if any) is carried by the UI state, not here. */
    DISCONNECTED;

    companion object {
        /** States in which traffic is considered protected. */
        val PROTECTED: Set<ConnectionState> =
            setOf(CONNECTED, REKEYING, DEGRADED)
    }
}

/**
 * A single state transition, as emitted on the public Flow.
 *
 * @param from State we left.
 * @param to State we entered.
 * @param profile The security profile in effect for this session, when known;
 *   `null` before a session context exists.
 * @param reason Optional short machine-readable reason code (e.g. "onRevoke",
 *   "handshakeTimeout", "idleTimeout"). Never contains user-facing prose.
 */
data class Transition(
    val from: ConnectionState,
    val to: ConnectionState,
    val profile: SecurityProfile?,
    val reason: String? = null,
)
