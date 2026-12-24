import AVFoundation
import Foundation

enum AudioDecode {
  static func displayName(_ url: URL) -> String {
    url.lastPathComponent.isEmpty ? "audio" : url.lastPathComponent
  }

  static func copyToCache(_ url: URL) throws -> URL {
    let accessed = url.startAccessingSecurityScopedResource()
    defer {
      if accessed { url.stopAccessingSecurityScopedResource() }
    }
    let dest = FileManager.default.temporaryDirectory
      .appendingPathComponent("share-\(Int(Date().timeIntervalSince1970))-\(displayName(url))")
    if FileManager.default.fileExists(atPath: dest.path) {
      try FileManager.default.removeItem(at: dest)
    }
    try FileManager.default.copyItem(at: url, to: dest)
    return dest
  }

  static func toWav16kMono(source: URL, dest: URL) throws {
    let file = try AVAudioFile(forReading: source)
    let inFormat = file.processingFormat
    guard inFormat.sampleRate > 0, inFormat.channelCount > 0 else {
      throw NSError(domain: "transcriptico", code: 10, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
    }
    guard let outFormat = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 16_000, channels: 1, interleaved: false) else {
      throw NSError(domain: "transcriptico", code: 11, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
    }
    guard let converter = AVAudioConverter(from: inFormat, to: outFormat) else {
      throw NSError(domain: "transcriptico", code: 12, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
    }
    let inputChunk: AVAudioFrameCount = 4096
    let outputChunk = AVAudioFrameCount(Double(inputChunk) * (16_000 / inFormat.sampleRate)) + 32
    var pcm: [Float] = []
    var finished = false
    while !finished {
      guard let inBuffer = AVAudioPCMBuffer(pcmFormat: inFormat, frameCapacity: inputChunk) else {
        throw NSError(domain: "transcriptico", code: 13, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
      }
      do {
        try file.read(into: inBuffer, frameCount: inputChunk)
      } catch {
        break
      }
      if inBuffer.frameLength == 0 { break }
      guard let outBuffer = AVAudioPCMBuffer(pcmFormat: outFormat, frameCapacity: outputChunk) else {
        throw NSError(domain: "transcriptico", code: 14, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
      }
      var consumed = false
      var error: NSError?
      let status = converter.convert(to: outBuffer, error: &error) { _, outStatus in
        if consumed {
          outStatus.pointee = .noDataNow
          return nil
        }
        consumed = true
        outStatus.pointee = .haveData
        return inBuffer
      }
      if status == .error {
        throw error ?? NSError(domain: "transcriptico", code: 15, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
      }
      if let channel = outBuffer.floatChannelData?[0] {
        for i in 0..<Int(outBuffer.frameLength) { pcm.append(channel[i]) }
      }
      if file.framePosition >= file.length { finished = true }
    }
    if pcm.isEmpty {
      throw NSError(domain: "transcriptico", code: 16, userInfo: [NSLocalizedDescriptionKey: "Could not decode the audio file"])
    }
    try writeWav(dest, pcm)
  }

  private static func writeWav(_ url: URL, _ pcm: [Float]) throws {
    var data = Data()
    func append(_ string: String) { data.append(contentsOf: string.utf8) }
    func append32(_ value: UInt32) {
      var le = value.littleEndian
      withUnsafeBytes(of: &le) { data.append(contentsOf: $0) }
    }
    func append16(_ value: UInt16) {
      var le = value.littleEndian
      withUnsafeBytes(of: &le) { data.append(contentsOf: $0) }
    }
    let dataSize = UInt32(pcm.count * 2)
    append("RIFF")
    append32(36 + dataSize)
    append("WAVE")
    append("fmt ")
    append32(16)
    append16(1)
    append16(1)
    append32(16_000)
    append32(32_000)
    append16(2)
    append16(16)
    append("data")
    append32(dataSize)
    for sample in pcm {
      let clipped = max(Float(-1), min(Float(1), sample))
      var value = Int16(clipped * 32767).littleEndian
      withUnsafeBytes(of: &value) { data.append(contentsOf: $0) }
    }
    try data.write(to: url)
  }
}

final class SharedAudio {
  static let shared = SharedAudio()
  private var pending: [String: String]?

  func capture(_ url: URL) {
    do {
      let copied = try AudioDecode.copyToCache(url)
      pending = [
        "path": copied.path,
        "name": AudioDecode.displayName(url),
        "count": "1",
        "paths": copied.path,
        "names": AudioDecode.displayName(url),
      ]
    } catch {
    }
  }

  func take() -> [String: String]? {
    let value = pending
    pending = nil
    return value
  }
}
