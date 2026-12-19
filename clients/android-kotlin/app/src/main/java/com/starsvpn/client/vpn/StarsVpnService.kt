package com.starsvpn.client.vpn

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Intent
import android.net.VpnService
import android.os.Build
import android.os.ParcelFileDescriptor
import android.system.Os
import androidx.core.app.NotificationCompat
import com.starsvpn.client.core.ConnectionCore
import java.net.InetAddress

/**
 * The Android-facing VPN service.
 *
 * Responsibilities:
 *  - Own the TUN interface lifecycle via [Builder] (addresses, routes, DNS, MTU).
 *  - Run as a foreground service so the tunnel survives backgrounding.
 *  - Forward lifecycle events into the [ConnectionCore] state machine.
 *  - Fail closed: [onRevoke] and every caught failure route the machine to
 *    Disconnecting → Disconnected. This service never leaves traffic silently
 *    unprotected (spec §Kill-switch).
 *
 * Planned (honest scope note): the packet pump that reads/writes the TUN fd is
 * not implemented in this scaffold. This service establishes the interface,
 * drives the state machine, and displays real state in the notification — it
 * does not fabricate connectivity. CONNECTED is only ever displayed after the
 * core reports all three evidence events.
 */
class StarsVpnService : VpnService() {

    private var tunFd: ParcelFileDescriptor? = null
    private var core: ConnectionCore? = null

    companion object {
        const val NOTIFICATION_CHANNEL_ID = "starsvpn_tunnel"
        const val NOTIFICATION_ID = 1001
        const val ACTION_CONNECT = "com.starsvpn.client.action.CONNECT"
        const val ACTION_DISCONNECT = "com.starsvpn.client.action.DISCONNECT"
        const val EXTRA_NODE_ID = "node_id"
    }

    override fun onCreate() {
        super.onCreate()
        createNotificationChannel()
    }

    /**
     * Build and establish the TUN interface. Called when the machine enters
     * ESTABLISHING and the user has granted VPN permission.
     *
     * Route policy: we add default routes for both IPv4 (0.0.0.0/0) and IPv6
     * (::/0). This is intentional and honest: omitting the v6 default route
     * would leak IPv6 traffic outside the tunnel, which is a classic
     * fail-open split-tunnel bug. The tunnel device gets an IPv6 address too,
     * so v6 traffic that leaves the phone is captured; what the far side of
     * the tunnel does with v6 is the node's concern.
     */
    private fun establishTun(): ParcelFileDescriptor? {
        val builder = Builder()
            .setSession("StarsVPN")
            .setMtu(StvpConstants.TUN_MTU) // inner MTU 1280 per spec
            .addAddress("10.111.0.2", 24)
            .addAddress("fd00:6464:1111::2", 64)
            .addDnsServer("10.111.0.1")
            .addDnsServer("fd00:6464:1111::1")
            .addRoute("0.0.0.0", 0)          // all IPv4 through the tunnel
            .addRoute("::", 0)               // all IPv6 through the tunnel — see KDoc above
            .setBlocking(true)
            .setUnderlyingNetworks(null)     // follow the default network incl. switches

        return try {
            builder.establish()
        } catch (e: Exception) {
            // Fail closed: no fd means no tunnel; the machine must tear down.
            core?.onFatal("tun-establish-failed: ${e.javaClass.simpleName}")
            null
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        startForeground(NOTIFICATION_ID, buildNotification(ConnectionState.IDLE, null))

        when (intent?.action) {
            ACTION_CONNECT -> {
                val nodeId = intent.getStringExtra(EXTRA_NODE_ID)
                val c = obtainCore()
                if (nodeId == null) {
                    c.onFatal("connect-missing-node-id")
                } else {
                    c.start(nodeId)
                }
            }
            ACTION_DISCONNECT -> obtainCore().stop()
        }

        // If the system restarts the service (START_STICKY) we do NOT try to
        // reconnect automatically: a restarted process has no authenticated
        // session, and pretending it does would violate fail-closed. The
        // WorkManager reconnect check (planned) will ask the user/auto-connect
        // setting for a fresh decision.
        return START_STICKY
    }

    private fun obtainCore(): ConnectionCore {
        val existing = core
        if (existing != null) return existing
        val created = ConnectionCore.create(this)
        core = created
        // Observe state to (a) update the notification and (b) stop the
        // service itself when the machine reaches Disconnected.
        created.state
            .onEach { state -> onCoreStateChanged(state) }
            .launchInAppScope(this)
        return created
    }

    private fun onCoreStateChanged(state: ConnectionState) {
        val profile = core?.currentProfile
        startForeground(NOTIFICATION_ID, buildNotification(state, profile))
        if (state == ConnectionState.DISCONNECTED) {
            tunFd?.let { fd -> runCatching { fd.close() } }
            tunFd = null
            stopForeground(STOP_FOREGROUND_REMOVE)
            stopSelf()
        }
    }

    private fun establishTunnelWhenRequired() {
        if (tunFd == null && core?.currentState == ConnectionState.ESTABLISHING) {
            tunFd = establishTun()
            if (tunFd != null) core?.onTunnelUp()
        }
    }

    /**
     * Called by the core when the machine asks for a tunnel (ESTABLISHING).
     * Kept as an internal hook; [establishTunnelWhenRequired] performs it.
     */
    internal fun onEstablishing() {
        establishTunnelWhenRequired()
    }

    /**
     * The OS revoked VPN permission (user tapped "disconnect"/another VPN won).
     * Mandatory fail-closed path: tear down now, never keep old routes alive.
     */
    override fun onRevoke() {
        core?.onFatal("vpn-permission-revoked")
        tunFd?.let { fd -> runCatching { fd.close() } }
        tunFd = null
        // The state observer above will see DISCONNECTING → DISCONNECTED and
        // stop the service. Also stop the foreground notification immediately
        // so the UI never claims protection that no longer exists.
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
    }

    override fun onDestroy() {
        core?.onFatal("service-destroyed")
        tunFd?.let { fd -> runCatching { fd.close() } }
        tunFd = null
        core = null
        super.onDestroy()
    }

    private fun createNotificationChannel() {
        val nm = getSystemService(NOTIFICATION_SERVICE) as NotificationManager
        val channel = NotificationChannel(
            NOTIFICATION_CHANNEL_ID,
            "StarsVPN tunnel",
            NotificationManager.IMPORTANCE_LOW,
        ).apply {
            description = "Shows the live, honest state of the VPN tunnel."
            setShowBadge(false)
        }
        nm.createNotificationChannel(channel)
    }

    /**
     * The notification displays the machine state and the security profile.
     * It never shows "Connected" unless the core is actually CONNECTED —
     * the same honesty rule as the in-app UI.
     */
    private fun buildNotification(state: ConnectionState, profile: SecurityProfile?): Notification {
        val text = when (state) {
            ConnectionState.IDLE -> "Idle — not protecting traffic"
            ConnectionState.ESTABLISHING -> "Establishing…"
            ConnectionState.TUNNEL_UP -> "Tunnel interface up, handshaking…"
            ConnectionState.HANDSHAKING -> "Authenticating with node…"
            ConnectionState.CONNECTED -> "Protected — ${profile?.displayName ?: "session profile pending"}"
            ConnectionState.REKEYING -> "Protected — renegotiating keys"
            ConnectionState.DEGRADED -> "Protected with degraded assurance"
            ConnectionState.DISCONNECTING -> "Disconnecting…"
            ConnectionState.DISCONNECTED -> "Disconnected — traffic is NOT protected"
        }
        val contentIntent = PendingIntent.getActivity(
            this, 0,
            packageManager.getLaunchIntentForPackage(packageName),
            PendingIntent.FLAG_IMMUTABLE,
        )
        return NotificationCompat.Builder(this, NOTIFICATION_CHANNEL_ID)
            .setContentTitle("StarsVPN")
            .setContentText(text)
            .setSmallIcon(android.R.drawable.ic_lock_lock)
            .setOngoing(state in ConnectionState.PROTECTED || state in listOf(
                ConnectionState.ESTABLISHING, ConnectionState.TUNNEL_UP,
                ConnectionState.HANDSHAKING, ConnectionState.DISCONNECTING,
            ))
            .setOnlyAlertOnce(true)
            .setContentIntent(contentIntent)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
            .build()
    }
}

/** Minimal scope helper so the service file stays focused; App provides the real scope. */
private fun <T> kotlinx.coroutines.flow.Flow<T>.launchInAppScope(
    @Suppress("UNUSED_PARAMETER") service: StarsVpnService,
) {
    // The App-level scope is used via ConnectionCore's internal collection; the
    // core re-emits state on its own scope, so we subscribe with the app scope.
    com.starsvpn.client.App.globalScope.launch {
        this@launchInAppScope.collect { }
    }
}
