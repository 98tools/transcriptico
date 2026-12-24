package expo.modules.transcriptico

import android.accessibilityservice.AccessibilityService
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Rect
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityWindowInfo
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class InsertService : AccessibilityService() {
  private val main = Handler(Looper.getMainLooper())

  override fun onServiceConnected() {
    instance = this
    OverlayService.instance?.syncKeyboard()
  }

  override fun onAccessibilityEvent(event: AccessibilityEvent?) {
    if (event == null) return
    val type = event.eventType
    if (type == AccessibilityEvent.TYPE_WINDOWS_CHANGED ||
      type == AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
    ) {
      OverlayService.instance?.syncKeyboard()
    }
    if (type != AccessibilityEvent.TYPE_VIEW_FOCUSED &&
      type != AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED &&
      type != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED &&
      type != AccessibilityEvent.TYPE_WINDOWS_CHANGED
    ) {
      return
    }
    val pkg = event.packageName?.toString()
    if (pkg == packageName) {
      listener?.invoke("ours", true)
      return
    }
    val key = focusedKey() ?: return
    if (key != lastKey) {
      lastKey = key
      listener?.invoke(key, false)
    }
  }

  override fun onInterrupt() {}

  override fun onDestroy() {
    if (instance === this) instance = null
    OverlayService.instance?.syncKeyboard()
    super.onDestroy()
  }

  fun keyboardOpen(): Boolean = onMain {
    val list = windows ?: return@onMain false
    for (window in list) {
      if (window.type != AccessibilityWindowInfo.TYPE_INPUT_METHOD) continue
      val bounds = Rect()
      window.getBoundsInScreen(bounds)
      if (bounds.height() > 80) return@onMain true
    }
    false
  }

  fun focusedKey(): String? = onMain {
    val node = targetNode() ?: return@onMain null
    val bounds = Rect()
    node.getBoundsInScreen(bounds)
    "${node.windowId}:${node.viewIdResourceName}:${node.className}:${bounds.flattenToString()}"
  }

  fun hasTarget(): Boolean = onMain { targetNode() != null }

  fun rememberTarget() {
    onMain {
      remembered = targetNode()?.let { AccessibilityNodeInfo.obtain(it) }
    }
  }

  fun restoreTarget() {
    onMain {
      val node = refreshed(remembered) ?: targetNode() ?: return@onMain
      node.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
      node.performAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS)
    }
  }

  fun insertText(text: String): Boolean = onMain {
    if (text.isEmpty()) return@onMain true
    val node = targetNode() ?: return@onMain false
    if (node.isPassword) return@onMain false
    node.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
    val current = fieldText(node)
    val start = selectionStart(node, current.length)
    val end = selectionEnd(node, start, current.length)
    val next = current.substring(0, start) + text + current.substring(end)
    if (setText(node, next, start + text.length, text)) return@onMain true
    pasteText(node, text)
  }

  fun deleteInserted(text: String): Boolean = onMain {
    if (text.isEmpty()) return@onMain true
    val node = targetNode() ?: return@onMain false
    val current = fieldText(node)
    val end = selectionEnd(node, 0, current.length)
    val prefix = current.substring(0, end)
    if (!prefix.endsWith(text)) return@onMain false
    val next = prefix.dropLast(text.length) + current.substring(end)
    setText(node, next, end - text.length, "")
  }

  private fun setText(node: AccessibilityNodeInfo, text: String, cursor: Int, piece: String): Boolean {
    val live = refreshed(node) ?: node
    val args = Bundle()
    args.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
    val wrote = live.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
    val sel = Bundle()
    sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, cursor)
    sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, cursor)
    live.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel)
    if (!wrote) return false
    if (piece.isEmpty()) return true
    live.refresh()
    val after = fieldText(live)
    if (after == text || after.contains(piece)) return true
    if (after.isEmpty()) return true
    return false
  }

  private fun pasteText(node: AccessibilityNodeInfo, text: String): Boolean {
    val live = refreshed(node) ?: node
    live.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
    val clipboard = getSystemService(CLIPBOARD_SERVICE) as ClipboardManager
    val previous = clipboard.primaryClip
    clipboard.setPrimaryClip(ClipData.newPlainText("transcriptico", text))
    val pasted = live.performAction(AccessibilityNodeInfo.ACTION_PASTE)
    main.postDelayed({
      try {
        if (previous != null) clipboard.setPrimaryClip(previous)
      } catch (_: Exception) {
      }
    }, 500)
    if (!pasted) return false
    live.refresh()
    val after = fieldText(live)
    return after.contains(text) || pasted
  }

  private fun targetNode(): AccessibilityNodeInfo? {
    findFromWindows()?.let {
      remembered = AccessibilityNodeInfo.obtain(it)
      return it
    }
    refreshed(remembered)?.let { node ->
      if (isEditableTarget(node)) return node
    }
    return focusedNode()?.let { editableFrom(it) ?: it.takeIf { node -> isEditableTarget(node) } }
  }

  private fun findFromWindows(): AccessibilityNodeInfo? {
    val list = windows ?: return focusedNode()?.let { editableFrom(it) }
    val ordered = list.sortedWith(
      compareByDescending<AccessibilityWindowInfo> { it.isFocused }
        .thenByDescending { it.isActive },
    )
    for (window in ordered) {
      if (window.type == AccessibilityWindowInfo.TYPE_INPUT_METHOD) continue
      if (window.type == AccessibilityWindowInfo.TYPE_ACCESSIBILITY_OVERLAY) continue
      val root = window.root ?: continue
      if (root.packageName?.toString() == packageName) continue
      editableFrom(root)?.let { return it }
    }
    return null
  }

  private fun focusedNode(): AccessibilityNodeInfo? {
    val root = rootInActiveWindow ?: return null
    if (root.packageName?.toString() == packageName) return null
    return root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
      ?: root.findFocus(AccessibilityNodeInfo.FOCUS_ACCESSIBILITY)
  }

  private fun editableFrom(node: AccessibilityNodeInfo?): AccessibilityNodeInfo? {
    if (node == null) return null
    val input = if (node.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) != null) {
      node.findFocus(AccessibilityNodeInfo.FOCUS_INPUT)
    } else {
      node
    }
    climbEditable(input)?.let { return it }
    climbEditable(node.findFocus(AccessibilityNodeInfo.FOCUS_ACCESSIBILITY))?.let { return it }
    return findFocusedEditable(node)
  }

  private fun climbEditable(node: AccessibilityNodeInfo?): AccessibilityNodeInfo? {
    var current = node
    var depth = 0
    while (current != null && depth < 8) {
      if (isEditableTarget(current)) return current
      current = current.parent
      depth += 1
    }
    return null
  }

  private fun findFocusedEditable(node: AccessibilityNodeInfo): AccessibilityNodeInfo? {
    if (isEditableTarget(node) && (node.isFocused || node.isAccessibilityFocused)) return node
    for (i in 0 until node.childCount) {
      val child = node.getChild(i) ?: continue
      findFocusedEditable(child)?.let { return it }
    }
    return null
  }

  private fun isEditableTarget(node: AccessibilityNodeInfo): Boolean {
    if (node.isPassword) return false
    if (node.isEditable) return true
    return node.actionList.any {
      it.id == AccessibilityNodeInfo.ACTION_SET_TEXT || it.id == AccessibilityNodeInfo.ACTION_PASTE
    }
  }

  private fun fieldText(node: AccessibilityNodeInfo): String {
    if (Build.VERSION.SDK_INT >= 26 && node.isShowingHintText) return ""
    return node.text?.toString() ?: ""
  }

  private fun selectionStart(node: AccessibilityNodeInfo, length: Int): Int {
    val start = node.textSelectionStart
    if (start < 0) return length
    return start.coerceAtMost(length)
  }

  private fun selectionEnd(node: AccessibilityNodeInfo, start: Int, length: Int): Int {
    val end = node.textSelectionEnd
    if (end < 0) return length
    return end.coerceAtLeast(start).coerceAtMost(length)
  }

  private fun refreshed(node: AccessibilityNodeInfo?): AccessibilityNodeInfo? {
    if (node == null) return null
    return if (node.refresh()) node else null
  }

  private fun <T> onMain(block: () -> T): T {
    if (Looper.myLooper() == Looper.getMainLooper()) return block()
    val box = arrayOfNulls<Any>(1)
    val error = arrayOfNulls<Exception>(1)
    val latch = CountDownLatch(1)
    main.post {
      try {
        box[0] = block()
      } catch (e: Exception) {
        error[0] = e
      } finally {
        latch.countDown()
      }
    }
    if (!latch.await(2, TimeUnit.SECONDS)) {
      throw Exception("Timed out waiting for the text box")
    }
    error[0]?.let { throw it }
    @Suppress("UNCHECKED_CAST")
    return box[0] as T
  }

  companion object {
    @Volatile var instance: InsertService? = null
    @Volatile var listener: ((String, Boolean) -> Unit)? = null
    @Volatile private var lastKey: String? = null
    @Volatile private var remembered: AccessibilityNodeInfo? = null

    fun enabled(context: Context? = null): Boolean {
      if (instance != null) return true
      if (context == null) return false
      val enabled = Settings.Secure.getString(
        context.contentResolver,
        Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES,
      ) ?: return false
      return enabled.split(':').any { it.contains("expo.modules.transcriptico.InsertService") }
    }
  }
}
