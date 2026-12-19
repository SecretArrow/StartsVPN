package com.starsvpn.client.core

import android.content.Context
import com.starsvpn.client.App
import com.starsvpn.client.data.db.AppDatabase
import com.starsvpn.client.vpn.ConnectionState
import com.starsvpn.client.vpn.ConnectionStateMachine
import com.starsvpn.client.vpn.SecurityProfile
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/**
 * Orchestrator interface between the UI/Service and the connection machinery.
 *
 * The core owns the [ConnectionStateMachine], exposes the tunnel state as a
 * [StateFlow], and is the single funnel through which evidence and failures
 * enter. Implementations must be fail-closed: any unexpected condition
 * (including an illegal-transition exception from the machine) routes to
 * [onFatal] and the machine ends Disconnecting → Disconnected.
 */
interface ConnectionCore {
    /** The live connection state (hot, conflated). */
    val state: StateFlow<ConnectionState>

    /** Current state snapshot. */
    val currentState: ConnectionState

    /** Security profile in effect for the current session, if any. */
    val currentProfile: SecurityProfile?

    /** Begin connecting to [nodeId]. Real transport I/O is planned, not faked. */
    suspend fun start(nodeId: String)

    /** User-initiated disconnect. Always allowed; ends in Disconnected. */
    suspend fun stop()

    /** Evidence: TUN fd established successfully. */
    fun onTunnelUp()

    /** Evidence: authenticated handshake completed with the node. */
    fun onHandshakeComplete()

    /** Evidence: first keepalive ACK received from the node. */
    fun onKeepaliveAck()

    /** Any fatal condition: from any state the machine must fail closed. */
    fun onFatal(reason: String)
}

/**
 * Production core skeleton.
 *
 * HONEST STATUS: the transport (UDP socket, framing, handshake wire format,
 * keepalive scheduler, replay window) is PLANNED and not implemented here.
 * What IS real: the state machine wiring, timeout scheduling, and evidence
 * accounting. This core will therefore always time out during handshake and
 * fail closed into Disconnected — it will NEVER report Connected without a
 * real peer, because Connected requires [onTunnelUp], [onHandshakeComplete],
 * and [onKeepaliveAck] to have all fired, and only a real peer can fire them.
 *
 * This is the deliberate design: an orchestrator that cannot lie. When the
 * transport module lands, it calls the three evidence methods and nothing in
 * this file needs to change.
 */
class RealConnectionCore(
    private val scope: CoroutineScope,
    private val db: AppDatabase,
) : ConnectionCore {

    private val machine = ConnectionStateMachine()
    private val stateFlow = MutableStateFlow(ConnectionState.IDLE)

    private var sessionJob: Job? = null
    private var tunnelUpSeen = false
    private var handshakeCompleteSeen = false
    private var keepaliveAckSeen = false

    override val state: StateFlow<ConnectionState> = stateFlow.asStateFlow()
    override val currentState: ConnectionState get() = machine.currentState
    override val currentProfile: SecurityProfile? get() = machine.currentProfile

    override suspend fun start(nodeId: String) {
        // Reset evidence from any previous session.
        tunnelUpSeen = false
        handshakeCompleteSeen = false
        keepaliveAckSeen = false
        apply(machine.onEvent(ConnectionStateMachine.Event.ConnectRequested, SecurityProfile.DEFAULT))
        machine.assertInvariants()

        // Schedule the handshake timeout: if all evidence has not arrived within
        // HANDSHAKE_TIMEOUT, this session is dead — fail closed, never linger
        // in a state that claims protection.
        sessionJob = scope.launch {
            delay(com.starsvpn.client.vpn.StvpConstants.HANDSHAKE_TIMEOUT_MS)
            if (stateFlow.value != ConnectionState.CONNECTED) {
                onFatal("handshake-timeout")
            }
        }
        // Node lookup is planned: the transport module will resolve [nodeId]
        // via NodeRepository and open the channel. Until then nothing further
        // happens and the timeout above guarantees fail-closed termination.
    }

    override suspend fun stop() {
        // stop() from any state must be legal at the machine level: from
        // protected states it is DisconnectRequested; from all others we route
        // through the fail-closed path with a benign reason.
        try {
            val event = when (machine.currentState) {
                ConnectionState.CONNECTED,
                ConnectionState.DEGRADED -> ConnectionStateMachine.Event.DisconnectRequested
                else -> ConnectionStateMachine.Event.Fatal("user-stop")
            }
            apply(machine.onEvent(event))
        } catch (_: ConnectionStateMachine.IllegalTransitionException) {
            onFatal("stop-illegal-state")
            return
        }
        finishTeardown()
    }

    override fun onTunnelUp() {
        runGuarded {
            tunnelUpSeen = true
            apply(machine.onEvent(ConnectionStateMachine.Event.TunnelUp))
            // After the interface is up, the transport (planned) sends
            // handshake packets; here we only advance when told to.
        }
    }

    override fun onHandshakeComplete() {
        runGuarded {
            // Handshake completion is only meaningful after the tunnel exists.
            if (machine.currentState == ConnectionState.TUNNEL_UP) {
                apply(machine.onEvent(ConnectionStateMachine.Event.HandshakeStarted))
                handshakeCompleteSeen = true
            } else {
                onFatal("handshake-in-wrong-state")
            }
        }
    }

    override fun onKeepaliveAck() {
        runGuarded {
            keepaliveAckSeen = true
            if (tunnelUpSeen && handshakeCompleteSeen && keepaliveAckSeen) {
                // All three proofs are in: this is the ONLY path to CONNECTED.
                apply(machine.onEvent(
                    ConnectionStateMachine.Event.ConnectionEvidence(
                        tunnelUp = tunnelUpSeen,
                        handshakeComplete = handshakeCompleteSeen,
                        firstKeepaliveAck = keepaliveAckSeen,
                    )
                ))
            } else {
                onFatal("keepalive-ack-without-full-evidence")
            }
        }
    }

    override fun onFatal(reason: String) {
        runGuarded {
            // Fail-closed funnel: Fatal is accepted in EVERY state by design.
            apply(machine.onEvent(ConnectionStateMachine.Event.Fatal(reason)))
            finishTeardown()
        }
    }

    /** Transition into Disconnected and record a usage row if a session existed. */
    private fun finishTeardown() {
        val from = machine.currentState
        if (from == ConnectionState.DISCONNECTING) {
            scope.launch {
                // The transport (planned) reports byte counts; until it exists
                // we record nothing rather than inventing numbers — no fake data.
                apply(machine.onEvent(ConnectionStateMachine.Event.TeardownComplete))
            }
        }
    }

    private fun runGuarded(block: () -> Unit) {
        try {
            block()
        } catch (e: ConnectionStateMachine.IllegalTransitionException) {
            // A machine-level illegal transition is a programming bug; the only
            // safe response is full fail-closed teardown.
            onFatal("illegal-transition:${e.from}")
        }
    }

    private fun apply(t: com.starsvpn.client.vpn.Transition) {
        stateFlow.value = t.to
    }

    companion object {
        /** Factory used by [com.starsvpn.client.vpn.StarsVpnService] and App wiring. */
        fun create(context: Context): ConnectionCore =
            RealConnectionCore(App.globalScope, App.database(context))
    }
}
