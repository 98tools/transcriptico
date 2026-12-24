package expo.modules.transcriptico

import android.content.Context
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.min

object AudioDecode {
  val mimeTypes = arrayOf(
    "audio/*",
    "application/ogg",
    "application/x-ogg",
    "audio/opus",
    "audio/ogg",
    "audio/mpeg",
    "audio/mp3",
    "audio/mp4",
    "audio/aac",
    "audio/aacp",
    "audio/flac",
    "audio/wav",
    "audio/x-wav",
    "audio/wave",
    "audio/x-m4a",
    "audio/m4a",
    "audio/amr",
    "audio/amr-wb",
    "audio/3gpp",
    "audio/3gpp2",
    "audio/webm",
    "audio/x-ms-wma",
    "audio/x-aiff",
    "audio/aiff",
    "video/mp4",
    "video/3gpp",
    "video/webm",
  )

  fun displayName(context: Context, uri: Uri): String {
    if (uri.scheme == "file") return File(uri.path ?: "audio").name
    context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { cursor ->
      if (cursor.moveToFirst()) {
        val name = cursor.getString(0)
        if (!name.isNullOrBlank()) return name
      }
    }
    return uri.lastPathSegment ?: "audio"
  }

  fun copyToCache(context: Context, uri: Uri): File {
    val name = displayName(context, uri).replace(Regex("[^A-Za-z0-9._-]"), "_")
    val out = File(context.cacheDir, "share-${System.currentTimeMillis()}-$name")
    context.contentResolver.openInputStream(uri)?.use { input ->
      out.outputStream().use { input.copyTo(it) }
    } ?: throw Exception("Cannot read the audio file")
    if (out.length() <= 0L) throw Exception("The audio file is empty")
    return out
  }

  fun toWav16kMono(source: File, dest: File) {
    if (looksLikeWav(source)) {
      try {
        val pcm = decodeWithExtractor(source)
        writeWav(dest, pcm)
        return
      } catch (_: Exception) {
        // Fall through to the platform decoder for unusual WAV encodings.
      }
    }
    writeWav(dest, decodeWithExtractor(source))
  }

  private fun looksLikeWav(file: File): Boolean {
    if (file.length() < 12) return false
    val header = ByteArray(12)
    file.inputStream().use { it.read(header) }
    return header.copyOfRange(0, 4).contentEquals("RIFF".toByteArray()) &&
      header.copyOfRange(8, 12).contentEquals("WAVE".toByteArray())
  }

  private fun decodeWithExtractor(file: File): FloatArray {
    val extractor = MediaExtractor()
    extractor.setDataSource(file.absolutePath)
    val track = (0 until extractor.trackCount).firstOrNull { index ->
      extractor.getTrackFormat(index).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true
    } ?: throw Exception("No audio track found")
    extractor.selectTrack(track)
    val inputFormat = extractor.getTrackFormat(track)
    val mime = inputFormat.getString(MediaFormat.KEY_MIME) ?: throw Exception("Unknown audio format")
    val codec = MediaCodec.createDecoderByType(mime)
    codec.configure(inputFormat, null, null, 0)
    codec.start()
    var sampleRate = inputFormat.getInteger(MediaFormat.KEY_SAMPLE_RATE)
    var channels = inputFormat.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
    var pcmEncoding = AudioFormat.ENCODING_PCM_16BIT
    val samples = ArrayList<Float>(sampleRate * 8)
    val info = MediaCodec.BufferInfo()
    var inputDone = false
    var outputDone = false
    try {
      while (!outputDone) {
        if (!inputDone) {
          val inIndex = codec.dequeueInputBuffer(10_000)
          if (inIndex >= 0) {
            val buffer = codec.getInputBuffer(inIndex) ?: continue
            val size = extractor.readSampleData(buffer, 0)
            if (size < 0) {
              codec.queueInputBuffer(inIndex, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
              inputDone = true
            } else {
              codec.queueInputBuffer(inIndex, 0, size, extractor.sampleTime, 0)
              extractor.advance()
            }
          }
        }
        when (val outIndex = codec.dequeueOutputBuffer(info, 10_000)) {
          MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
            val output = codec.outputFormat
            sampleRate = output.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            channels = output.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
            pcmEncoding = if (output.containsKey(MediaFormat.KEY_PCM_ENCODING)) {
              output.getInteger(MediaFormat.KEY_PCM_ENCODING)
            } else {
              AudioFormat.ENCODING_PCM_16BIT
            }
          }
          MediaCodec.INFO_TRY_AGAIN_LATER -> {}
          else -> if (outIndex >= 0) {
            val buffer = codec.getOutputBuffer(outIndex)
            if (buffer != null && info.size > 0) {
              buffer.position(info.offset)
              buffer.limit(info.offset + info.size)
              appendPcm(samples, buffer, channels.coerceAtLeast(1), pcmEncoding)
            }
            codec.releaseOutputBuffer(outIndex, false)
            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) outputDone = true
          }
        }
      }
    } finally {
      codec.stop()
      codec.release()
      extractor.release()
    }
    if (samples.isEmpty()) throw Exception("Could not decode the audio file")
    val mono = FloatArray(samples.size) { samples[it] }
    return if (sampleRate == 16_000) mono else resample(mono, sampleRate, 16_000)
  }

  private fun appendPcm(out: ArrayList<Float>, buffer: ByteBuffer, channels: Int, encoding: Int) {
    val data = buffer.order(ByteOrder.LITTLE_ENDIAN)
    when (encoding) {
      AudioFormat.ENCODING_PCM_FLOAT -> {
        val frames = data.remaining() / (4 * channels)
        repeat(frames) {
          var acc = 0f
          repeat(channels) { acc += data.float }
          out.add(acc / channels)
        }
      }
      AudioFormat.ENCODING_PCM_8BIT -> {
        val frames = data.remaining() / channels
        repeat(frames) {
          var acc = 0f
          repeat(channels) { acc += ((data.get().toInt() and 0xff) - 128) / 128f }
          out.add(acc / channels)
        }
      }
      else -> {
        val frames = data.remaining() / (2 * channels)
        repeat(frames) {
          var acc = 0f
          repeat(channels) { acc += data.short / 32768f }
          out.add(acc / channels)
        }
      }
    }
  }

  private fun resample(input: FloatArray, from: Int, to: Int): FloatArray {
    if (from == to || input.isEmpty()) return input
    val ratio = from.toDouble() / to.toDouble()
    val outLen = (input.size / ratio).toInt()
    val out = FloatArray(outLen)
    for (i in 0 until outLen) {
      val src = i * ratio
      val i0 = src.toInt()
      val i1 = min(i0 + 1, input.size - 1)
      val t = (src - i0).toFloat()
      out[i] = input[i0] * (1 - t) + input[i1] * t
    }
    return out
  }

  private fun writeWav(file: File, pcm: FloatArray) {
    val dataSize = pcm.size * 2
    FileOutputStream(file).use { out ->
      fun writeInt(value: Int) {
        out.write(
          byteArrayOf(
            (value and 0xff).toByte(),
            (value shr 8 and 0xff).toByte(),
            (value shr 16 and 0xff).toByte(),
            (value shr 24 and 0xff).toByte(),
          ),
        )
      }
      fun writeShort(value: Int) {
        out.write(byteArrayOf((value and 0xff).toByte(), (value shr 8 and 0xff).toByte()))
      }
      out.write("RIFF".toByteArray())
      writeInt(36 + dataSize)
      out.write("WAVE".toByteArray())
      out.write("fmt ".toByteArray())
      writeInt(16)
      writeShort(1)
      writeShort(1)
      writeInt(16_000)
      writeInt(16_000 * 2)
      writeShort(2)
      writeShort(16)
      out.write("data".toByteArray())
      writeInt(dataSize)
      val bytes = ByteArray(dataSize)
      for (i in pcm.indices) {
        val sample = (pcm[i].coerceIn(-1f, 1f) * 32767f).toInt()
        bytes[i * 2] = (sample and 0xff).toByte()
        bytes[i * 2 + 1] = (sample shr 8 and 0xff).toByte()
      }
      out.write(bytes)
    }
  }
}
