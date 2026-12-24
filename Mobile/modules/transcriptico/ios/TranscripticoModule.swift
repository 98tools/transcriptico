import AVFoundation
import ExpoModulesCore
import UIKit

public class TranscripticoModule: Module {
  private var waiterStarted = false
  private let mic = MicCapture()
  private var keyboardTimer: Timer?
  private let suite = UserDefaults(suiteName: "group.tools98.transcriptico")

  public func definition() -> ModuleDefinition {
    Name("Transcriptico")
    Events("onEngine", "onFocus", "onDictate", "onSharedAudio")

    OnCreate {
      self.startWaiter()
      self.startKeyboardWatch()
    }

    OnDestroy {
      self.mic.stop()
      self.keyboardTimer?.invalidate()
    }

    AsyncFunction("setModelsDir") { (path: String) in
      path.withCString { transcriptico_set_models_dir($0) }
    }
    AsyncFunction("setPreferred") { (languages: [String]) in
      let json = self.jsonArray(languages)
      json.withCString { transcriptico_set_preferred($0) }
    }
    AsyncFunction("prepare") {
      transcriptico_prepare()
    }
    AsyncFunction("start") { (preferred: [String], autoStop: Bool, silenceSeconds: Double, followFocus: Bool) in
      let json = self.jsonArray(preferred)
      json.withCString {
        transcriptico_start($0, autoStop ? 1 : 0, Float(silenceSeconds), followFocus ? 1 : 0)
      }
    }
    AsyncFunction("stop") { transcriptico_stop() }
    AsyncFunction("cancel") { transcriptico_cancel() }
    AsyncFunction("setLanguage") { (code: String) in
      code.withCString { transcriptico_set_language($0) }
    }
    AsyncFunction("detectAny") { transcriptico_detect_any() }
    AsyncFunction("newFocus") { transcriptico_new_focus() }

    AsyncFunction("startMic") {
      let granted = await self.ensureMicrophone()
      if !granted {
        throw NSError(domain: "transcriptico", code: 3, userInfo: [NSLocalizedDescriptionKey: "Cannot start microphone"])
      }
      try self.mic.start { samples in
        samples.withUnsafeBufferPointer { buffer in
          if let base = buffer.baseAddress {
            transcriptico_audio(base, buffer.count)
          }
        }
      }
    }
    AsyncFunction("stopMic") {
      self.mic.stop()
    }
    AsyncFunction("insertText") { (text: String) -> Bool in
      self.appendKeyboardText(text)
      return true
    }
    AsyncFunction("deleteInserted") { (text: String) -> Bool in
      self.suite?.set(text, forKey: "deleteText")
      self.suite?.set(Date().timeIntervalSince1970, forKey: "deleteAt")
      return true
    }
    AsyncFunction("hasTarget") { () -> Bool in
      !(self.suite?.string(forKey: "focusKey") ?? "").isEmpty
    }
    AsyncFunction("restoreTarget") {}
    AsyncFunction("rememberTarget") {}
    AsyncFunction("requestMicrophone") { () -> Bool in
      await self.ensureMicrophone()
    }
    AsyncFunction("permissionState") { () -> [String: Bool] in
      [
        "microphone": AVAudioSession.sharedInstance().recordPermission == .granted,
        "overlay": false,
        "accessibility": false,
        "keyboard": self.suite?.bool(forKey: "keyboardEnabled") ?? false,
      ]
    }
    AsyncFunction("openOverlaySettings") {}
    AsyncFunction("openAccessibilitySettings") {}
    AsyncFunction("openKeyboardSettings") {
      if let url = URL(string: UIApplication.openSettingsURLString) {
        DispatchQueue.main.async {
          UIApplication.shared.open(url)
        }
      }
    }
    AsyncFunction("setOverlayVisible") { (_: Bool) in }
    AsyncFunction("setOverlayTranscript") { (text: String, status: String) in
      self.suite?.set(text, forKey: "liveTranscript")
      self.suite?.set(status, forKey: "overlayStatus")
    }
    AsyncFunction("setOverlayState") { (json: String) in
      self.suite?.set(json, forKey: "overlayState")
      if let data = json.data(using: .utf8),
         let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
        self.suite?.set(obj["transcript"] as? String ?? "", forKey: "liveTranscript")
        self.suite?.set(obj["status"] as? String ?? "", forKey: "overlayStatus")
      }
      self.suite?.set(Date().timeIntervalSince1970, forKey: "appAlive")
    }
    AsyncFunction("setStartOnBoot") { (_: Bool) in }
    AsyncFunction("copyText") { (text: String) in
      UIPasteboard.general.string = text
    }
    AsyncFunction("pickAudio") { () async -> [String: String]? in
      await AudioPicker.shared.pick()
    }
    AsyncFunction("takeSharedAudio") { () -> [String: String]? in
      SharedAudio.shared.take()
    }
    AsyncFunction("captureSharedAudio") { (path: String) -> [String: String]? in
      let url = URL(fileURLWithPath: path.replacingOccurrences(of: "file://", with: ""))
      SharedAudio.shared.capture(url)
      return SharedAudio.shared.take()
    }
    AsyncFunction("transcribeFile") { (path: String, language: String) -> String in
      let source = URL(fileURLWithPath: path.replacingOccurrences(of: "file://", with: ""))
      let wav = FileManager.default.temporaryDirectory.appendingPathComponent("transcribe-\(Int(Date().timeIntervalSince1970)).wav")
      defer { try? FileManager.default.removeItem(at: wav) }
      try AudioDecode.toWav16kMono(source: source, dest: wav)
      let lang = language.isEmpty ? "auto" : language
      let text = wav.path.withCString { wavPath in
        lang.withCString { langPtr in
          guard let result = transcriptico_transcribe_file(wavPath, langPtr) else {
            return "error: Could not transcribe the audio file"
          }
          return String(cString: result)
        }
      }
      if text.hasPrefix("error:") {
        throw NSError(domain: "transcriptico", code: 20, userInfo: [NSLocalizedDescriptionKey: String(text.dropFirst(6)).trimmingCharacters(in: .whitespaces)])
      }
      return text
    }
  }

  private func ensureMicrophone() async -> Bool {
    let session = AVAudioSession.sharedInstance()
    if session.recordPermission == .granted { return true }
    if session.recordPermission == .denied { return false }
    return await withCheckedContinuation { continuation in
      session.requestRecordPermission { continuation.resume(returning: $0) }
    }
  }

  private func jsonArray(_ values: [String]) -> String {
    let data = try? JSONSerialization.data(withJSONObject: values)
    return String(data: data ?? Data("[]".utf8), encoding: .utf8) ?? "[]"
  }

  private func startWaiter() {
    if waiterStarted { return }
    waiterStarted = true
    DispatchQueue.global(qos: .userInitiated).async {
      while true {
        guard let ptr = transcriptico_wait_event() else { break }
        let json = String(cString: ptr)
        if let data = json.data(using: .utf8),
           let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] {
          self.sendEvent("onEngine", obj)
        }
      }
    }
  }

  private func startKeyboardWatch() {
    DispatchQueue.main.async {
      self.keyboardTimer = Timer.scheduledTimer(withTimeInterval: 0.2, repeats: true) { [weak self] _ in
        self?.pollKeyboard()
      }
    }
  }

  private func pollKeyboard() {
    guard let suite else { return }
    suite.set(true, forKey: "keyboardEnabled")
    suite.set(Date().timeIntervalSince1970, forKey: "appAlive")
    let action = suite.string(forKey: "dictateAction") ?? ""
    let stamp = suite.double(forKey: "dictateAt")
    let seen = suite.double(forKey: "dictateSeen")
    if !action.isEmpty && stamp > seen {
      suite.set(stamp, forKey: "dictateSeen")
      if action.hasPrefix("lang:") {
        sendEvent("onDictate", ["action": "lang", "code": String(action.dropFirst(5))])
      } else {
        sendEvent("onDictate", ["action": action])
      }
    }
    let focus = suite.string(forKey: "focusKey") ?? ""
    let last = suite.string(forKey: "focusSeen") ?? ""
    if !focus.isEmpty && focus != last {
      suite.set(focus, forKey: "focusSeen")
      sendEvent("onFocus", ["key": focus, "ours": false])
    }
  }

  private func appendKeyboardText(_ text: String) {
    let current = suite?.string(forKey: "pendingInsert") ?? ""
    suite?.set(current + text, forKey: "pendingInsert")
    suite?.set(Date().timeIntervalSince1970, forKey: "insertAt")
  }
}

final class MicCapture {
  private let engine = AVAudioEngine()
  private var running = false

  func start(onChunk: @escaping ([Float]) -> Void) throws {
    if running { return }
    let session = AVAudioSession.sharedInstance()
    try session.setCategory(.playAndRecord, mode: .measurement, options: [.duckOthers, .defaultToSpeaker])
    try session.setActive(true)
    let input = engine.inputNode
    let format = input.outputFormat(forBus: 0)
    guard format.sampleRate > 0, format.channelCount > 0 else {
      throw NSError(domain: "transcriptico", code: 1, userInfo: [NSLocalizedDescriptionKey: "No microphone found"])
    }
    input.removeTap(onBus: 0)
    input.installTap(onBus: 0, bufferSize: 1024, format: format) { buffer, _ in
      guard let channels = buffer.floatChannelData else { return }
      let frames = Int(buffer.frameLength)
      let channelCount = Int(buffer.format.channelCount)
      var mono = [Float](repeating: 0, count: frames)
      for i in 0..<frames {
        var acc: Float = 0
        for c in 0..<channelCount {
          acc += channels[c][i]
        }
        mono[i] = acc / Float(channelCount)
      }
      let pcm = Self.resample(mono, from: buffer.format.sampleRate, to: 16_000)
      if !pcm.isEmpty { onChunk(pcm) }
    }
    engine.prepare()
    do {
      try engine.start()
      running = true
    } catch {
      input.removeTap(onBus: 0)
      throw NSError(domain: "transcriptico", code: 2, userInfo: [NSLocalizedDescriptionKey: "Cannot start microphone"])
    }
  }

  func stop() {
    if !running { return }
    engine.inputNode.removeTap(onBus: 0)
    engine.stop()
    running = false
    try? AVAudioSession.sharedInstance().setActive(false)
  }

  private static func resample(_ input: [Float], from: Double, to: Double) -> [Float] {
    if from == to || input.isEmpty { return input }
    let ratio = from / to
    let outLen = Int(Double(input.count) / ratio)
    var out = [Float](repeating: 0, count: outLen)
    for i in 0..<outLen {
      let src = Double(i) * ratio
      let i0 = Int(src)
      let i1 = min(i0 + 1, input.count - 1)
      let t = Float(src - Double(i0))
      out[i] = input[i0] * (1 - t) + input[i1] * t
    }
    return out
  }
}
