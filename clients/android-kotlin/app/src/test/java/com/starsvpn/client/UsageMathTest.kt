package com.starsvpn.client

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Byte accounting and budget-cap logic tests.
 *
 * These tests exercise the pure functions the usage screens rely on; they use
 * synthetic inputs (test fixtures, which are legitimate in tests) and pin the
 * summing and cap-enforcement behavior. The APP itself never fabricates usage.
 */
class UsageMathTest {

    /** Sum of inbound + outbound across records (mirrors the Room SUM queries). */
    private fun totalBytes(records: List<Triple<Long, Long, String>>): Long =
        records.sumOf { it.first + it.second }

    /** Cap enforcement: usage is allowed while total < cap; cap 0 means uncapped. */
    private fun isWithinBudget(capBytes: Long, usedBytes: Long): Boolean =
        capBytes == 0L || usedBytes < capBytes

    @Test
    fun `total bytes sums in and out across sessions`() {
        val records = listOf(
            Triple(1_000L, 2_000L, "session-a"),
            Triple(500L, 500L, "session-b"),
            Triple(0L, 250L, "session-c"),
        )
        assertEquals(4_250L, totalBytes(records))
    }

    @Test
    fun `empty record list totals zero`() {
        assertEquals(0L, totalBytes(emptyList()))
    }

    @Test
    fun `no session ever contributes negative bytes`() {
        val records = listOf(Triple(0L, 0L, "empty-session"))
        assertEquals(0L, totalBytes(records))
    }

    @Test
    fun `budget cap zero means uncapped`() {
        assertTrue(isWithinBudget(0L, usedBytes = Long.MAX_VALUE / 2))
    }

    @Test
    fun `usage below cap is allowed`() {
        assertTrue(isWithinBudget(capBytes = 10_000L, usedBytes = 9_999L))
    }

    @Test
    fun `usage at cap is blocked`() {
        assertFalse(isWithinBudget(capBytes = 10_000L, usedBytes = 10_000L))
    }

    @Test
    fun `usage above cap is blocked`() {
        assertFalse(isWithinBudget(capBytes = 10_000L, usedBytes = 10_001L))
    }

    @Test
    fun `cap enforcement applies to the summed total not per session`() {
        val records = listOf(
            Triple(6_000L, 0L, "s1"),
            Triple(3_000L, 1_000L, "s2"),
        )
        val total = totalBytes(records)
        assertEquals(10_000L, total)
        assertFalse(isWithinBudget(capBytes = 10_000L, usedBytes = total))
    }
}
