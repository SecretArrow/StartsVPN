package com.starsvpn.client.data

import com.starsvpn.client.data.db.NodeEntity
import kotlinx.coroutines.flow.Flow

/**
 * Domain-level node descriptor used by UI and core.
 * Mirrors [com.starsvpn.client.data.db.NodeEntity] without Room annotations.
 */
data class Node(
    val id: String,
    val displayName: String,
    val country: String,
    val city: String,
    val identityKey: String,
    val endpoint: String,
    val verified: Boolean,
)

/**
 * Directory of StarsVPN relay nodes.
 *
 * Implementations MUST fetch from the real network directory. They never
 * invent nodes. All results are wrapped so the UI can render explicit
 * Loading / Error / Empty states — there is no such thing as a fake node list.
 */
interface NodeRepository {
    /**
     * Emits Result-wrapped node directory snapshots. Failure is surfaced as
     * Result.failure; an empty directory as an empty list inside success.
     */
    fun observeNodes(): Flow<Result<List<Node>>>

    /** Fetch one node by id for the connect flow. */
    suspend fun getNode(id: String): Result<Node>
}

/**
 * Real implementation: fetches the node directory over the network, verifies
 * the directory signature, caches to Room, and serves cache-first with
 * explicit error states.
 *
 * HONEST STATUS: the network client (directory endpoint URL, transport,
 * signature verification against the directory key) is planned. Until it is
 * implemented this repository emits Result.failure with a DirectoryUnavailable
 * error rather than empty-but-success, so the UI shows a real error and never
 * a fabricated list.
 */
class RealNodeRepository(
    private val local: com.starsvpn.client.data.db.NodeDao,
) : NodeRepository {

    class DirectoryUnavailable(message: String) : Exception(message)

    override fun observeNodes(): Flow<Result<List<Node>>> =
        kotlinx.coroutines.flow.flow {
            // Loading semantics: Room cache first (may legitimately be empty).
            val cached = kotlinx.coroutines.flow.firstOrNull(local.observeAll())
            if (cached != null && cached.isNotEmpty()) {
                emit(Result.success(cached.map { it.toDomain() }))
            }
            // Network refresh is planned; until then surface the honest error.
            emit(
                Result.failure(
                    DirectoryUnavailable(
                        "Node directory network client not implemented yet; " +
                            "no node data will be fabricated."
                    )
                )
            )
        }

    override suspend fun getNode(id: String): Result<Node> {
        val local = local.findById(id)
        return if (local != null) {
            Result.success(local.toDomain())
        } else {
            Result.failure(
                DirectoryUnavailable("Node '$id' not in local cache and network fetch is planned")
            )
        }
    }

    private fun com.starsvpn.client.data.db.NodeEntity.toDomain() = Node(
        id = id,
        displayName = displayName,
        country = country,
        city = city,
        identityKey = identityKey,
        endpoint = endpoint,
        verified = verified,
    )
}

/**
 * TEST-ONLY implementation: emits a known empty directory with success.
 *
 * It exists so unit tests can exercise Loading/Empty UI states without
 * network. It must NEVER be wired into a release build: App wires
 * [RealNodeRepository] unconditionally, and any swap must go through code
 * review with a BuildConfig.DEBUG guard comment referencing this notice.
 * (Guard is by convention + review; the release build has no path to it.)
 */
class DevNullNodeRepository : NodeRepository {
    override fun observeNodes(): Flow<Result<List<Node>>> =
        kotlinx.coroutines.flow.flowOf(Result.success(emptyList()))

    override suspend fun getNode(id: String): Result<Node> =
        Result.failure(IllegalStateException("DevNullNodeRepository holds no nodes"))
}
