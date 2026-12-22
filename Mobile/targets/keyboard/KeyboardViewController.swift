import UIKit

class KeyboardViewController: UIInputViewController {
  private let suite = UserDefaults(suiteName: "group.tools98.transcriptico")
  private var timer: Timer?
  private let transcript = UILabel()
  private let status = UILabel()
  private let languageRow = UIStackView()
  private var nextKeyboard: UIButton!
  private var inserted = ""

  override func viewDidLoad() {
    super.viewDidLoad()
    suite?.set(true, forKey: "keyboardEnabled")
    let stack = UIStackView()
    stack.axis = .vertical
    stack.spacing = 8
    stack.translatesAutoresizingMaskIntoConstraints = false
    view.addSubview(stack)

    status.text = "transcriptico"
    status.textAlignment = .center
    status.font = .systemFont(ofSize: 13)

    transcript.text = "Listening…"
    transcript.numberOfLines = 3
    transcript.textAlignment = .center

    languageRow.axis = .horizontal
    languageRow.spacing = 6
    languageRow.distribution = .fillEqually

    let dictate = UIButton(type: .system)
    dictate.setTitle("Dictate", for: .normal)
    dictate.addTarget(self, action: #selector(toggleDictate), for: .touchUpInside)

    let done = UIButton(type: .system)
    done.setTitle("Done", for: .normal)
    done.addTarget(self, action: #selector(finishDictate), for: .touchUpInside)

    let cancel = UIButton(type: .system)
    cancel.setTitle("Cancel", for: .normal)
    cancel.addTarget(self, action: #selector(cancelDictate), for: .touchUpInside)

    let copy = UIButton(type: .system)
    copy.setTitle("Copy", for: .normal)
    copy.addTarget(self, action: #selector(copyTranscript), for: .touchUpInside)

    nextKeyboard = UIButton(type: .system)
    nextKeyboard.setTitle("Next", for: .normal)
    nextKeyboard.addTarget(self, action: #selector(handleInputModeList(from:with:)), for: .allTouchEvents)

    let row = UIStackView(arrangedSubviews: [dictate, done, cancel, copy, nextKeyboard])
    row.axis = .horizontal
    row.distribution = .fillEqually

    stack.addArrangedSubview(status)
    stack.addArrangedSubview(transcript)
    stack.addArrangedSubview(languageRow)
    stack.addArrangedSubview(row)
    NSLayoutConstraint.activate([
      stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 12),
      stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -12),
      stack.topAnchor.constraint(equalTo: view.topAnchor, constant: 8),
      stack.bottomAnchor.constraint(equalTo: view.bottomAnchor, constant: -8),
      view.heightAnchor.constraint(equalToConstant: 180),
    ])
  }

  override func viewWillAppear(_ animated: Bool) {
    super.viewWillAppear(animated)
    suite?.set(UUID().uuidString, forKey: "focusKey")
    timer = Timer.scheduledTimer(withTimeInterval: 0.15, repeats: true) { [weak self] _ in
      self?.pullInserts()
    }
    pullInserts()
  }

  override func viewWillDisappear(_ animated: Bool) {
    timer?.invalidate()
    super.viewWillDisappear(animated)
  }

  override func viewWillLayoutSubviews() {
    super.viewWillLayoutSubviews()
    nextKeyboard.isHidden = !needsInputModeSwitchKey
  }

  @objc private func toggleDictate() {
    send("toggle")
    openAppIfNeeded()
  }

  @objc private func finishDictate() {
    send("toggle")
  }

  @objc private func cancelDictate() {
    send("cancel")
  }

  @objc private func copyTranscript() {
    send("copy")
  }

  private func send(_ action: String) {
    suite?.set(action, forKey: "dictateAction")
    suite?.set(Date().timeIntervalSince1970, forKey: "dictateAt")
  }

  private func openAppIfNeeded() {
    let alive = suite?.double(forKey: "appAlive") ?? 0
    if Date().timeIntervalSince1970 - alive < 3 {
      return
    }
    status.text = "Open transcriptico to dictate"
    guard let url = URL(string: "transcriptico://dictate") else { return }
    extensionContext?.open(url, completionHandler: nil)
  }

  private func pullInserts() {
    if let pending = suite?.string(forKey: "pendingInsert"), !pending.isEmpty {
      textDocumentProxy.insertText(pending)
      inserted += pending
      suite?.set("", forKey: "pendingInsert")
      transcript.text = inserted.isEmpty ? "Listening…" : inserted
    }
    if let doomed = suite?.string(forKey: "deleteText"), !doomed.isEmpty {
      for _ in doomed {
        textDocumentProxy.deleteBackward()
      }
      if inserted.hasSuffix(doomed) {
        inserted.removeLast(doomed.count)
      }
      suite?.set("", forKey: "deleteText")
    }
    if let live = suite?.string(forKey: "liveTranscript"), !live.isEmpty {
      transcript.text = live
    }
    if let overlayStatus = suite?.string(forKey: "overlayStatus"), !overlayStatus.isEmpty {
      status.text = overlayStatus
    }
    renderLanguages()
  }

  private func renderLanguages() {
    languageRow.arrangedSubviews.forEach { $0.removeFromSuperview() }
    guard let json = suite?.string(forKey: "overlayState"),
          let data = json.data(using: .utf8),
          let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
          (obj["dictating"] as? Bool) == true,
          let languages = obj["languages"] as? [[String: Any]] else {
      return
    }
    let active = obj["languageCode"] as? String ?? ""
    let detectAny = obj["detectAny"] as? Bool ?? false
    for item in languages.prefix(4) {
      let code = item["code"] as? String ?? ""
      let name = item["name"] as? String ?? code
      let button = UIButton(type: .system)
      button.setTitle(name, for: .normal)
      if !detectAny && code == active {
        button.backgroundColor = UIColor.systemBlue.withAlphaComponent(0.2)
      }
      button.addAction(UIAction { [weak self] _ in
        self?.send("lang:\(code)")
      }, for: .touchUpInside)
      languageRow.addArrangedSubview(button)
    }
    let any = UIButton(type: .system)
    any.setTitle("Any", for: .normal)
    if detectAny {
      any.backgroundColor = UIColor.systemBlue.withAlphaComponent(0.2)
    }
    any.addAction(UIAction { [weak self] _ in
      self?.send("any")
    }, for: .touchUpInside)
    languageRow.addArrangedSubview(any)
  }
}
