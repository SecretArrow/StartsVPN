package com.starsvpn.client

import com.starsvpn.client.vpn.SecurityProfile
import com.starsvpn.client.vpn.StvpConstants
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Pins every transport constant to the authoritative spec digest values. */
class StvpConstantsTest {

    @Test
    fun `packet framing constants match spec`() {
        assertEquals(1280, StvpConstants.INNER_MTU)
        assertEquals(1400, StvpConstants.MAX_PACKET)
        assertEquals(48, StvpConstants.MIN_PACKET)
        assertEquals(32, StvpConstants.BASE_HEADER_BYTES)
    }

    @Test
    fun `timing constants match spec`() {
        assertEquals(20_000L, StvpConstants.KEEPALIVE_INTERVAL_MS)
        assertEquals(60_000L, StvpConstants.KEEPALIVE_TIMEOUT_MS)
        assertEquals(90_000L, StvpConstants.IDLE_TIMEOUT_MS)
        assertEquals(10_000L, StvpConstants.HANDSHAKE_TIMEOUT_MS)
        assertEquals(5, StvpConstants.HANDSHAKE_MAX_ATTEMPTS)
        assertEquals(120_000L, StvpConstants.REKEY_DEADLINE_MS)
    }

    @Test
    fun `replay and epoch limits match spec`() {
        assertEquals(1024, StvpConstants.REPLAY_WINDOW)
        assertEquals(4_294_967_295UL, StvpConstants.EPOCH_MAX_PACKETS)
        assertEquals(24 * 60 * 60 * 1000L, StvpConstants.EPOCH_MAX_AGE_MS)
    }

    @Test
    fun `tun mtu equals inner mtu`() {
        assertEquals(StvpConstants.INNER_MTU, StvpConstants.TUN_MTU)
    }

    @Test
    fun `sanity relations hold`() {
        assertTrue(StvpConstants.MIN_PACKET < StvpConstants.BASE_HEADER_BYTES + 1)
        assertTrue(StvpConstants.KEEPALIVE_INTERVAL_MS < StvpConstants.KEEPALIVE_TIMEOUT_MS)
        assertTrue(StvpConstants.KEEPALIVE_TIMEOUT_MS < StvpConstants.IDLE_TIMEOUT_MS)
        assertTrue(StvpConstants.EPOCH_MAX_PACKETS >= StvpConstants.REPLAY_WINDOW.toULong() * 4UL)
    }

    @Test
    fun `default security profile is PQ-Secure`() {
        assertEquals(SecurityProfile.PQ_SECURE, SecurityProfile.DEFAULT)
    }
}
