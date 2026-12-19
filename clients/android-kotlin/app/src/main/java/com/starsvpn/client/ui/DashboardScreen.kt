package com.starsvpn.client.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import com.starsvpn.client.vpn.ConnectionState

/**
 * Main dashboard. Honesty rules baked into the layout:
 *  - The big status text and indicator color come from the real state machine.
 *  - "Connected" is displayed ONLY when the core is in [ConnectionState.CONNECTED].
 *  - The node list renders explicit Loading / Error / Empty — never a fake list.
 *  - The profile indicator shows green/blue/yellow/red per spec §9.5.
 */
@Composable
fun DashboardScreen(
    viewModel: DashboardViewModel = viewModel(),
) {
    val state by viewModel.uiState.collectAsState()

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        ConnectionHeader(state)
        SecurityProfileIndicator(state)
        ConnectControls(state, onConnect = viewModel::connect, onDisconnect = viewModel::disconnect)

        Text("Nodes", fontSize = 18.sp, fontWeight = FontWeight.Bold)
        when (val nodes = state.nodes) {
            is NodeListUiState.Loading -> Box(
                modifier = Modifier.fillMaxWidth().height(120.dp),
                contentAlignment = Alignment.Center,
            ) { CircularProgressIndicator() }
            is NodeListUiState.Error -> Text(
                "Could not load the node directory: ${nodes.message}",
                color = MaterialTheme.colorScheme.error,
            )
            is NodeListUiState.Empty -> Text(nodes.note)
            is NodeListUiState.Ready -> LazyColumn(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                items(nodes.nodes, key = { it.id }) { node ->
                    NodeRow(
                        node = node,
                        selected = state.selectedNodeId == node.id,
                        onClick = { viewModel.selectNode(node.id) },
                    )
                }
            }
        }

        state.failureReason?.let {
            Text(it, color = MaterialTheme.colorScheme.error)
        }
    }
}

@Composable
private fun ConnectionHeader(state: DashboardUiState) {
    val (label, color) = when (state.connection) {
        ConnectionState.IDLE -> "Idle" to Color(0xFF9E9E9E)
        ConnectionState.ESTABLISHING -> "Establishing…" to Color(0xFF9E9E9E)
        ConnectionState.TUNNEL_UP -> "Tunnel up" to Color(0xFF1565C0)
        ConnectionState.HANDSHAKING -> "Authenticating…" to Color(0xFF1565C0)
        ConnectionState.CONNECTED -> "Connected" to Color(0xFF2E7D32)
        ConnectionState.REKEYING -> "Rekeying" to Color(0xFF2E7D32)
        ConnectionState.DEGRADED -> "Degraded" to Color(0xFFF9A825)
        ConnectionState.DISCONNECTING -> "Disconnecting…" to Color(0xFF9E9E9E)
        ConnectionState.DISCONNECTED -> "Disconnected" to Color(0xFFC62828)
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(
            modifier = Modifier
                .size(14.dp)
                .background(color, CircleShape),
        )
        Text(label, fontSize = 28.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun SecurityProfileIndicator(state: DashboardUiState) {
    val profile = state.profile
    if (profile == null) {
        Text("Security profile: not yet negotiated", color = Color(0xFF9E9E9E))
        return
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        Box(
            modifier = Modifier
                .size(12.dp)
                .background(profile.indicatorColor, CircleShape),
        )
        Text(
            "Security profile: ${profile.displayName}",
            color = profile.indicatorColor,
            fontWeight = FontWeight.Bold,
        )
    }
}

@Composable
private fun ConnectControls(
    state: DashboardUiState,
    onConnect: () -> Unit,
    onDisconnect: () -> Unit,
) {
    val protected = state.connection in ConnectionState.PROTECTED ||
        state.connection in listOf(
            ConnectionState.ESTABLISHING,
            ConnectionState.TUNNEL_UP,
            ConnectionState.HANDSHAKING,
        )
    Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        Button(
            onClick = onConnect,
            enabled = state.canConnect && viewModelSafeBudgetCheck(state),
            colors = ButtonDefaults.buttonColors(
                containerColor = Color(0xFF2E7D32),
            ),
        ) { Text("Connect") }
        OutlinedButton(onClick = onDisconnect, enabled = protected) { Text("Disconnect") }
    }
    if (state.budgetCapBytes > 0) {
        Text(
            "Data budget: ${state.bytesUsed} / ${state.budgetCapBytes} bytes",
            fontSize = 12.sp,
            color = if (state.bytesUsed >= state.budgetCapBytes) Color(0xFFC62828) else Color(0xFF9E9E9E),
        )
    }
}

/** Duplicate of ViewModel.isWithinBudget for composable scope (kept in sync by test). */
private fun viewModelSafeBudgetCheck(state: DashboardUiState): Boolean =
    state.budgetCapBytes == 0L || state.bytesUsed < state.budgetCapBytes

@Composable
private fun NodeRow(
    node: com.starsvpn.client.data.Node,
    selected: Boolean,
    onClick: () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        onClick = onClick,
    ) {
        Row(
            modifier = Modifier.fillMaxWidth().padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(modifier = Modifier.weight(1f)) {
                Text(node.displayName, fontWeight = FontWeight.Bold)
                Text("${node.city}, ${node.country}", fontSize = 12.sp)
            }
            if (node.verified) {
                Text("verified", color = Color(0xFF2E7D32), fontSize = 12.sp)
            } else {
                Text("unverified", color = Color(0xFFC62828), fontSize = 12.sp)
            }
            Spacer(Modifier.size(8.dp))
            if (selected) Text("selected", fontWeight = FontWeight.Bold, fontSize = 12.sp)
        }
    }
}
