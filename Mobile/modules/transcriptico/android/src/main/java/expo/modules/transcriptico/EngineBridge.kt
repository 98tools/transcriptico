package expo.modules.transcriptico

object EngineBridge {
  init {
    System.loadLibrary("transcriptico_engine")
  }

  @JvmStatic external fun nativeSetModelsDir(path: String)
  @JvmStatic external fun nativeSetPreferred(json: String)
  @JvmStatic external fun nativePrepare()
  @JvmStatic external fun nativeStart(preferredJson: String, autoStop: Boolean, silenceSeconds: Float, followFocus: Boolean)
  @JvmStatic external fun nativeAudio(pcm: FloatArray, len: Int)
  @JvmStatic external fun nativeStop()
  @JvmStatic external fun nativeCancel()
  @JvmStatic external fun nativeSetLanguage(code: String)
  @JvmStatic external fun nativeDetectAny()
  @JvmStatic external fun nativeNewFocus()
  @JvmStatic external fun nativeWaitEvent(): String?
  @JvmStatic external fun nativeTranscribeFile(path: String, language: String): String?
}
