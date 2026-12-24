package com.waken_wa_reporter.plugin.activity

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import java.util.concurrent.Executors

// Loaded by the service process, which has no Activity, WebView or Tauri event loop.
internal object ReporterNative {
    init { System.loadLibrary("waken_wa_preview_ui_lib") }
    external fun start(dataDir: String, collector: Class<*>, broadcastBridge: Class<*>): Boolean
    external fun broadcasts(): String
    external fun onBroadcast(action: String)
    external fun wake()
    external fun stop()
    external fun snapshot(): String
    external fun status(): String?
}

class WakenForegroundService : Service() {
    private companion object {
        const val TAG = "WakenReporter"
        const val CHANNEL = "waken-wa-reporter-status-v2"
        const val ID = 408201
        const val PAUSE = "waken.reporter.PAUSE"
        const val RESUME = "waken.reporter.RESUME"
        const val ACTIVE = "active"
        const val PAUSED = "paused"
        const val TIMEOUT = "timeout"
        val worker = Executors.newSingleThreadExecutor()
        val writer = Executors.newCachedThreadPool()
    }

    // Only this process touches these preferences. Config and credentials remain
    // in client-state.json. "paused" overrides automatic starts until an explicit start.
    private val prefs by lazy { getSharedPreferences("reporter-service", MODE_PRIVATE) }
    private val manager by lazy { getSystemService(NotificationManager::class.java) }
    private val main = Handler(Looper.getMainLooper())
    private val pending = mutableListOf<Messenger>()
    private var generation = 0
    private var foreground = false
    private var ready = false
    private var details = false
    private var events: ReporterEvents? = null
    private var lastTitle = ""

    override fun onCreate() {
        super.onCreate()
        AndroidActivityCollector.initialize(applicationContext)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(NotificationChannel(
                CHANNEL, getString(R.string.reporter_channel), NotificationManager.IMPORTANCE_LOW,
            ).apply { setShowBadge(false) })
        }
    }

    private val commands = Messenger(Handler(Looper.getMainLooper()) { message ->
        val client = message.replyTo ?: return@Handler true
        val op = message.data.getString("operation")
        val state = prefs.getString("state", null)
        when {
            op == "pause" -> {
                pause()
                reply(client)
            }
            op == "snapshot" -> reply(client)
            op == "start" || ((op == "resume" || op == "launch") &&
                (state == ACTIVE || state == TIMEOUT || (state == null && op == "launch"))) -> {
                if (ready) {
                    reply(client)
                } else {
                    pending.add(client)
                    if (!foreground && pending.size == 1) requestStart()
                }
            }
            else -> reply(client)
        }
        true
    })

    override fun onBind(intent: Intent?): IBinder = commands.binder

    private fun requestStart() {
        try {
            // Promote the binding to a started service before answering the caller.
            val intent = Intent(this, WakenForegroundService::class.java)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) startForegroundService(intent)
            else startService(intent)
            check(prefs.edit().putString("state", ACTIVE).commit())
        } catch (e: RuntimeException) {
            finishRequests(e.message ?: getString(R.string.reporter_failed))
            stopSelf()
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (intent?.action == PAUSE) {
            pause()
            return START_NOT_STICKY
        }
        if (intent?.action == RESUME) prefs.edit().putString("state", ACTIVE).commit()

        // A sticky restart may have a null intent. Neither a stale start nor an
        // automatic restart may override a pause or a system timeout.
        if (prefs.getString("state", null) != ACTIVE) {
            stopSelf(startId)
            finishRequests()
            return START_NOT_STICKY
        }
        if (foreground) return START_STICKY

        try {
            // AndroidX masks specialUse on API 29–33 and uses the legacy call below 29.
            ServiceCompat.startForeground(
                this, ID, notification(true), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE,
            )
            foreground = true
        } catch (e: RuntimeException) {
            finishRequests(e.message ?: getString(R.string.reporter_failed))
            stopSelf()
            return START_NOT_STICKY
        }

        val run = ++generation
        val dir = dataDir.absolutePath
        worker.execute {
            val result = runCatching {
                val showDetails = ReporterNative.start(
                    dir,
                    AndroidActivityCollector::class.java,
                    PluginBroadcastBridge::class.java,
                )
                showDetails to ReporterNative.broadcasts()
            }
            main.post {
                if (run != generation) return@post
                result.onSuccess { (showDetails, initialBroadcasts) ->
                    details = showDetails
                    ready = true
                    events = ReporterEvents(this, main) {
                        if (ready && run == generation) worker.execute { ReporterNative.wake() }
                    }
                    PluginBroadcastBridge.start(this, main, initialBroadcasts) { action ->
                        if (ready && run == generation) {
                            worker.execute { ReporterNative.onBroadcast(action) }
                        }
                    }
                    Log.i(TAG, if (intent == null) "Reporter restored" else "Reporter started")
                    finishRequests()
                    main.post(refresh)
                }.onFailure {
                    Log.e(TAG, "Reporter startup failed: " + it.javaClass.simpleName)
                    finishRequests(it.message ?: getString(R.string.reporter_failed))
                    stopReporting()
                }
            }
        }
        return START_STICKY
    }

    private val refresh = object : Runnable {
        override fun run() {
            if (!ready) return
            val title = ReporterNative.status()
            if (title == null) {
                stopReporting()
                return
            }
            if (details && lastTitle != title) {
                lastTitle = title
                notifyStatus(notification(true, title))
            }
            main.postDelayed(this, 15_000)
        }
    }

    private fun pause() {
        prefs.edit().putString("state", PAUSED).commit()
        stopReporting()
        if (details) notifyStatus(notification(false))
    }

    override fun onTimeout(startId: Int, fgsType: Int) {
        // Respect any platform timeout. Only resume when the user returns.
        prefs.edit().putString("state", TIMEOUT).commit()
        Log.w(TAG, "Foreground service time limit reached")
        stopReporting()
        notifyStatus(notification(false, getString(R.string.reporter_timeout)))
    }

    private fun stopReporting() {
        shutdownWorker()
        stopForeground(STOP_FOREGROUND_REMOVE)
        stopSelf()
        finishRequests()
    }

    private fun shutdownWorker() {
        ++generation
        events?.close()
        events = null
        PluginBroadcastBridge.stop()
        main.removeCallbacks(refresh)
        if (foreground) worker.execute { ReporterNative.stop() }
        foreground = false
        ready = false
        lastTitle = ""
    }

    override fun onDestroy() {
        shutdownWorker()
        finishRequests(getString(R.string.reporter_failed))
        super.onDestroy()
    }

    private fun finishRequests(error: String? = null) {
        pending.forEach { reply(it, error) }
        pending.clear()
    }

    private fun reply(client: Messenger, error: String? = null) {
        // Artwork and log entries can exceed Binder's transaction limit. Send
        // a pipe descriptor and stream the snapshot off both main threads.
        worker.execute {
            try {
                if (error != null) {
                    client.send(Message.obtain().apply { data.putString("error", error) })
                    return@execute
                }
                val json = ReporterNative.snapshot()
                // Not a reliable pipe: closing our copy of the read end would report
                // "closed" to the writer, and the client would then see a dead peer.
                val (read, write) = ParcelFileDescriptor.createPipe()
                try {
                    read.use { client.send(Message.obtain().apply { obj = it }) }
                    writer.execute {
                        runCatching {
                            ParcelFileDescriptor.AutoCloseOutputStream(write).use {
                                it.write(json.toByteArray())
                            }
                        }
                    }
                } catch (e: Exception) {
                    write.close()
                    throw e
                }
            } catch (e: Exception) {
                Log.w(TAG, "Reporter client disconnected: " + e.javaClass.simpleName)
            }
        }
    }

    private fun notifyStatus(notification: Notification) {
        if (manager.areNotificationsEnabled()) {
            try { manager.notify(ID, notification) } catch (_: SecurityException) {
                // Notification permission can change independently of foreground work.
            }
        }
    }

    private fun notification(running: Boolean, text: String = ""): Notification {
        val flags = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
        val launch = packageManager.getLaunchIntentForPackage(packageName)?.apply {
            this.flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
        }
        val builder = NotificationCompat.Builder(this, CHANNEL)
            .setContentTitle(getString(R.string.waken_android_activity_plugin_name))
            .setContentText(text.ifEmpty {
                getString(if (running) R.string.reporter_running else R.string.reporter_paused)
            })
            .setSmallIcon(android.R.drawable.ic_dialog_info)
            .setOngoing(running)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
            .setCategory(NotificationCompat.CATEGORY_SERVICE)
        if (launch != null) builder.setContentIntent(PendingIntent.getActivity(this, 0, launch, flags))
        if (running || text.isEmpty()) {
            val action = Intent(this, WakenForegroundService::class.java).apply {
                this.action = if (running) PAUSE else RESUME
            }
            val target = if (!running && Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                PendingIntent.getForegroundService(this, 2, action, flags)
            } else {
                PendingIntent.getService(this, 1, action, flags)
            }
            builder.addAction(
                if (running) android.R.drawable.ic_media_pause else android.R.drawable.ic_media_play,
                getString(if (running) R.string.reporter_pause else R.string.reporter_resume),
                target,
            )
        }
        return builder.build()
    }
}
