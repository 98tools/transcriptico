import ExpoModulesCore
import UIKit
import UniformTypeIdentifiers

final class AudioPicker: NSObject, UIDocumentPickerDelegate {
  static let shared = AudioPicker()
  private var continuation: CheckedContinuation<[String: String]?, Never>?

  func pick() async -> [String: String]? {
    await withCheckedContinuation { continuation in
      DispatchQueue.main.async {
        self.continuation = continuation
        let types: [UTType] = [
          .audio,
          .mp3,
          .mpeg4Audio,
          .wav,
          .aiff,
          UTType(filenameExtension: "flac") ?? .audio,
          UTType(filenameExtension: "ogg") ?? .audio,
          UTType(filenameExtension: "opus") ?? .audio,
          UTType(filenameExtension: "amr") ?? .audio,
          UTType(filenameExtension: "caf") ?? .audio,
          UTType(filenameExtension: "wma") ?? .audio,
          UTType(filenameExtension: "webm") ?? .audio,
          UTType(filenameExtension: "m4a") ?? .mpeg4Audio,
        ]
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: types, asCopy: true)
        picker.delegate = self
        picker.allowsMultipleSelection = false
        guard let root = UIApplication.shared.connectedScenes
          .compactMap({ $0 as? UIWindowScene })
          .flatMap({ $0.windows })
          .first(where: { $0.isKeyWindow })?
          .rootViewController else {
          continuation.resume(returning: nil)
          return
        }
        var presenter = root
        while let next = presenter.presentedViewController { presenter = next }
        presenter.present(picker, animated: true)
      }
    }
  }

  func documentPickerWasCancelled(_ controller: UIDocumentPickerViewController) {
    continuation?.resume(returning: nil)
    continuation = nil
  }

  func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
    guard let url = urls.first else {
      continuation?.resume(returning: nil)
      continuation = nil
      return
    }
    do {
      let copied = try AudioDecode.copyToCache(url)
      continuation?.resume(returning: [
        "path": copied.path,
        "name": AudioDecode.displayName(url),
      ])
    } catch {
      continuation?.resume(returning: nil)
    }
    continuation = nil
  }
}
