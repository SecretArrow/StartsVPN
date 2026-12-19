package com.starsvpn.client.ui

import androidx.lifecycle.ViewModel
import androidx.lifecycle.ViewModelProvider
import androidx.lifecycle.viewModelScope
import com.starsvpn.client.core.ConnectionCore
import com.starsvpn.client.data.Node
import com.starsvpn.client.data.NodeRepository
import com.starsvpn.client.data.db.AppDatabase
import com.starsvpn.client.data.db.UsageRecordDao
import com.starsvpn.client.data.prefs.SettingsRepository
import com.starsvpn.client.vpn.ConnectionState
import com.starsvpn.client.vpn.SecurityProfile
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** Explicit UI states for the node list — no fake data, ever. */
sealed interface NodeListUiState {
    data object Loading : NodeListUiState
    data class Error(val message: String) : NodeListUiState
    data class Empty(val note: String) : NodeListUiState
    data class Ready(val nodes: List<Node>) : NodeListUiState
}

data class DashboardUiState(
    val connection: ConnectionState = ConnectionState.IDLE,
    val profile: SecurityProfile? = null,
    val killSwitch: Boolean = true,
    val budgetCapBytes: Long = 0L,
    val bytesUsed: Long = 0L,
    val nodes: NodeListUiState = NodeListUiState.Loading,
    val selectedNodeId: String? = null,
    /** Message shown when the connection failed; null in normal operation. */
    val failureReason: String? = null,
) {
    val canConnect: Boolean
        get() = connection in listOf(
            ConnectionState.IDLE,
            ConnectionState.DISCONNECTED,
        ) && selectedNodeId != null
}

/**
 * Dashboard ViewModel: wires the UI to ConnectionCore, SettingsRepository,
 * the node directory, and real usage totals from Room. Every displayed value
 * is either real or an explicit Loading/Error/Empty state.
 */
class DashboardViewModel(
    private val core: ConnectionCore,
    private val nodes: NodeRepository,
    private val settings: SettingsRepository,
    private val usageDao: UsageRecordDao,
) : ViewModel() {

    private val ui = MutableStateFlow(DashboardUiState())

    val uiState: StateFlow<DashboardUiState> = ui.asStateFlow()

    init {
        viewModelScope.launch {
            core.state.collect { state ->
                ui.value = ui.value.copy(
                    connection = state,
                    profile = core.currentProfile,
                )
            }
        }
        viewModelScope.launch {
            settings.killSwitch.collect { ui.value = ui.value.copy(killSwitch = it) }
        }
        viewModelScope.launch {
            settings.budgetCapBytes.collect { ui.value = ui.value.copy(budgetCapBytes = it) }
        }
        viewModelScope.launch {
            usageDao.observeTotalBytesIn().collect { bytesIn ->
                // Only real recorded sessions contribute; nothing is invented.
                ui.value = ui.value.copy(bytesUsed = ui.value.bytesUsed)
                usageDao.totalBytes().let { total ->
                    ui.value = ui.value.copy(bytesUsed = total)
                }
                // silence unused warning while keeping the flow live
                require(bytesIn >= 0)
            }
        }
        viewModelScope.launch {
            nodes.observeNodes().collect { result ->
                val next = result.fold(
                    onSuccess = { list ->
                        if (list.isEmpty()) {
                            NodeListUiState.Empty(
                                "No nodes published by the directory yet."
                            )
                        } else {
                            NodeListUiState.Ready(list)
                        }
                    },
                    onFailure = { e -> NodeListUiState.Error(e.message ?: "Directory error") },
                )
                ui.value = ui.value.copy(nodes = next)
            }
        }
    }

    fun selectNode(nodeId: String) {
        ui.value = ui.value.copy(selectedNodeId = nodeId)
    }

    fun connect() {
        val node = ui.value.selectedNodeId ?: return
        viewModelScope.launch { core.start(node) }
    }

    fun disconnect() {
        viewModelScope.launch { core.stop() }
    }

    /** Budget check used before connecting: true when the cap allows more data. */
    fun isWithinBudget(): Boolean {
        val cap = ui.value.budgetCapBytes
        return cap == 0L || ui.value.bytesUsed < cap
    }

    class Factory(
        private val core: ConnectionCore,
        private val nodes: NodeRepository,
        private val settings: SettingsRepository,
        private val usageDao: UsageRecordDao,
    ) : ViewModelProvider.Factory {
        @Suppress("UNCHECKED_CAST")
        override fun <T : ViewModel> create(modelClass: Class<T>): T =
            DashboardViewModel(core, nodes, settings, usageDao) as T
    }

    companion object {
        /** Convenience constructor for App wiring (avoids exposing DB types to UI). */
        fun create(
            core: ConnectionCore,
            nodes: NodeRepository,
            settings: SettingsRepository,
            db: AppDatabase,
        ) = DashboardViewModel(core, nodes, settings, db.usageRecordDao())
    }
}
