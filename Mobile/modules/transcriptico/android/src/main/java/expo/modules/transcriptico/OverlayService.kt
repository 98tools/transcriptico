package expo.modules.transcriptico

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.PixelFormat
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.WindowManager
import android.widget.Button
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject

class OverlayService : Service() {
  private var windowManager: WindowManager? = null
  private var root: LinearLayout? = null
  private var statusView: TextView? = null
  private var transcriptView: TextView? = null
  private var languageRow: LinearLayout? = null
  private var dictateButton: Button? = null
  private var cancelButton: Button? = null
  private var copyButton: Button? = null
  private var moreOpen = false
  private var lastJson = "{}"

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    instance = this
    startInForeground()
    if (Settings.canDrawOverlays(this)) showBubble()
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    when (intent?.action) {
      ACTION_STATE -> applyState(intent.getStringExtra("json") ?: lastJson)
      ACTION_TRANSCRIPT -> {
        val json = JSONObject(lastJson)
        json.put("status", intent.getStringExtra("status") ?: json.optString("status"))
        json.put("transcript", intent.getStringExtra("text") ?: json.optString("transcript"))
        applyState(json.toString())
      }
      ACTION_HIDE -> stopSelf()
    }
    return START_STICKY
  }

  override fun onDestroy() {
    root?.let { windowManager?.removeView(it) }
    root = null
    if (instance === this) instance = null
    super.onDestroy()
  }

  fun applyState(json: String) {
    if (Looper.myLooper() != Looper.getMainLooper()) {
      Handler(Looper.getMainLooper()).post { applyState(json) }
      return
    }
    lastJson = json
    val state = try {
      JSONObject(json)
    } catch (_: Exception) {
      JSONObject()
    }
    val dark = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
    val textColor = if (dark) Color.parseColor("#F3F3F3") else Color.parseColor("#1A1A1A")
    val muted = if (dark) Color.parseColor("#B4B4B4") else Color.parseColor("#5A5A5A")
    val bg = if (dark) Color.parseColor("#F2202020") else Color.parseColor("#F2FFFFFF")
    root?.setBackgroundColor(bg)
    statusView?.setTextColor(muted)
    transcriptView?.setTextColor(textColor)
    val dictating = state.optBoolean("dictating", false)
    val mode = state.optString("mode", "hidden")
    val status = state.optString("status", "transcriptico")
    val transcript = state.optString("transcript", "")
    statusView?.text = status.ifBlank { "transcriptico" }
    transcriptView?.text = when {
      transcript.isNotBlank() -> transcript
      dictating -> "Listening…"
      else -> "Dictate"
    }
    dictateButton?.text = when {
      mode == "error" -> "Close"
      dictating -> "Done"
      else -> "Dictate"
    }
    cancelButton?.visibility = if (dictating) android.view.View.VISIBLE else android.view.View.GONE
    copyButton?.visibility = if (transcript.isNotBlank()) android.view.View.VISIBLE else android.view.View.GONE
    renderLanguages(state, dictating, textColor)
  }

  private fun renderLanguages(state: JSONObject, dictating: Boolean, textColor: Int) {
    val row = languageRow ?: return
    row.removeAllViews()
    if (!dictating) {
      row.visibility = android.view.View.GONE
      return
    }
    row.visibility = android.view.View.VISIBLE
    val languages = state.optJSONArray("languages") ?: JSONArray()
    val active = state.optString("languageCode")
    val detectAny = state.optBoolean("detectAny", false)
    val shown = if (moreOpen) languages.length() else minOf(4, languages.length())
    for (i in 0 until shown) {
      val item = languages.optJSONObject(i) ?: continue
      val code = item.optString("code")
      val name = item.optString("name", code)
      row.addView(chip(name, textColor, !detectAny && code == active) {
        TranscripticoModule.emitDictate("lang", code)
      })
    }
    row.addView(chip("Any", textColor, detectAny) {
      TranscripticoModule.emitDictate("any")
    })
    if (languages.length() > 4) {
      row.addView(chip(if (moreOpen) "Less" else "More", textColor, false) {
        moreOpen = !moreOpen
        applyState(lastJson)
      })
    }
  }

  private fun chip(label: String, textColor: Int, selected: Boolean, onClick: () -> Unit): Button {
    return Button(this).apply {
      text = label
      setTextColor(textColor)
      setBackgroundColor(if (selected) Color.parseColor("#605FCDFF") else Color.TRANSPARENT)
      setOnClickListener { onClick() }
    }
  }

  private fun showBubble() {
    windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
    val layout = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      setPadding(28, 20, 28, 20)
    }
    statusView = TextView(this).apply {
      textSize = 13f
      text = "transcriptico"
    }
    val transcriptScroll = ScrollView(this)
    transcriptView = TextView(this).apply {
      textSize = 16f
      text = "Dictate"
      setTextIsSelectable(true)
    }
    transcriptScroll.addView(transcriptView)
    languageRow = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      visibility = android.view.View.GONE
    }
    val languageScroll = HorizontalScrollView(this)
    languageScroll.addView(languageRow)
    dictateButton = Button(this).apply {
      text = "Dictate"
      setOnClickListener { startDictateFromOverlay() }
    }
    cancelButton = Button(this).apply {
      text = "Cancel"
      visibility = android.view.View.GONE
      setOnClickListener { TranscripticoModule.emitDictate("cancel") }
    }
    copyButton = Button(this).apply {
      text = "Copy"
      visibility = android.view.View.GONE
      setOnClickListener { TranscripticoModule.emitDictate("copy") }
    }
    val settings = Button(this).apply {
      text = "Settings"
      setOnClickListener { openAppScreen("settings") }
    }
    val history = Button(this).apply {
      text = "History"
      setOnClickListener { openAppScreen("history") }
    }
    val primary = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      addView(dictateButton)
      addView(cancelButton)
      addView(copyButton)
    }
    val secondary = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      addView(settings)
      addView(history)
    }
    layout.addView(statusView)
    layout.addView(transcriptScroll)
    layout.addView(languageScroll)
    layout.addView(primary)
    layout.addView(secondary)
    val type = if (Build.VERSION.SDK_INT >= 26) {
      WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
    } else {
      @Suppress("DEPRECATION")
      WindowManager.LayoutParams.TYPE_PHONE
    }
    val params = WindowManager.LayoutParams(
      WindowManager.LayoutParams.WRAP_CONTENT,
      WindowManager.LayoutParams.WRAP_CONTENT,
      type,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
      PixelFormat.TRANSLUCENT,
    )
    params.gravity = Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL
    params.y = 140
    params.width = (resources.displayMetrics.widthPixels * 0.92f).toInt()
    windowManager?.addView(layout, params)
    root = layout
    applyState(lastJson)
  }

  private fun openAppScreen(screen: String) {
    val launch = packageManager.getLaunchIntentForPackage(packageName)
    if (launch != null) {
      launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP)
      startActivity(launch)
    }
    TranscripticoModule.emitDictate(screen)
  }

  private fun startDictateFromOverlay() {
    if (TranscripticoModule.moduleInstance == null) {
      val intent = Intent(Intent.ACTION_VIEW, android.net.Uri.parse("transcriptico://dictate"))
      intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      startActivity(intent)
      return
    }
    TranscripticoModule.emitDictate("toggle")
  }

  private fun startInForeground() {
    val notification = notification()
    if (Build.VERSION.SDK_INT >= 34) {
      startForeground(7, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE)
    } else {
      startForeground(7, notification)
    }
  }

  private fun notification(): Notification {
    val channelId = "transcriptico"
    if (Build.VERSION.SDK_INT >= 26) {
      val manager = getSystemService(NotificationManager::class.java)
      manager.createNotificationChannel(
        NotificationChannel(channelId, "transcriptico", NotificationManager.IMPORTANCE_LOW),
      )
    }
    val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, channelId) else Notification.Builder(this)
    return builder
      .setContentTitle("transcriptico")
      .setContentText("Dictate into the text box you are using")
      .setSmallIcon(android.R.drawable.ic_btn_speak_now)
      .build()
  }

  companion object {
    const val ACTION_TRANSCRIPT = "expo.modules.transcriptico.TRANSCRIPT"
    const val ACTION_STATE = "expo.modules.transcriptico.STATE"
    const val ACTION_HIDE = "expo.modules.transcriptico.HIDE"
    @Volatile var instance: OverlayService? = null
  }
}
