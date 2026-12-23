package expo.modules.transcriptico

import android.accessibilityservice.AccessibilityService
import android.content.Context
import android.graphics.Rect
import android.os.Bundle
import android.provider.Settings
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo

class InsertService : AccessibilityService() {
  override fun onServiceConnected() {
    instance = this
  }

  override fun onAccessibilityEvent(event: AccessibilityEvent?) {
    if (event == null) return
    if (event.eventType != AccessibilityEvent.TYPE_VIEW_FOCUSED &&
      event.eventType != AccessibilityEvent.TYPE_VIEW_ACCESSIBILITY_FOCUSED &&
      event.eventType != AccessibilityEvent.TYPE_WINDOW_STATE_CHANGED
    ) {
      return
    }
    val pkg = event.packageName?.toString() ?: return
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
    super.onDestroy()
  }

  fun focusedKey(): String? {
    val node = focusedNode() ?: return null
    val bounds = Rect()
    node.getBoundsInScreen(bounds)
    return "${node.windowId}:${node.viewIdResourceName}:${node.className}:${bounds.flattenToString()}"
  }

  fun hasTarget(): Boolean = focusedNode() != null || remembered != null

  fun rememberTarget() {
    remembered = focusedNode()
  }

  fun restoreTarget() {
    remembered?.performAction(AccessibilityNodeInfo.ACTION_FOCUS)
    remembered?.performAction(AccessibilityNodeInfo.ACTION_ACCESSIBILITY_FOCUS)
  }

  fun insertText(text: String): Boolean {
    if (text.isEmpty()) return true
    val node = focusedNode() ?: remembered ?: return false
    if (node.isPassword) return false
    val current = node.text?.toString() ?: ""
    val start = node.textSelectionStart.coerceAtLeast(0).coerceAtMost(current.length)
    val end = node.textSelectionEnd.coerceAtLeast(start).coerceAtMost(current.length)
    val next = current.substring(0, start) + text + current.substring(end)
    return setText(node, next, start + text.length)
  }

  fun deleteInserted(text: String): Boolean {
    if (text.isEmpty()) return true
    val node = focusedNode() ?: remembered ?: return false
    val current = node.text?.toString() ?: return false
    val end = node.textSelectionEnd.coerceAtLeast(0).coerceAtMost(current.length)
    val prefix = current.substring(0, end)
    if (!prefix.endsWith(text)) return false
    val next = prefix.dropLast(text.length) + current.substring(end)
    return setText(node, next, end - text.length)
  }

  private fun setText(node: AccessibilityNodeInfo, text: String, cursor: Int): Boolean {
    val args = Bundle()
    args.putCharSequence(AccessibilityNodeInfo.ACTION_ARGUMENT_SET_TEXT_CHARSEQUENCE, text)
    val wrote = node.performAction(AccessibilityNodeInfo.ACTION_SET_TEXT, args)
    val sel = Bundle()
    sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_START_INT, cursor)
    sel.putInt(AccessibilityNodeInfo.ACTION_ARGUMENT_SELECTION_END_INT, cursor)
    node.performAction(AccessibilityNodeInfo.ACTION_SET_SELECTION, sel)
    return wrote
  }

  private fun focusedNode(): AccessibilityNodeInfo? {
    val root = rootInActiveWindow ?: return null
    return root.findFocus(AccessibilityNodeInfo.FOCUS_INPUT) ?: root.findFocus(AccessibilityNodeInfo.FOCUS_ACCESSIBILITY)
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
