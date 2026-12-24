package expo.modules.transcriptico

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.core.content.ContextCompat
import expo.modules.kotlin.modules.Module
import expo.modules.kotlin.modules.ModuleDefinition
import org.json.JSONArray
import org.json.JSONObject
import kotlin.concurrent.thread

class TranscripticoModule : Module() {
  private var mic: MicCapture? = null
  private var waiterStarted = false

  override fun definition() = ModuleDefinition {
    Name("Transcriptico")
    Events("onEngine", "onFocus", "onDictate")

    OnCreate {
      moduleInstance = this@TranscripticoModule
      InsertService.listener = { key, ours ->
        sendEvent("onFocus", mapOf("key" to key, "ours" to ours))
      }
      startWaiter()
    }

    OnDestroy {
      mic?.stop()
      if (moduleInstance === this@TranscripticoModule) moduleInstance = null
    }

    AsyncFunction("setModelsDir") { path: String ->
      EngineBridge.nativeSetModelsDir(path)
    }
    AsyncFunction("setPreferred") { languages: List<String> ->
      EngineBridge.nativeSetPreferred(JSONArray(languages).toString())
    }
    AsyncFunction("prepare") {
      EngineBridge.nativePrepare()
    }
    AsyncFunction("start") { preferred: List<String>, autoStop: Boolean, silenceSeconds: Double, followFocus: Boolean ->
      EngineBridge.nativeStart(JSONArray(preferred).toString(), autoStop, silenceSeconds.toFloat(), followFocus)
    }
    AsyncFunction("stop") { EngineBridge.nativeStop() }
    AsyncFunction("cancel") { EngineBridge.nativeCancel() }
    AsyncFunction("setLanguage") { code: String -> EngineBridge.nativeSetLanguage(code) }
    AsyncFunction("detectAny") { EngineBridge.nativeDetectAny() }
    AsyncFunction("newFocus") { EngineBridge.nativeNewFocus() }

    AsyncFunction("startMic") {
      val context = appContext.reactContext ?: throw Exception("No microphone found")
      if (ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
        throw Exception("Cannot start microphone")
      }
      mic?.stop()
      val capture = MicCapture(
        onChunk = { pcm -> EngineBridge.nativeAudio(pcm, pcm.size) },
        onError = { message ->
          sendEvent("onEngine", mapOf("type" to "error", "text" to message))
        },
      )
      mic = capture
      capture.start()
    }
    AsyncFunction("stopMic") {
      mic?.stop()
      mic = null
    }
    AsyncFunction("insertText") { text: String ->
      try {
        InsertService.instance?.insertText(text) ?: false
      } catch (_: Exception) {
        false
      }
    }
    AsyncFunction("deleteInserted") { text: String ->
      try {
        InsertService.instance?.deleteInserted(text) ?: false
      } catch (_: Exception) {
        false
      }
    }
    AsyncFunction("hasTarget") {
      try {
        InsertService.instance?.hasTarget() ?: false
      } catch (_: Exception) {
        false
      }
    }
    AsyncFunction("restoreTarget") {
      try {
        InsertService.instance?.restoreTarget()
      } catch (_: Exception) {
      }
    }
    AsyncFunction("rememberTarget") {
      try {
        InsertService.instance?.rememberTarget()
      } catch (_: Exception) {
      }
    }
    AsyncFunction("requestMicrophone") {
      val context = appContext.reactContext ?: return@AsyncFunction false
      ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    }
    AsyncFunction("permissionState") {
      val context = appContext.reactContext
      val micGranted = context != null &&
        ContextCompat.checkSelfPermission(context, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
      mapOf(
        "microphone" to micGranted,
        "overlay" to (context != null && Settings.canDrawOverlays(context)),
        "accessibility" to InsertService.enabled(context),
        "keyboard" to false,
      )
    }
    AsyncFunction("openOverlaySettings") {
      val context = appContext.reactContext
      if (context != null) {
        val intent = Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:${context.packageName}"))
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
      }
    }
    AsyncFunction("openAccessibilitySettings") {
      val context = appContext.reactContext
      if (context != null) {
        val intent = Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)
        intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(intent)
      }
    }
    AsyncFunction("openKeyboardSettings") {}
    AsyncFunction("setOverlayVisible") { visible: Boolean ->
      val context = appContext.reactContext ?: return@AsyncFunction Unit
      if (visible) {
        if (!Settings.canDrawOverlays(context)) return@AsyncFunction Unit
        if (OverlayService.dismissedUntilForeground) return@AsyncFunction Unit
        val intent = Intent(context, OverlayService::class.java)
        if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent) else context.startService(intent)
      } else {
        OverlayService.dismissedUntilForeground = false
        context.stopService(Intent(context, OverlayService::class.java))
      }
      Unit
    }
    AsyncFunction("setOverlayTranscript") { text: String, status: String ->
      val context = appContext.reactContext ?: return@AsyncFunction Unit
      val intent = Intent(context, OverlayService::class.java)
      intent.action = OverlayService.ACTION_TRANSCRIPT
      intent.putExtra("text", text)
      intent.putExtra("status", status)
      if (OverlayService.instance != null) {
        context.startService(intent)
      }
      Unit
    }
    AsyncFunction("setOverlayState") { json: String ->
      OverlayService.instance?.applyState(json)
    }
    AsyncFunction("setStartOnBoot") { enabled: Boolean ->
      val context = appContext.reactContext ?: return@AsyncFunction Unit
      context.getSharedPreferences("transcriptico", Context.MODE_PRIVATE)
        .edit()
        .putBoolean("start_on_boot", enabled)
        .apply()
    }
    AsyncFunction("copyText") { text: String ->
      val context = appContext.reactContext ?: return@AsyncFunction Unit
      val clipboard = context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
      clipboard.setPrimaryClip(ClipData.newPlainText("transcriptico", text))
    }
  }

  private fun startWaiter() {
    if (waiterStarted) return
    waiterStarted = true
    thread(name = "transcriptico-events", isDaemon = true) {
      while (true) {
        val json = EngineBridge.nativeWaitEvent() ?: break
        val obj = JSONObject(json)
        val payload = mutableMapOf<String, Any?>()
        val keys = obj.keys()
        while (keys.hasNext()) {
          val key = keys.next()
          val value = obj.get(key)
          payload[key] = if (value == JSONObject.NULL) null else value
        }
        sendEvent("onEngine", payload)
      }
    }
  }

  companion object {
    @Volatile var moduleInstance: TranscripticoModule? = null

    fun emitDictate(action: String, code: String? = null) {
      val payload = mutableMapOf<String, Any?>("action" to action)
      if (code != null) payload["code"] = code
      moduleInstance?.sendEvent("onDictate", payload)
    }
  }
}
