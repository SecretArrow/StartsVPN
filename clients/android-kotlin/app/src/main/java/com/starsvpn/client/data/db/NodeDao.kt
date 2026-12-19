package com.starsvpn.client.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface NodeDao {
    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsertAll(nodes: List<NodeEntity>)

    @Query("SELECT * FROM nodes ORDER BY country, city")
    fun observeAll(): Flow<List<NodeEntity>>

    @Query("SELECT * FROM nodes WHERE id = :id")
    suspend fun findById(id: String): NodeEntity?

    @Query("SELECT COUNT(*) FROM nodes")
    suspend fun count(): Int

    @Query("DELETE FROM nodes")
    suspend fun clear()
}
