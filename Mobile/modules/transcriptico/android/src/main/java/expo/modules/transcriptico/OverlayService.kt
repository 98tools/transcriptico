package expo.modules.transcriptico

import android.animation.AnimatorSet
import android.animation.ObjectAnimator
import android.animation.ValueAnimator
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.Service
import android.content.Intent
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.Color
import android.graphics.Outline
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewOutlineProvider
import android.view.WindowManager
import android.view.animation.AccelerateDecelerateInterpolator
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs

class OverlayService : Service() {
  private val handler = Handler(Looper.getMainLooper())
  private var windowManager: WindowManager? = null
  private var host: FrameLayout? = null
  private var params: WindowManager.LayoutParams? = null
  private var fab: FrameLayout? = null
  private var fabIcon: ImageView? = null
  private var halo: View? = null
  private var liveDot: View? = null
  private var panel: LinearLayout? = null
  private var panelLogo: ImageView? = null
  private var statusView: TextView? = null
  private var transcriptView: TextView? = null
  private var languageRow: LinearLayout? = null
  private var languageScroll: HorizontalScrollView? = null
  private var dictateButton: TextView? = null
  private var cancelButton: TextView? = null
  private var copyButton: TextView? = null
  private var closeButton: TextView? = null
  private var hideButton: TextView? = null
  private var expanded = false
  private var moreOpen = false
  private var lastJson = "{}"
  private var lastDictating = false
  private var lastMode = "hidden"
  private var viewsAttached = false
  private var pulse: AnimatorSet? = null
  private var pulseOnPanel = false
  private val collapseIdle = Runnable { if (!lastDictating) collapse() }
  private val collapseAfterFinish = Runnable { collapse() }
  private val pollKeyboard = object : Runnable {
    override fun run() {
      syncKeyboard()
      handler.postDelayed(this, 280)
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    instance = this
    startInForeground()
    if (Settings.canDrawOverlays(this)) prepareOverlay()
    handler.post(pollKeyboard)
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
    stopPulse()
    handler.removeCallbacksAndMessages(null)
    detachViews()
    host = null
    if (instance === this) instance = null
    super.onDestroy()
  }

  fun syncKeyboard() {
    if (Looper.myLooper() != Looper.getMainLooper()) {
      handler.post { syncKeyboard() }
      return
    }
    val open = try {
      InsertService.instance?.keyboardOpen() == true
    } catch (_: Exception) {
      false
    }
    if (open) attachViews() else detachViews()
  }

  fun applyState(json: String) {
    if (Looper.myLooper() != Looper.getMainLooper()) {
      handler.post { applyState(json) }
      return
    }
    lastJson = json
    val state = parse(json)
    val dictating = state.optBoolean("dictating", false)
    val mode = state.optString("mode", "hidden")
    val status = state.optString("status", "transcriptico")
    val transcript = state.optString("transcript", "")
    paint(dictating)
    statusView?.text = status.ifBlank { "transcriptico" }
    transcriptView?.text = when {
      transcript.isNotBlank() -> transcript
      dictating -> "Listening…"
      mode == "error" -> status
      mode == "setup" -> status
      else -> "Hold the logo for languages, copy, and cancel."
    }
    dictateButton?.text = when {
      mode == "error" -> "Close"
      dictating -> "Done"
      else -> "Dictate"
    }
    cancelButton?.visibility = if (dictating) View.VISIBLE else View.GONE
    copyButton?.visibility = if (transcript.isNotBlank()) View.VISIBLE else View.GONE
    renderLanguages(state, dictating)
    updateFabState(dictating)
    val wasBusy = lastDictating || lastMode == "setup" || lastMode == "error"
    if (mode == "error" || mode == "setup") {
      expand()
    } else if (wasBusy && !dictating && expanded) {
      handler.removeCallbacks(collapseAfterFinish)
      handler.postDelayed(collapseAfterFinish, 1400)
    }
    lastDictating = dictating
    lastMode = mode
  }

  private fun prepareOverlay() {
    windowManager = getSystemService(WINDOW_SERVICE) as WindowManager
    host = FrameLayout(this)
    fab = buildFab()
    panel = buildPanel()
    host?.addView(fab)
    host?.addView(panel)
    val type = if (Build.VERSION.SDK_INT >= 26) {
      WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY
    } else {
      @Suppress("DEPRECATION")
      WindowManager.LayoutParams.TYPE_PHONE
    }
    params = WindowManager.LayoutParams(
      collapsedSize(),
      collapsedSize(),
      type,
      WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or
        WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL or
        WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN,
      PixelFormat.TRANSLUCENT,
    ).apply {
      gravity = Gravity.BOTTOM or Gravity.END
      x = dp(12)
      y = dp(96)
    }
    collapse()
    applyState(lastJson)
    syncKeyboard()
  }

  private fun attachViews() {
    if (viewsAttached) return
    val view = host ?: return
    val layout = params ?: return
    try {
      windowManager?.addView(view, layout)
      viewsAttached = true
      if (expanded) expand() else collapse()
      updateFabState(lastDictating)
    } catch (_: Exception) {
      viewsAttached = false
    }
  }

  private fun detachViews() {
    if (!viewsAttached) return
    stopPulse()
    val view = host ?: return
    try {
      windowManager?.removeView(view)
    } catch (_: Exception) {
    }
    viewsAttached = false
  }

  private fun buildFab(): FrameLayout {
    val size = collapsedSize()
    halo = View(this).apply {
      layoutParams = FrameLayout.LayoutParams(size, size, Gravity.CENTER)
      background = oval(Color.parseColor("#661565C0"))
      visibility = View.GONE
    }
    fabIcon = ImageView(this).apply {
      setImageResource(R.drawable.transcriptico_logo)
      scaleType = ImageView.ScaleType.CENTER_CROP
      layoutParams = FrameLayout.LayoutParams(dp(56), dp(56), Gravity.CENTER)
      clipToOutline = true
      outlineProvider = object : ViewOutlineProvider() {
        override fun getOutline(view: View, outline: Outline) {
          outline.setOval(0, 0, view.width, view.height)
        }
      }
    }
    liveDot = View(this).apply {
      layoutParams = FrameLayout.LayoutParams(dp(12), dp(12), Gravity.TOP or Gravity.END).apply {
        topMargin = dp(8)
        marginEnd = dp(8)
      }
      background = oval(Color.parseColor("#FF3B30"))
      visibility = View.GONE
    }
    return FrameLayout(this).apply {
      layoutParams = FrameLayout.LayoutParams(size, size)
      elevation = dp(10).toFloat()
      addView(halo)
      addView(fabIcon)
      addView(liveDot)
      setOnTouchListener(
        dragListener(
          onTap = { toggleFromIcon() },
          onLongPress = { expand() },
        ),
      )
    }
  }

  private fun buildPanel(): LinearLayout {
    val layout = LinearLayout(this).apply {
      orientation = LinearLayout.VERTICAL
      setPadding(dp(16), dp(14), dp(16), dp(14))
      visibility = View.GONE
    }
    val header = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      gravity = Gravity.CENTER_VERTICAL
    }
    panelLogo = ImageView(this).apply {
      setImageResource(R.drawable.transcriptico_logo)
      scaleType = ImageView.ScaleType.CENTER_CROP
      layoutParams = LinearLayout.LayoutParams(dp(28), dp(28)).apply { marginEnd = dp(10) }
      clipToOutline = true
      outlineProvider = object : ViewOutlineProvider() {
        override fun getOutline(view: View, outline: Outline) {
          outline.setOval(0, 0, view.width, view.height)
        }
      }
      setOnClickListener { toggleFromIcon() }
    }
    statusView = TextView(this).apply {
      textSize = 13f
      text = "transcriptico"
      layoutParams = LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f)
    }
    closeButton = iconButton("✕") { collapse() }
    header.addView(panelLogo)
    header.addView(statusView)
    header.addView(closeButton)
    header.setOnTouchListener(dragListener())

    val transcriptScroll = ScrollView(this).apply {
      layoutParams = LinearLayout.LayoutParams(
        LinearLayout.LayoutParams.MATCH_PARENT,
        dp(84),
      )
    }
    transcriptView = TextView(this).apply {
      textSize = 16f
      text = "Hold the logo for languages, copy, and cancel."
      setTextIsSelectable(true)
    }
    transcriptScroll.addView(transcriptView)

    languageRow = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      visibility = View.GONE
    }
    languageScroll = HorizontalScrollView(this).apply {
      visibility = View.GONE
      addView(languageRow)
    }

    dictateButton = pill("Dictate", filled = true) {
      if (parse(lastJson).optString("mode") == "error") collapse() else toggleFromIcon()
    }
    cancelButton = pill("Cancel", filled = false) { TranscripticoModule.emitDictate("cancel") }.apply {
      visibility = View.GONE
    }
    copyButton = pill("Copy", filled = false) { TranscripticoModule.emitDictate("copy") }.apply {
      visibility = View.GONE
    }
    hideButton = pill("Hide", filled = false) { hideUntilForeground() }
    val actions = LinearLayout(this).apply {
      orientation = LinearLayout.HORIZONTAL
      gravity = Gravity.CENTER_VERTICAL
      addView(dictateButton)
      addView(space(8))
      addView(cancelButton)
      addView(space(8))
      addView(copyButton)
      addView(space(8))
      addView(hideButton)
    }

    layout.addView(header)
    layout.addView(space(8, vertical = true))
    layout.addView(transcriptScroll)
    layout.addView(languageScroll)
    layout.addView(space(12, vertical = true))
    layout.addView(actions)
    return layout
  }

  private fun expand() {
    handler.removeCallbacks(collapseIdle)
    handler.removeCallbacks(collapseAfterFinish)
    expanded = true
    fab?.visibility = View.GONE
    panel?.visibility = View.VISIBLE
    updateWindow(expanded = true)
    if (lastDictating) startPulse() else stopPulse()
    if (!lastDictating) {
      handler.postDelayed(collapseIdle, 8000)
    }
  }

  private fun collapse() {
    handler.removeCallbacks(collapseIdle)
    handler.removeCallbacks(collapseAfterFinish)
    expanded = false
    moreOpen = false
    panel?.visibility = View.GONE
    fab?.visibility = View.VISIBLE
    updateWindow(expanded = false)
    updateFabState(lastDictating)
  }

  private fun hideUntilForeground() {
    dismissedUntilForeground = true
    stopSelf()
  }

  private fun updateWindow(expanded: Boolean) {
    val view = host ?: return
    val layout = params ?: return
    if (expanded) {
      layout.width = panelWidth()
      layout.height = WindowManager.LayoutParams.WRAP_CONTENT
    } else {
      layout.width = collapsedSize()
      layout.height = collapsedSize()
    }
    if (viewsAttached) windowManager?.updateViewLayout(view, layout)
  }

  private fun renderLanguages(state: JSONObject, dictating: Boolean) {
    val row = languageRow ?: return
    val scroll = languageScroll ?: return
    row.removeAllViews()
    if (!dictating) {
      row.visibility = View.GONE
      scroll.visibility = View.GONE
      return
    }
    row.visibility = View.VISIBLE
    scroll.visibility = View.VISIBLE
    val languages = state.optJSONArray("languages") ?: JSONArray()
    val active = state.optString("languageCode")
    val detectAny = state.optBoolean("detectAny", false)
    val shown = if (moreOpen) languages.length() else minOf(4, languages.length())
    for (i in 0 until shown) {
      val item = languages.optJSONObject(i) ?: continue
      val code = item.optString("code")
      val name = item.optString("name", code)
      row.addView(chip(name, !detectAny && code == active) {
        TranscripticoModule.emitDictate("lang", code)
        bumpIdle()
      })
    }
    row.addView(chip("Any", detectAny) {
      TranscripticoModule.emitDictate("any")
      bumpIdle()
    })
    if (languages.length() > 4) {
      row.addView(chip(if (moreOpen) "Less" else "More", false) {
        moreOpen = !moreOpen
        applyState(lastJson)
      })
    }
  }

  private fun toggleFromIcon() {
    bumpIdle()
    if (TranscripticoModule.moduleInstance == null) {
      val intent = Intent(Intent.ACTION_VIEW, android.net.Uri.parse("transcriptico://dictate"))
      intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
      startActivity(intent)
      return
    }
    TranscripticoModule.emitDictate("toggle")
  }

  private fun updateFabState(dictating: Boolean) {
    fab?.alpha = if (dictating) 1f else 0.46f
    fabIcon?.alpha = if (dictating) 1f else 0.72f
    liveDot?.visibility = if (dictating && !expanded) View.VISIBLE else View.GONE
    panelLogo?.alpha = if (dictating) 1f else 0.8f
    if (dictating) startPulse() else stopPulse()
  }

  private fun startPulse() {
    if (pulse?.isRunning == true && pulseOnPanel == expanded) return
    stopPulse()
    val ring = halo ?: return
    val icon = if (expanded) panelLogo else fabIcon
    pulseOnPanel = expanded
    ring.visibility = if (expanded) View.GONE else View.VISIBLE
    val ringScaleX = ObjectAnimator.ofFloat(ring, View.SCALE_X, 0.86f, 1.12f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    val ringScaleY = ObjectAnimator.ofFloat(ring, View.SCALE_Y, 0.86f, 1.12f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    val ringAlpha = ObjectAnimator.ofFloat(ring, View.ALPHA, 0.25f, 0.8f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    val iconScaleX = ObjectAnimator.ofFloat(icon, View.SCALE_X, 1f, 1.08f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    val iconScaleY = ObjectAnimator.ofFloat(icon, View.SCALE_Y, 1f, 1.08f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    val dotAlpha = ObjectAnimator.ofFloat(liveDot, View.ALPHA, 0.35f, 1f).apply {
      repeatMode = ValueAnimator.REVERSE
      repeatCount = ValueAnimator.INFINITE
    }
    pulse = AnimatorSet().apply {
      duration = 720
      interpolator = AccelerateDecelerateInterpolator()
      playTogether(ringScaleX, ringScaleY, ringAlpha, iconScaleX, iconScaleY, dotAlpha)
      start()
    }
  }

  private fun stopPulse() {
    pulse?.cancel()
    pulse = null
    pulseOnPanel = false
    halo?.visibility = View.GONE
    halo?.scaleX = 1f
    halo?.scaleY = 1f
    halo?.alpha = 1f
    fabIcon?.scaleX = 1f
    fabIcon?.scaleY = 1f
    panelLogo?.scaleX = 1f
    panelLogo?.scaleY = 1f
    liveDot?.alpha = 1f
  }

  private fun paint(dictating: Boolean) {
    val dark = isDark()
    panel?.background = roundRect(if (dark) Color.parseColor("#F2171E2B") else Color.parseColor("#F7FFFFFF"), dp(28).toFloat())
    halo?.background = oval(if (dictating) Color.parseColor("#881565C0") else Color.parseColor("#331565C0"))
    val text = if (dark) Color.parseColor("#E6EAF2") else Color.parseColor("#1A1C1E")
    val muted = if (dark) Color.parseColor("#B4BCCB") else Color.parseColor("#4B5563")
    statusView?.setTextColor(muted)
    transcriptView?.setTextColor(text)
    closeButton?.setTextColor(text)
    dictateButton?.setTextColor(if (dark) Color.parseColor("#003258") else Color.WHITE)
    dictateButton?.background = roundRect(if (dark) Color.parseColor("#8ECAFF") else Color.parseColor("#1565C0"), dp(20).toFloat())
    cancelButton?.setTextColor(text)
    copyButton?.setTextColor(text)
    hideButton?.setTextColor(text)
    val tonal = roundRect(if (dark) Color.parseColor("#232C3B") else Color.parseColor("#E7EEF7"), dp(20).toFloat())
    cancelButton?.background = tonal
    copyButton?.background = roundRect(if (dark) Color.parseColor("#232C3B") else Color.parseColor("#E7EEF7"), dp(20).toFloat())
    hideButton?.background = roundRect(if (dark) Color.parseColor("#232C3B") else Color.parseColor("#E7EEF7"), dp(20).toFloat())
  }

  private fun chip(label: String, selected: Boolean, onClick: () -> Unit): TextView {
    val dark = isDark()
    return TextView(this).apply {
      text = label
      textSize = 13f
      setTextColor(
        if (selected) {
          if (dark) Color.parseColor("#003258") else Color.WHITE
        } else if (dark) {
          Color.parseColor("#E6EAF2")
        } else {
          Color.parseColor("#1A1C1E")
        },
      )
      setPadding(dp(12), dp(8), dp(12), dp(8))
      background = roundRect(
        if (selected) {
          if (dark) Color.parseColor("#8ECAFF") else Color.parseColor("#1565C0")
        } else if (dark) {
          Color.parseColor("#232C3B")
        } else {
          Color.parseColor("#E7EEF7")
        },
        dp(16).toFloat(),
      )
      setOnClickListener { onClick() }
      val lp = LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT)
      lp.marginEnd = dp(6)
      layoutParams = lp
    }
  }

  private fun pill(label: String, filled: Boolean, onClick: () -> Unit): TextView {
    return TextView(this).apply {
      text = label
      textSize = 14f
      gravity = Gravity.CENTER
      setPadding(dp(14), dp(10), dp(14), dp(10))
      setOnClickListener { onClick() }
      minHeight = dp(40)
    }
  }

  private fun iconButton(label: String, onClick: () -> Unit): TextView {
    return TextView(this).apply {
      text = label
      textSize = 16f
      gravity = Gravity.CENTER
      layoutParams = LinearLayout.LayoutParams(dp(36), dp(36))
      setOnClickListener { onClick() }
    }
  }

  private fun dragListener(onTap: (() -> Unit)? = null, onLongPress: (() -> Unit)? = null): View.OnTouchListener {
    var downX = 0f
    var downY = 0f
    var startX = 0
    var startY = 0
    var dragged = false
    var longPressed = false
    val longPress = Runnable {
      if (!dragged) {
        longPressed = true
        onLongPress?.invoke()
      }
    }
    return View.OnTouchListener { _, event ->
      val layout = params ?: return@OnTouchListener false
      when (event.action) {
        MotionEvent.ACTION_DOWN -> {
          downX = event.rawX
          downY = event.rawY
          startX = layout.x
          startY = layout.y
          dragged = false
          longPressed = false
          if (onLongPress != null) handler.postDelayed(longPress, 480)
          true
        }
        MotionEvent.ACTION_MOVE -> {
          val dx = (event.rawX - downX).toInt()
          val dy = (event.rawY - downY).toInt()
          if (abs(dx) > dp(6) || abs(dy) > dp(6)) {
            dragged = true
            handler.removeCallbacks(longPress)
          }
          if (dragged) {
            layout.x = (startX - dx).coerceAtLeast(0)
            layout.y = (startY - dy).coerceAtLeast(0)
            if (viewsAttached) host?.let { windowManager?.updateViewLayout(it, layout) }
          }
          true
        }
        MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
          handler.removeCallbacks(longPress)
          if (!dragged && !longPressed) onTap?.invoke()
          true
        }
        else -> false
      }
    }
  }

  private fun bumpIdle() {
    if (!lastDictating && expanded) {
      handler.removeCallbacks(collapseIdle)
      handler.postDelayed(collapseIdle, 8000)
    }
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

  private fun parse(json: String): JSONObject = try {
    JSONObject(json)
  } catch (_: Exception) {
    JSONObject()
  }

  private fun isDark(): Boolean {
    return (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES
  }

  private fun collapsedSize(): Int = dp(72)

  private fun panelWidth(): Int {
    val screen = resources.displayMetrics.widthPixels
    return minOf(dp(328), screen - dp(24))
  }

  private fun dp(value: Int): Int = (value * resources.displayMetrics.density).toInt()

  private fun oval(color: Int) = GradientDrawable().apply {
    shape = GradientDrawable.OVAL
    setColor(color)
  }

  private fun roundRect(color: Int, radius: Float) = GradientDrawable().apply {
    setColor(color)
    cornerRadius = radius
  }

  private fun space(size: Int, vertical: Boolean = false): View {
    return View(this).apply {
      layoutParams = if (vertical) {
        LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(size))
      } else {
        LinearLayout.LayoutParams(dp(size), 1)
      }
    }
  }

  companion object {
    const val ACTION_TRANSCRIPT = "expo.modules.transcriptico.TRANSCRIPT"
    const val ACTION_STATE = "expo.modules.transcriptico.STATE"
    const val ACTION_HIDE = "expo.modules.transcriptico.HIDE"
    @Volatile var instance: OverlayService? = null
    @Volatile var dismissedUntilForeground = false
  }
}
