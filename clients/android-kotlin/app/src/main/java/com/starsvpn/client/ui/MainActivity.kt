package com.starsvpn.client.ui

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import com.starsvpn.client.App

/**
 * Launcher activity hosting the Compose UI. Navigation to the other 21 screens
 * (see [com.starsvpn.client.rel.Screens]) is planned once their composables
 * exist; this scaffold shows the implemented Dashboard.
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val settings = App.settings(this)
        val nodes = App.nodeRepository(this)
        val core = App.connectionCore(this)
        setContent {
            MaterialTheme {
                Surface {
                    DashboardScreen(
                        viewModel = DashboardViewModel.create(core, nodes, settings, App.database(this)),
                    )
                }
            }
        }
    }
}
