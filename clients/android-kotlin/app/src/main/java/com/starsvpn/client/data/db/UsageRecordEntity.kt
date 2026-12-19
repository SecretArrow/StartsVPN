package com.starsvpn.client.data.db

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * One row per tunnel session: the byte accounting the Usage Analytics screen
 * displays. Rows are written only from REAL transport counters; a session that
 * never reached CONNECTED produces no row (we never fabricate usage).
 */
@Entity(tableName = "usage_records")
data class UsageRecordEntity(
    @PrimaryKey(autoGenerate = true) val rowId: Long = 0,
    val sessionId: String,
    val nodeId: String,
    val bytesIn: Long,
    val bytesOut: Long,
    val startedAt: Long,
    val endedAt: Long,
)
