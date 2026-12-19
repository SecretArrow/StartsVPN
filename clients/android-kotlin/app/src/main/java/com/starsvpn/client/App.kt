package com.starsvpn.client

import android.app.Application
import android.content.Context
import com.starsvpn.client.core.ConnectionCore
import com.starsvpn.client.data.NodeRepository
import com.starsvpn.client.data.RealNodeRepository
import com.starsvpn.client.data.db.AppDatabase
import com.starsvpn.client.data.prefs.SettingsRepository
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/**
 * Application class: manual dependency wiring (no Hilt, to keep the scaffold
 * light). Every app component gets its dependencies from here.
 */
class App : Application() {

    override fun onCreate() {
        super.onCreate()
        instance = this
    }

    companion object {
        @Volatile
        private var instance: App? = null

        /** App-wide scope for service/core coroutines; survives activity rotation. */
        val globalScope: CoroutineScope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

        /** Lazily-created singleton database. */
        fun database(context: Context): AppDatabase =
            AppDatabase.get(context)

        /** Settings repository singleton. */
        fun settings(context: Context): SettingsRepository =
            SettingsRepository(context.applicationContext)

        /**
         * Node repository. Always the REAL network-backed implementation in
         * every build; DevNullNodeRepository is test-only and must never be
         * wired here (see its KDoc BuildConfig guard note).
         */
        fun nodeRepository(context: Context): NodeRepository =
            RealNodeRepository(database(context).nodeDao())

        /** Connection core factory for the VPN service. */
        fun connectionCore(context: Context): ConnectionCore =
            ConnectionCore.create(context)
    }
}
