package expo.modules.transcriptico

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build

object SharedAudio {
  @Volatile private var pending: Map<String, String>? = null

  fun capture(context: Context, intent: Intent?) {
    if (intent == null) return
    val uris = urisFrom(intent)
    if (uris.isEmpty()) return
    try {
      val files = uris.map { uri ->
        val copied = AudioDecode.copyToCache(context, uri)
        mapOf(
          "path" to copied.absolutePath,
          "name" to AudioDecode.displayName(context, uri),
        )
      }
      val first = files.first()
      pending = mapOf(
        "path" to first.getValue("path"),
        "name" to first.getValue("name"),
        "count" to files.size.toString(),
        "paths" to files.joinToString("\n") { it.getValue("path") },
        "names" to files.joinToString("\n") { it.getValue("name") },
      )
      intent.action = Intent.ACTION_MAIN
      intent.removeExtra(Intent.EXTRA_STREAM)
    } catch (_: Exception) {
    }
  }

  fun take(): Map<String, String>? {
    val value = pending
    pending = null
    return value
  }

  private fun urisFrom(intent: Intent): List<Uri> {
    val action = intent.action ?: return emptyList()
    if (action == Intent.ACTION_VIEW) {
      return listOfNotNull(intent.data)
    }
    if (action == Intent.ACTION_SEND) {
      return listOfNotNull(streamUri(intent))
    }
    if (action == Intent.ACTION_SEND_MULTIPLE) {
      val list = if (Build.VERSION.SDK_INT >= 33) {
        intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM, Uri::class.java)
      } else {
        @Suppress("DEPRECATION")
        intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM)
      }
      return list ?: emptyList()
    }
    return emptyList()
  }

  private fun streamUri(intent: Intent): Uri? {
    return if (Build.VERSION.SDK_INT >= 33) {
      intent.getParcelableExtra(Intent.EXTRA_STREAM, Uri::class.java)
    } else {
      @Suppress("DEPRECATION")
      intent.getParcelableExtra(Intent.EXTRA_STREAM)
    }
  }
}
