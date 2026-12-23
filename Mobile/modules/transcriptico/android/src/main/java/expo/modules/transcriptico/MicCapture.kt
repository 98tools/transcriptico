package expo.modules.transcriptico

import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import kotlin.concurrent.thread
import kotlin.math.max

class MicCapture(private val onChunk: (FloatArray) -> Unit, private val onError: (String) -> Unit) {
  @Volatile private var running = false
  private var worker: Thread? = null

  fun start() {
    if (running) return
    running = true
    worker = thread(name = "transcriptico-mic") {
      val preferred = 16_000
      val min = AudioRecord.getMinBufferSize(preferred, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
      val rate = if (min > 0) preferred else 44_100
      val bufferSize = max(AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), rate / 5)
      val recorder = try {
        AudioRecord(
          MediaRecorder.AudioSource.VOICE_RECOGNITION,
          rate,
          AudioFormat.CHANNEL_IN_MONO,
          AudioFormat.ENCODING_PCM_16BIT,
          bufferSize * 2,
        )
      } catch (e: Exception) {
        running = false
        onError(e.message ?: "Cannot open microphone")
        return@thread
      }
      if (recorder.state != AudioRecord.STATE_INITIALIZED) {
        recorder.release()
        running = false
        onError("Cannot start microphone")
        return@thread
      }
      try {
        recorder.startRecording()
      } catch (e: Exception) {
        recorder.release()
        running = false
        onError(e.message ?: "Cannot start microphone")
        return@thread
      }
      val buf = ShortArray(bufferSize)
      while (running) {
        val n = recorder.read(buf, 0, buf.size)
        if (n <= 0) continue
        val mono = FloatArray(n) { i -> buf[i] / 32768f }
        val pcm = if (rate == 16_000) mono else resample(mono, rate, 16_000)
        if (pcm.isNotEmpty()) onChunk(pcm)
      }
      try {
        recorder.stop()
      } catch (_: Exception) {
      }
      recorder.release()
    }
  }

  fun stop() {
    running = false
    worker?.join(500)
    worker = null
  }

  private fun resample(input: FloatArray, from: Int, to: Int): FloatArray {
    if (from == to || input.isEmpty()) return input
    val ratio = from.toDouble() / to.toDouble()
    val outLen = (input.size / ratio).toInt()
    val out = FloatArray(outLen)
    for (i in 0 until outLen) {
      val src = i * ratio
      val i0 = src.toInt()
      val i1 = (i0 + 1).coerceAtMost(input.lastIndex)
      val t = (src - i0).toFloat()
      out[i] = input[i0] * (1 - t) + input[i1] * t
    }
    return out
  }
}
