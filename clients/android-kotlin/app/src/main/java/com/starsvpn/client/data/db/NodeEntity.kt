package com.starsvpn.client.data.db

import androidx.room.Entity
import androidx.room.PrimaryKey

/**
 * A StarsVPN relay node as persisted locally (cached directory data).
 * The UI NEVER shows a node that did not come from the real directory fetch.
 */
@Entity(tableName = "nodes")
data class NodeEntity(
    @PrimaryKey val id: String,
    val displayName: String,
    val country: String,
    val city: String,
    /** Base64 of the node's ML-DSA-65 identity public key. */
    val identityKey: String,
    /** Wire endpoint (host:port) as reported by the directory. */
    val endpoint: String,
    /** True if the node's identity was verified against the directory signature. */
    val verified: Boolean,
    val updatedAt: Long,
)
