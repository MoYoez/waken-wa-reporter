package com.waken_wa_reporter.plugin.activity

import android.app.NotificationManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.net.ConnectivityManager
import android.net.Network
import android.net.NetworkCapabilities
import android.os.Build
import android.os.Handler
import android.os.PowerManager
import android.util.Log
import androidx.core.content.ContextCompat

// Only active during a reporting session. These signals request a fresh sample;
// the reporter still decides whether the activity changed or a heartbeat is due.
internal class ReporterEvents(
    private val context: Context,
    private val main: Handler,
    private val wake: () -> Unit,
) {
    private val power = context.getSystemService(PowerManager::class.java)
    private val connectivity = context.getSystemService(ConnectivityManager::class.java)
    private val networkReady = Runnable { wake() }
    private val screen = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            when (intent.action) {
                PowerManager.ACTION_DEVICE_IDLE_MODE_CHANGED -> if (power.isDeviceIdleMode) return
                PowerManager.ACTION_DEVICE_LIGHT_IDLE_MODE_CHANGED ->
                    if (Build.VERSION.SDK_INT >= 33 && power.isDeviceLightIdleMode) return
            }
            wake()
        }
    }

    private val network = object : ConnectivityManager.NetworkCallback() {
        private var validated = false

        override fun onAvailable(network: Network) {
            // A self-hosted server can be reachable even on an unvalidated LAN.
            validated = false
            scheduleSample()
        }

        override fun onCapabilitiesChanged(network: Network, capabilities: NetworkCapabilities) {
            val online = capabilities.hasCapability(NetworkCapabilities.NET_CAPABILITY_VALIDATED)
            if (online && !validated) scheduleSample()
            validated = online
        }

        private fun scheduleSample() {
            // Coalesce the network switch and the ensuing validation callback.
            main.removeCallbacks(networkReady)
            main.postDelayed(networkReady, 500)
        }
    }

    private val screenRegistered = try {
        val filter = IntentFilter().apply {
            addAction(Intent.ACTION_SCREEN_ON)
            addAction(Intent.ACTION_SCREEN_OFF)
            addAction(Intent.ACTION_USER_PRESENT)
            addAction(NotificationManager.ACTION_INTERRUPTION_FILTER_CHANGED)
            addAction(PowerManager.ACTION_DEVICE_IDLE_MODE_CHANGED)
            if (Build.VERSION.SDK_INT >= 33) addAction(PowerManager.ACTION_DEVICE_LIGHT_IDLE_MODE_CHANGED)
        }
        ContextCompat.registerReceiver(context, screen, filter, ContextCompat.RECEIVER_NOT_EXPORTED)
        true
    } catch (e: RuntimeException) {
        Log.w("WakenReporter", "Screen callbacks unavailable, using polling", e)
        false
    }
    private val networkRegistered = try {
        connectivity.registerDefaultNetworkCallback(network)
        true
    } catch (e: RuntimeException) {
        Log.w("WakenReporter", "Network callbacks unavailable, using polling", e)
        false
    }

    fun close() {
        if (screenRegistered) runCatching { context.unregisterReceiver(screen) }
        if (networkRegistered) runCatching { connectivity.unregisterNetworkCallback(network) }
        main.removeCallbacks(networkReady)
    }
}
