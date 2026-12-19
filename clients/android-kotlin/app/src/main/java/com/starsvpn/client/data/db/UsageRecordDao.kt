package com.starsvpn.client.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface UsageRecordDao {
    @Insert
    suspend fun insert(record: UsageRecordEntity)

    @Query("SELECT * FROM usage_records WHERE sessionId = :sessionId LIMIT 1")
    suspend fun findBySessionId(sessionId: String): UsageRecordEntity?

    @Query("SELECT * FROM usage_records ORDER BY startedAt DESC")
    fun observeAll(): Flow<List<UsageRecordEntity>>

    /** Total inbound bytes across recorded sessions (0 when nothing recorded). */
    @Query("SELECT COALESCE(SUM(bytesIn), 0) FROM usage_records")
    fun observeTotalBytesIn(): Flow<Long>

    /** Total outbound bytes across recorded sessions (0 when nothing recorded). */
    @Query("SELECT COALESCE(SUM(bytesOut), 0) FROM usage_records")
    fun observeTotalBytesOut(): Flow<Long>

    /** Combined total for budget-cap checks. */
    @Query("SELECT COALESCE(SUM(bytesIn) + SUM(bytesOut), 0) FROM usage_records")
    suspend fun totalBytes(): Long

    @Query("DELETE FROM usage_records")
    suspend fun clear()
}
