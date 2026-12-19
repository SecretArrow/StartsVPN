package com.starsvpn.client.data.prefs

import android.content.Context
import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.booleanPreferencesKey
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.longPreferencesKey
import androidx.datastore.preferences.core.stringPreferencesKey
import androidx.datastore.preferences.preferencesDataStore
import com.starsvpn.client.vpn.SecurityProfile
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.map

private val Context.dataStore: DataStore<Preferences> by preferencesDataStore(name = "starsvpn_settings")

/** User settings, all Flow-based, persisted via DataStore Preferences. */
class SettingsRepository(private val context: Context) {

    private object Keys {
        val KILL_SWITCH = booleanPreferencesKey("kill_switch")
        val AUTO_CONNECT = booleanPreferencesKey("auto_connect")
        val BUDGET_CAP_BYTES = longPreferencesKey("budget_cap_bytes")
        val CHOSEN_PROFILE = stringPreferencesKey("chosen_profile")
    }

    /** Kill-switch master preference. Default TRUE: fail-closed by default (spec). */
    val killSwitch: Flow<Boolean> = context.dataStore.data.map { it[Keys.KILL_SWITCH] ?: true }

    /** Auto-connect on app/device start. Default false (user consent first). */
    val autoConnect: Flow<Boolean> = context.dataStore.data.map { it[Keys.AUTO_CONNECT] ?: false }

    /** Data budget cap in bytes; 0 = uncapped. Default 0. */
    val budgetCapBytes: Flow<Long> = context.dataStore.data.map { it[Keys.BUDGET_CAP_BYTES] ?: 0L }

    /** Chosen security profile; defaults to spec default PQ-Secure. */
    val chosenProfile: Flow<SecurityProfile> = context.dataStore.data.map {
        when (it[Keys.CHOSEN_PROFILE]) {
            SecurityProfile.HYBRID_SECURE.name -> SecurityProfile.HYBRID_SECURE
            SecurityProfile.CLASSICAL_COMPAT.name -> SecurityProfile.CLASSICAL_COMPAT
            SecurityProfile.UNVERIFIED.name -> SecurityProfile.UNVERIFIED
            else -> SecurityProfile.DEFAULT
        }
    }

    suspend fun setKillSwitch(enabled: Boolean) {
        context.dataStore.edit { it[Keys.KILL_SWITCH] = enabled }
    }

    suspend fun setAutoConnect(enabled: Boolean) {
        context.dataStore.edit { it[Keys.AUTO_CONNECT] = enabled }
    }

    suspend fun setBudgetCapBytes(cap: Long) {
        require(cap >= 0) { "Budget cap cannot be negative" }
        context.dataStore.edit { it[Keys.BUDGET_CAP_BYTES] = cap }
    }

    suspend fun setChosenProfile(profile: SecurityProfile) {
        context.dataStore.edit { it[Keys.CHOSEN_PROFILE] = profile.name }
    }
}
