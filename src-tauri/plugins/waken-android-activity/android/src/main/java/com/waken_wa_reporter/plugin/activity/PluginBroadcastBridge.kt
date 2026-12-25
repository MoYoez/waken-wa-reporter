package com.waken_wa_reporter.plugin.activity

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Bundle
import android.os.Handler
import android.util.Log
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.concurrent.Executors

/**
 * Receives Android broadcasts declared by enabled WASM plugins, persists each
 * envelope under `<dataDir>/broadcasts/<action>/` for WASI mounting, and wakes
 * the reporter loop.
 */
object PluginBroadcastBridge {
    private const val TAG = "WakenBroadcastBridge"
    private const val BROADCASTS_DIR = "broadcasts"
    private const val DEFAULT_KEY_EXTRA = "event_type"
    private const val MAX_PAYLOAD_BYTES = 256 * 1024
    private const val MAX_BY_TYPE_FILES = 32
    private const val MAX_KEY_LENGTH = 64
    private const val WAKE_COALESCE_MS = 150L

    private data class BroadcastSpec(
        val action: String,
        val requestAction: String?,
        val requestPackage: String?,
        val keyExtra: String?,
    )

    private val io = Executors.newSingleThreadExecutor()
    private val lock = Any()

    private var appContext: Context? = null
    private var mainHandler: Handler? = null
    private var onEvent: ((String) -> Unit)? = null
    private var receiver: BroadcastReceiver? = null
    private var activeActions: Set<String> = emptySet()
    private var keyExtrasByAction: Map<String, Set<String>> = emptyMap()
    private val requestedKeys = mutableSetOf<String>()
    private val pendingWakes = mutableMapOf<String, Runnable>()

    internal fun start(
        context: Context,
        main: Handler,
        specsJson: String,
        onBroadcast: (String) -> Unit,
    ) {
        synchronized(lock) {
            appContext = context.applicationContext
            mainHandler = main
            onEvent = onBroadcast
        }
        applySpecsOnMain(specsJson)
    }

    /** Called via JNI when the background plugin host reloads. */
    @JvmStatic
    fun sync(specsJson: String) {
        val handler = synchronized(lock) { mainHandler } ?: return
        handler.post { applySpecsOnMain(specsJson) }
    }

    internal fun stop() {
        val (ctx, prevReceiver, handler, wakes) = synchronized(lock) {
            val result = Quad(appContext, receiver, mainHandler, pendingWakes.values.toList())
            receiver = null
            activeActions = emptySet()
            keyExtrasByAction = emptyMap()
            requestedKeys.clear()
            pendingWakes.clear()
            onEvent = null
            mainHandler = null
            appContext = null
            result
        }
        if (handler != null) {
            wakes.forEach { handler.removeCallbacks(it) }
        }
        if (ctx != null && prevReceiver != null) {
            runCatching { ctx.unregisterReceiver(prevReceiver) }
        }
    }

    private data class Quad<A, B, C, D>(val a: A, val b: B, val c: C, val d: D)

    private fun applySpecsOnMain(specsJson: String) {
        val specs = parseSpecs(specsJson)
        val newActions = specs.map { it.action }.toSet()
        val newKeyExtras = specs.groupBy { it.action }.mapValues { (_, list) ->
            list.map { it.keyExtra?.takeIf(String::isNotBlank) ?: DEFAULT_KEY_EXTRA }.toSet()
        }
        val activeRequestKeys = specs.mapNotNull { spec ->
            if (!spec.requestAction.isNullOrBlank() && !spec.requestPackage.isNullOrBlank()) {
                "${spec.action}|${spec.requestAction}|${spec.requestPackage}"
            } else null
        }.toSet()

        val ctx: Context
        val oldReceiver: BroadcastReceiver?
        val toRequest: List<BroadcastSpec>
        var needReregister = false

        synchronized(lock) {
            ctx = appContext ?: return
            keyExtrasByAction = newKeyExtras
            requestedKeys.retainAll(activeRequestKeys)

            if (newActions != activeActions) {
                oldReceiver = receiver
                receiver = null
                activeActions = newActions
                needReregister = true
            } else {
                oldReceiver = null
            }

            toRequest = specs.filter { spec ->
                !spec.requestAction.isNullOrBlank() &&
                    !spec.requestPackage.isNullOrBlank() &&
                    requestedKeys.add("${spec.action}|${spec.requestAction}|${spec.requestPackage}")
            }
        }

        if (oldReceiver != null) {
            runCatching { ctx.unregisterReceiver(oldReceiver) }
        }

        if (needReregister && newActions.isNotEmpty()) {
            val newReceiver = object : BroadcastReceiver() {
                override fun onReceive(context: Context, intent: Intent?) {
                    val action = intent?.action ?: return
                    val extrasSnapshot = intent.extras?.let { Bundle(it) }
                    val receivedAt = System.currentTimeMillis()
                    handleBroadcast(ctx, action, receivedAt, extrasSnapshot)
                }
            }
            val filter = IntentFilter().apply {
                newActions.forEach { addAction(it) }
            }
            try {
                ContextCompat.registerReceiver(
                    ctx,
                    newReceiver,
                    filter,
                    ContextCompat.RECEIVER_EXPORTED,
                )
                synchronized(lock) {
                    if (appContext != null && activeActions == newActions) {
                        receiver = newReceiver
                    } else {
                        runCatching { ctx.unregisterReceiver(newReceiver) }
                    }
                }
            } catch (e: RuntimeException) {
                Log.w(TAG, "Failed to register plugin broadcast receiver", e)
            }
        }

        for (spec in toRequest) {
            val reqAction = spec.requestAction ?: continue
            val reqPackage = spec.requestPackage ?: continue
            runCatching {
                val request = Intent(reqAction).setPackage(reqPackage)
                ctx.sendBroadcast(request)
            }.onFailure {
                Log.w(TAG, "Failed to send snapshot request $reqAction -> $reqPackage", it)
            }
        }
    }

    private fun handleBroadcast(
        ctx: Context,
        action: String,
        receivedAt: Long,
        extras: Bundle?,
    ) {
        val keyExtras = synchronized(lock) { keyExtrasByAction[action] } ?: return
        io.execute {
            try {
                val envelope = JSONObject().apply {
                    put("action", action)
                    put("received_at", receivedAt)
                    put("extras", bundleToJson(extras))
                }
                val bytes = envelope.toString().toByteArray(Charsets.UTF_8)
                if (bytes.size > MAX_PAYLOAD_BYTES) {
                    Log.w(TAG, "Dropped oversized broadcast for $action (${bytes.size} bytes)")
                    return@execute
                }
                val actionDir = File(File(ctx.dataDir, BROADCASTS_DIR), action)
                if (!actionDir.exists() && !actionDir.mkdirs()) return@execute
                atomicWrite(File(actionDir, "latest.json"), bytes)

                if (extras != null) {
                    val byTypeDir = File(actionDir, "by_type")
                    for (keyExtra in keyExtras) {
                        val rawKey = extras.getString(keyExtra)?.trim().orEmpty()
                        val safeKey = sanitizeKey(rawKey) ?: continue
                        if (!byTypeDir.exists() && !byTypeDir.mkdirs()) continue
                        val target = File(byTypeDir, "$safeKey.json")
                        val existingCount = byTypeDir.listFiles()?.size ?: 0
                        if (target.exists() || existingCount < MAX_BY_TYPE_FILES) {
                            atomicWrite(target, bytes)
                        }
                    }
                }

                scheduleWake(action)
            } catch (e: Exception) {
                Log.w(TAG, "Failed to persist broadcast for $action", e)
            }
        }
    }

    private fun scheduleWake(action: String) {
        val (handler, callback) = synchronized(lock) {
            val h = mainHandler ?: return
            if (onEvent == null) return
            pendingWakes.remove(action)?.let { h.removeCallbacks(it) }
            val task = Runnable {
                val fire = synchronized(lock) {
                    pendingWakes.remove(action)
                    onEvent
                }
                fire?.invoke(action)
            }
            pendingWakes[action] = task
            h to task
        }
        handler.postDelayed(callback, WAKE_COALESCE_MS)
    }

    private fun atomicWrite(target: File, bytes: ByteArray) {
        val tmp = File(target.parentFile, "${target.name}.tmp")
        tmp.writeBytes(bytes)
        if (!tmp.renameTo(target)) {
            target.writeBytes(bytes)
            tmp.delete()
        }
    }

    private fun sanitizeKey(raw: String): String? {
        if (raw.isEmpty() || raw.length > MAX_KEY_LENGTH || raw.contains("..")) return null
        val sb = StringBuilder(raw.length)
        for (ch in raw) {
            if (ch in 'a'..'z' || ch in 'A'..'Z' || ch in '0'..'9' || ch == '.' || ch == '_' || ch == '-') {
                sb.append(ch)
            } else {
                return null
            }
        }
        return sb.toString()
    }

    @Suppress("DEPRECATION")
    private fun bundleToJson(bundle: Bundle?): JSONObject {
        val obj = JSONObject()
        if (bundle == null) return obj
        for (key in bundle.keySet()) {
            val value = runCatching { bundle.get(key) }.getOrNull()
            val encoded = encodeValue(value)
            if (encoded != null) {
                obj.put(key, encoded)
            }
        }
        return obj
    }

    private fun encodeValue(value: Any?): Any? = when (value) {
        null -> JSONObject.NULL
        is String, is Boolean, is Int, is Long -> value
        is Short -> value.toInt()
        is Byte -> value.toInt()
        is Double -> if (value.isFinite()) value else null
        is Float -> if (value.isFinite()) value.toDouble() else null
        is Char -> value.toString()
        is Bundle -> bundleToJson(value)
        is BooleanArray -> JSONArray().apply { value.forEach { put(it) } }
        is IntArray -> JSONArray().apply { value.forEach { put(it) } }
        is LongArray -> JSONArray().apply { value.forEach { put(it) } }
        is DoubleArray -> JSONArray().apply { value.forEach { if (it.isFinite()) put(it) } }
        is FloatArray -> JSONArray().apply { value.forEach { if (it.isFinite()) put(it.toDouble()) } }
        is Array<*> -> JSONArray().apply {
            value.forEach { item -> encodeValue(item)?.let { put(it) } }
        }
        is Collection<*> -> JSONArray().apply {
            value.forEach { item -> encodeValue(item)?.let { put(it) } }
        }
        else -> null
    }

    private fun parseSpecs(json: String): List<BroadcastSpec> = runCatching {
        val array = JSONArray(json)
        buildList {
            for (i in 0 until array.length()) {
                val item = array.optJSONObject(i) ?: continue
                val action = item.optString("action", "").trim()
                if (action.isEmpty()) continue
                add(
                    BroadcastSpec(
                        action = action,
                        requestAction = item.optString("request_action", "").ifBlank { null },
                        requestPackage = item.optString("request_package", "").ifBlank { null },
                        keyExtra = item.optString("key_extra", "").ifBlank { null },
                    ),
                )
            }
        }
    }.getOrDefault(emptyList())
}
