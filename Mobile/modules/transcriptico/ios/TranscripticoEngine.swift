import Foundation

@_silgen_name("transcriptico_set_models_dir")
func transcriptico_set_models_dir(_ path: UnsafePointer<CChar>?)

@_silgen_name("transcriptico_set_preferred")
func transcriptico_set_preferred(_ json: UnsafePointer<CChar>?)

@_silgen_name("transcriptico_prepare")
func transcriptico_prepare()

@_silgen_name("transcriptico_start")
private func transcriptico_start_c(
  _ preferredJson: UnsafePointer<CChar>?,
  _ autoStop: Int32,
  _ silenceSeconds: Float,
  _ followFocus: Int32
)

func transcriptico_start(
  _ preferredJson: UnsafePointer<CChar>?,
  _ autoStop: Int,
  _ silenceSeconds: Float,
  _ followFocus: Int
) {
  transcriptico_start_c(preferredJson, Int32(autoStop), silenceSeconds, Int32(followFocus))
}

@_silgen_name("transcriptico_audio")
func transcriptico_audio(_ pcm: UnsafePointer<Float>?, _ len: Int)

@_silgen_name("transcriptico_stop")
func transcriptico_stop()

@_silgen_name("transcriptico_cancel")
func transcriptico_cancel()

@_silgen_name("transcriptico_set_language")
func transcriptico_set_language(_ code: UnsafePointer<CChar>?)

@_silgen_name("transcriptico_detect_any")
func transcriptico_detect_any()

@_silgen_name("transcriptico_new_focus")
func transcriptico_new_focus()

@_silgen_name("transcriptico_wait_event")
func transcriptico_wait_event() -> UnsafePointer<CChar>?

@_silgen_name("transcriptico_transcribe_file")
func transcriptico_transcribe_file(
  _ path: UnsafePointer<CChar>?,
  _ language: UnsafePointer<CChar>?
) -> UnsafePointer<CChar>?
