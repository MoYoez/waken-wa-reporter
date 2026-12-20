package com.waken_wa_reporter.plugin.activity

import android.app.Activity
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.ServiceConnection
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.ParcelFileDescriptor
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.Plugin
import java.util.concurrent.Executors

@TauriPlugin
class WakenAndroidActivityPlugin(activity: Activity) : Plugin(activity) {
    private val app = activity.applicationContext
    private val main = Handler(Looper.getMainLooper())
    private val reader = Executors.newSingleThreadExecutor()
    private val requests = mutableSetOf<Request>()

    init {
        AndroidActivityCollector.initialize(app)
    }

    @Command
    fun reporter(invoke: Invoke) {
        val operation = invoke.getArgs().getString("operation")
        main.post { Request(invoke, operation).bind() }
    }

    override fun onDestroy() {
        requests.toList().forEach { it.finish(error = "Reporter UI closed") }
        reader.shutdown()
        super.onDestroy()
    }

    // A short-lived binding only transports commands. It never owns the worker.
    // Do not keep the UI process alive or stop the service when the UI goes away.
    private inner class Request(
        private val invoke: Invoke,
        private val operation: String,
    ) : ServiceConnection {
        private var bound = false
        private val timeout = Runnable { finish(error = "Reporter service timed out") }
        private val receiver = Messenger(Handler(Looper.getMainLooper()) { message ->
            val pipe = message.obj as? ParcelFileDescriptor
            if (this !in requests) {
                pipe?.close()
            } else if (pipe == null) {
                finish(error = message.data.getString("error") ?: "Reporter unavailable")
            } else {
                reader.execute {
                    val result = runCatching {
                        ParcelFileDescriptor.AutoCloseInputStream(pipe).bufferedReader().use { it.readText() }
                    }
                    main.post { finish(result.getOrNull(), result.exceptionOrNull()?.message) }
                }
            }
            true
        })

        fun bind() {
            requests.add(this)
            main.postDelayed(timeout, 15_000)
            try {
                bound = app.bindService(
                    Intent(app, WakenForegroundService::class.java),
                    this, Context.BIND_AUTO_CREATE,
                )
                if (!bound) finish(error = "Cannot bind reporter service")
            } catch (e: RuntimeException) {
                finish(error = e.message)
            }
        }

        override fun onServiceConnected(name: ComponentName, binder: IBinder) {
            if (this !in requests) return
            try {
                Messenger(binder).send(Message.obtain().apply {
                    replyTo = receiver
                    data.putString("operation", operation)
                })
            } catch (e: Exception) {
                finish(error = e.message)
            }
        }

        override fun onServiceDisconnected(name: ComponentName) = finish(error = "Reporter disconnected")
        override fun onBindingDied(name: ComponentName) = finish(error = "Reporter binding died")
        override fun onNullBinding(name: ComponentName) = finish(error = "Reporter unavailable")

        fun finish(json: String? = null, error: String? = null) {
            if (!requests.remove(this)) return
            main.removeCallbacks(timeout)
            if (bound) app.unbindService(this)
            if (json != null) invoke.resolveObject(json)
            else invoke.reject(error ?: "Cannot contact reporter")
        }
    }
}
