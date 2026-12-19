package com.starsvpn.client.vpn

import com.starsvpn.client.core.ConnectionCore

/**
 * Pure, side-effect-free connection state machine for the StarsVPN tunnel.
 *
 * The machine owns nothing but the current [ConnectionState] and the session's
 * [SecurityProfile]; all I/O lives in [ConnectionCore] / [StarsVpnService].
 * It is deliberately synchronous and deterministic so it can be exhaustively
 * unit-tested without Android.
 *
 * ## Transition table (legal transitions only; everything else is rejected)
 *
 * ```
 * from            event                          to
 * ────────────────────────────────────────────────────────────────
 * IDLE            ConnectRequested           ->  ESTABLISHING
 * ESTABLISHING    TunnelUp                   ->  TUNNEL_UP
 * ESTABLISHING    Fatal                      ->  DISCONNECTING   (fail-closed)
 * TUNNEL_UP       HandshakeStarted           ->  HANDSHAKING
 * TUNNEL_UP       Fatal                      ->  DISCONNECTING   (fail-closed)
 * HANDSHAKING     ConnectionEvidence        ->  CONNECTED       (tunnel-up AND
 *                                                     handshake-complete AND
 *                                                     first-keepalive-ack, spec)
 * HANDSHAKING     Fatal                      ->  DISCONNECTING   (fail-closed)
 * CONNECTED       RekeyDeadline             ->  REKEYING
 * CONNECTED       DegradedDetected          ->  DEGRADED
 * CONNECTED       DisconnectRequested       ->  DISCONNECTING
 * CONNECTED       Fatal                      ->  DISCONNECTING   (fail-closed)
 * REKEYING        RekeyComplete             ->  CONNECTED
 * REKEYING        Fatal                      ->  DISCONNECTING   (fail-closed)
 * DEGRADED        RekeyComplete             ->  CONNECTED        (recovery path)
 * DEGRADED        DisconnectRequested       ->  DISCONNECTING
 * DEGRADED        Fatal                      ->  DISCONNECTING   (fail-closed)
 * DISCONNECTING   TeardownComplete           ->  DISCONNECTED
 * DISCONNECTED    ConnectRequested           ->  ESTABLISHING      (fresh session)
 * ```
 *
 * 20 legal transitions in total. Note what is NOT legal, by design:
 *  - CONNECTED is reachable only from HANDSHAKING, and only via
 *    [Event.ConnectionEvidence], which requires all three proofs at once
 *    (tunnel up, handshake complete, first keepalive ACK). There is no
 *    shortcut from TUNNEL_UP, ESTABLISHING, IDLE, or anywhere else.
 *  - No event other than TeardownComplete leaves DISCONNECTING, and no
 *    protected-state event exists that could silently leave traffic flowing —
 *    every [Event.Fatal] from any state lands in DISCONNECTING (fail-closed,
 *    spec §Kill-switch: any failure state must end Disconnecting→Disconnected,
 *    never silently unprotected).
 *  - Rekey/degrade events from non-CONNECTED states are illegal; they indicate
 *    a bug in the core and are rejected (and thus visible in tests/logs).
 */
class ConnectionStateMachine(initialState: ConnectionState = ConnectionState.IDLE) {

    /** Events that can be offered to the machine. Sealed so `when` is exhaustive. */
    sealed interface Event {
        /** User (or auto-connect) asked to connect. */
        data object ConnectRequested : Event

        /** VpnService.Builder.establish() returned a valid fd. */
        data object TunnelUp : Event

        /** Handshake packets started flowing after tunnel-up. */
        data object HandshakeStarted : Event

        /**
         * The three required proofs of a protected session, delivered together:
         * tunnel interface up AND authenticated handshake completed AND first
         * keepalive ACK received. This is the ONLY route into CONNECTED.
         */
        data class ConnectionEvidence(
            val tunnelUp: Boolean,
            val handshakeComplete: Boolean,
            val firstKeepaliveAck: Boolean,
        ) : Event {
            init {
                require(tunnelUp && handshakeComplete && firstKeepaliveAck) {
                    "ConnectionEvidence requires all three proofs; partial " +
                        "evidence must never be constructed (spec: Connected " +
                        "requires tunnel-up + handshake + first keepalive ACK)."
                }
            }
        }

        /** REKEY_DEADLINE reached while connected. */
        data object RekeyDeadline : Event

        /** Rekey finished successfully (or degradation cleared). */
        data object RekeyComplete : Event

        /** Session assurance degraded (e.g. identity verification failed mid-session). */
        data object DegradedDetected : Event

        /** User requested disconnect. */
        data object DisconnectRequested : Event

        /** Teardown finished; safe to report Disconnected. */
        data object TeardownComplete : Event

        /** Any fatal error. From ANY state this must produce fail-closed teardown. */
        data class Fatal(val reason: String) : Event
    }

    /** Thrown when an event is offered that is not legal in the current state. */
    class IllegalTransitionException(
        val from: ConnectionState,
        val event: Event,
    ) : IllegalStateException(
        "Illegal transition: event ${event::class.simpleName} in state $from"
    )

    @Volatile
    private var state: ConnectionState = initialState

    @Volatile
    private var profile: SecurityProfile? = null

    /** Current state; thread-safe read. */
    val currentState: ConnectionState get() = state

    /** Profile in effect for the current session, null before one is negotiated. */
    val currentProfile: SecurityProfile? get() = profile

    /**
     * Offer [event] to the machine. Returns the resulting [Transition].
     *
     * @throws IllegalTransitionException if the event is not legal in the current
     *   state. The caller (ConnectionCore) must treat any such throw as a bug
     *   and route to fail-closed teardown via [onFatal].
     * @param sessionProfile May be supplied with [Event.ConnectRequested] to
     *   bind the session to a profile; it is retained for the whole session.
     */
    @Synchronized
    fun onEvent(event: Event, sessionProfile: SecurityProfile? = null): Transition {
        val from = state

        // Fail-closed: Fatal in any state goes to DISCONNECTING.
        if (event is Event.Fatal) {
            state = ConnectionState.DISCONNECTING
            return Transition(from, state, profile, event.reason)
        }

        val to = when (from) {
            ConnectionState.IDLE -> when (event) {
                Event.ConnectRequested -> ConnectionState.ESTABLISHING
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.ESTABLISHING -> when (event) {
                Event.TunnelUp -> ConnectionState.TUNNEL_UP
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.TUNNEL_UP -> when (event) {
                Event.HandshakeStarted -> ConnectionState.HANDSHAKING
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.HANDSHAKING -> when (event) {
                is Event.ConnectionEvidence -> ConnectionState.CONNECTED
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.CONNECTED -> when (event) {
                Event.RekeyDeadline -> ConnectionState.REKEYING
                Event.DegradedDetected -> ConnectionState.DEGRADED
                Event.DisconnectRequested -> ConnectionState.DISCONNECTING
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.REKEYING -> when (event) {
                Event.RekeyComplete -> ConnectionState.CONNECTED
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.DEGRADED -> when (event) {
                Event.RekeyComplete -> ConnectionState.CONNECTED
                Event.DisconnectRequested -> ConnectionState.DISCONNECTING
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.DISCONNECTING -> when (event) {
                Event.TeardownComplete -> ConnectionState.DISCONNECTED
                else -> throw IllegalTransitionException(from, event)
            }

            ConnectionState.DISCONNECTED -> when (event) {
                Event.ConnectRequested -> ConnectionState.ESTABLISHING
                else -> throw IllegalTransitionException(from, event)
            }
        }

        if (event is Event.ConnectRequested && sessionProfile != null) {
            profile = sessionProfile
        }
        state = to
        return Transition(from, to, profile)
    }

    /**
     * Self-check used by tests and debug builds: verifies the invariants the
     * spec demands of the machine.
     *
     * @throws IllegalStateException if any invariant is violated.
     */
    fun assertInvariants() {
        // Invariant: CONNECTED can only have been reached via ConnectionEvidence
        // from HANDSHAKING. This is enforced structurally by the transition
        // table (only the HANDSHAKING branch accepts ConnectionEvidence), so
        // a violation here means the table was edited incorrectly. We verify
        // the table statically below via the companion's known-illegal list.
        checkIllegalList()
    }

    private fun checkIllegalList() {
        // Every entry here MUST be rejected. If one is ever accepted, the
        // machine has a fail-open bug and this throws.
        for ((state, event) in Companion.KNOWN_ILLEGAL) {
            val machine = ConnectionStateMachine(state)
            try {
                machine.onEvent(event)
                throw IllegalStateException(
                    "State machine accepted known-illegal event " +
                        "${event::class.simpleName} in state $state — fail-open bug"
                )
            } catch (_: IllegalTransitionException) {
                // expected
            } catch (e: IllegalStateException) {
                throw e
            }
        }
    }

    companion object {
        /**
         * TEST-ONLY: events that must NEVER be accepted in the given state.
         * The most security-critical entries are the shortcuts into CONNECTED
         * that would bypass the three-proof evidence requirement.
         */
        val KNOWN_ILLEGAL: List<Pair<ConnectionState, Event>> = listOf(
            // CONNECTED shortcuts (bypassing evidence) must all be rejected:
            ConnectionState.IDLE to Event.TunnelUp,
            ConnectionState.IDLE to Event.HandshakeStarted,
            ConnectionState.IDLE to Event.ConnectionEvidence(true, true, true),
            ConnectionState.ESTABLISHING to Event.HandshakeStarted,
            ConnectionState.ESTABLISHING to Event.ConnectionEvidence(true, true, true),
            ConnectionState.TUNNEL_UP to Event.ConnectionEvidence(true, true, true),
            ConnectionState.TUNNEL_UP to Event.RekeyDeadline,
            ConnectionState.HANDSHAKING to Event.RekeyDeadline,
            ConnectionState.HANDSHAKING to Event.RekeyComplete,
            // No event but TeardownComplete may leave DISCONNECTING:
            ConnectionState.DISCONNECTING to Event.ConnectRequested,
            ConnectionState.DISCONNECTING to Event.TunnelUp,
            // Rekey events are only meaningful in CONNECTED/REKEYING/DEGRADED:
            ConnectionState.IDLE to Event.RekeyDeadline,
            ConnectionState.ESTABLISHING to Event.RekeyComplete,
            ConnectionState.DISCONNECTED to Event.TunnelUp,
            // DisconnectRequested mid-handshake is handled via Fatal path by the
            // core (cancellation surfaces as Fatal), so the machine itself must
            // still reject a bare DisconnectRequested in non-connected states:
            ConnectionState.HANDSHAKING to Event.DisconnectRequested,
        )
    }
}
