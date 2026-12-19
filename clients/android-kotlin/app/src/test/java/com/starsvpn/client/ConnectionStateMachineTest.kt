package com.starsvpn.client

import com.starsvpn.client.vpn.ConnectionState
import com.starsvpn.client.vpn.ConnectionStateMachine
import com.starsvpn.client.vpn.SecurityProfile
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Exhaustive state machine tests:
 *  - every legal transition asserted,
 *  - illegal transitions rejected,
 *  - fail-closed: Fatal from EVERY state → Disconnecting → Disconnected,
 *  - Connected reachable ONLY via ConnectionEvidence from Handshaking.
 */
class ConnectionStateMachineTest {

    private fun machine(): ConnectionStateMachine = ConnectionStateMachine()

    private fun fullConnect(m: ConnectionStateMachine = machine()) {
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested, SecurityProfile.PQ_SECURE)
        m.onEvent(ConnectionStateMachine.Event.TunnelUp)
        m.onEvent(ConnectionStateMachine.Event.HandshakeStarted)
        m.onEvent(
            ConnectionStateMachine.Event.ConnectionEvidence(
                tunnelUp = true,
                handshakeComplete = true,
                firstKeepaliveAck = true,
            )
        )
    }

    // ---- legal transitions ------------------------------------------------

    @Test
    fun `idle to establishing on connect`() {
        val t = machine().onEvent(
            ConnectionStateMachine.Event.ConnectRequested,
            SecurityProfile.PQ_SECURE,
        )
        assertEquals(ConnectionState.ESTABLISHING, t.to)
        assertEquals(SecurityProfile.PQ_SECURE, t.profile)
    }

    @Test
    fun `establishing to tunnelUp`() {
        val m = machine()
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested)
        assertEquals(
            ConnectionState.TUNNEL_UP,
            m.onEvent(ConnectionStateMachine.Event.TunnelUp).to,
        )
    }

    @Test
    fun `tunnelUp to handshaking`() {
        val m = machine()
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested)
        m.onEvent(ConnectionStateMachine.Event.TunnelUp)
        assertEquals(
            ConnectionState.HANDSHAKING,
            m.onEvent(ConnectionStateMachine.Event.HandshakeStarted).to,
        )
    }

    @Test
    fun `handshaking to connected only via full evidence`() {
        val m = machine()
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested)
        m.onEvent(ConnectionStateMachine.Event.TunnelUp)
        m.onEvent(ConnectionStateMachine.Event.HandshakeStarted)
        val t = m.onEvent(
            ConnectionStateMachine.Event.ConnectionEvidence(
                tunnelUp = true,
                handshakeComplete = true,
                firstKeepaliveAck = true,
            )
        )
        assertEquals(ConnectionState.CONNECTED, t.to)
    }

    @Test
    fun `evidence with missing proof is rejected at construction`() {
        var threw = false
        try {
            ConnectionStateMachine.Event.ConnectionEvidence(
                tunnelUp = true,
                handshakeComplete = true,
                firstKeepaliveAck = false,
            )
        } catch (_: IllegalArgumentException) {
            threw = true
        }
        assertTrue("Partial evidence must not be constructible", threw)
    }

    @Test
    fun `connected to rekeying and back`() {
        val m = machine()
        fullConnect(m)
        assertEquals(
            ConnectionState.REKEYING,
            m.onEvent(ConnectionStateMachine.Event.RekeyDeadline).to,
        )
        assertEquals(
            ConnectionState.CONNECTED,
            m.onEvent(ConnectionStateMachine.Event.RekeyComplete).to,
        )
    }

    @Test
    fun `connected to degraded and recovery`() {
        val m = machine()
        fullConnect(m)
        assertEquals(
            ConnectionState.DEGRADED,
            m.onEvent(ConnectionStateMachine.Event.DegradedDetected).to,
        )
        assertEquals(
            ConnectionState.CONNECTED,
            m.onEvent(ConnectionStateMachine.Event.RekeyComplete).to,
        )
    }

    @Test
    fun `connected to disconnecting to disconnected`() {
        val m = machine()
        fullConnect(m)
        assertEquals(
            ConnectionState.DISCONNECTING,
            m.onEvent(ConnectionStateMachine.Event.DisconnectRequested).to,
        )
        assertEquals(
            ConnectionState.DISCONNECTED,
            m.onEvent(ConnectionStateMachine.Event.TeardownComplete).to,
        )
    }

    @Test
    fun `degraded to disconnected via user stop`() {
        val m = machine()
        fullConnect(m)
        m.onEvent(ConnectionStateMachine.Event.DegradedDetected)
        assertEquals(
            ConnectionState.DISCONNECTING,
            m.onEvent(ConnectionStateMachine.Event.DisconnectRequested).to,
        )
        assertEquals(
            ConnectionState.DISCONNECTED,
            m.onEvent(ConnectionStateMachine.Event.TeardownComplete).to,
        )
    }

    @Test
    fun `disconnected can start a fresh session`() {
        val m = machine()
        fullConnect(m)
        m.onEvent(ConnectionStateMachine.Event.DisconnectRequested)
        m.onEvent(ConnectionStateMachine.Event.TeardownComplete)
        assertEquals(
            ConnectionState.ESTABLISHING,
            m.onEvent(ConnectionStateMachine.Event.ConnectRequested).to,
        )
    }

    // ---- fail-closed: Fatal from EVERY state -------------------------------

    @Test
    fun `fatal from every state goes to disconnecting`() {
        val allStates = ConnectionState.entries
        for (from in allStates) {
            val m = ConnectionStateMachine(from)
            val t = m.onEvent(ConnectionStateMachine.Event.Fatal("test-$from"))
            assertEquals("Fatal in $from must fail closed", ConnectionState.DISCONNECTING, t.to)
            assertEquals("test-$from", t.reason)
            assertEquals(
                "Fatal in $from must then reach Disconnected",
                ConnectionState.DISCONNECTED,
                m.onEvent(ConnectionStateMachine.Event.TeardownComplete).to,
            )
        }
    }

    // ---- connected is not reachable without all three evidence events ------

    @Test
    fun `connected not reachable from tunnelUp even with evidence event`() {
        val m = machine()
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested)
        m.onEvent(ConnectionStateMachine.Event.TunnelUp)
        var rejected = false
        try {
            m.onEvent(
                ConnectionStateMachine.Event.ConnectionEvidence(true, true, true)
            )
        } catch (_: ConnectionStateMachine.IllegalTransitionException) {
            rejected = true
        }
        assertTrue(rejected)
        assertEquals(ConnectionState.TUNNEL_UP, m.currentState)
    }

    @Test
    fun `connected not reachable without handshake stage`() {
        val m = machine()
        m.onEvent(ConnectionStateMachine.Event.ConnectRequested)
        m.onEvent(ConnectionStateMachine.Event.TunnelUp)
        // skipping HandshakeStarted: evidence must be rejected in TUNNEL_UP
        var rejected = false
        try {
            m.onEvent(ConnectionStateMachine.Event.ConnectionEvidence(true, true, true))
        } catch (_: ConnectionStateMachine.IllegalTransitionException) {
            rejected = true
        }
        assertTrue(rejected)
    }

    // ---- known-illegal list is actually rejected ----------------------------

    @Test
    fun `known illegal events are all rejected`() {
        for ((state, event) in ConnectionStateMachine.KNOWN_ILLEGAL) {
            val m = ConnectionStateMachine(state)
            var rejected = false
            try {
                m.onEvent(event)
            } catch (_: ConnectionStateMachine.IllegalTransitionException) {
                rejected = true
            }
            assertTrue("Event ${event::class.simpleName} in $state must be illegal", rejected)
        }
    }

    @Test
    fun `assertInvariants passes on a healthy machine`() {
        val m = machine()
        fullConnect(m)
        m.assertInvariants() // must not throw
    }

    // ---- legal transition count is pinned ----------------------------------

    @Test
    fun `legal transition count matches documented table`() {
        // The KDoc table documents exactly 20 legal (state, event-class) pairs
        // excluding the blanket Fatal rule (which is tested separately above
        // for all 9 states). We pin the count so adding a transition is a
        // conscious, reviewed act.
        var legalCount = 0
        val states = ConnectionState.entries
        val nonFatalEvents = listOf<ConnectionStateMachine.Event>(
            ConnectionStateMachine.Event.ConnectRequested,
            ConnectionStateMachine.Event.TunnelUp,
            ConnectionStateMachine.Event.HandshakeStarted,
            ConnectionStateMachine.Event.ConnectionEvidence(true, true, true),
            ConnectionStateMachine.Event.RekeyDeadline,
            ConnectionStateMachine.Event.RekeyComplete,
            ConnectionStateMachine.Event.DegradedDetected,
            ConnectionStateMachine.Event.DisconnectRequested,
            ConnectionStateMachine.Event.TeardownComplete,
        )
        for (from in states) {
            for (event in nonFatalEvents) {
                val m = ConnectionStateMachine(from)
                try {
                    m.onEvent(event)
                    legalCount++
                } catch (_: ConnectionStateMachine.IllegalTransitionException) {
                    // illegal, not counted
                }
            }
        }
        assertEquals(20, legalCount)
    }
}
