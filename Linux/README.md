# transcriptico

Native Linux speech-to-text that works in any app. Press a hotkey, speak, and the recognized text is typed into the focused window.

Recognition and language detection run **on-device** with:

- [Telegram TinyASR](https://huggingface.co/TelegramMessenger/TinyASR) language packs
- [`tinylid.bin.gz`](https://huggingface.co/TelegramMessenger/TinyASR/blob/main/models/tinylid.bin.gz) for spoken language identification
- Silero VAD and `tinypar` for speech detection and paragraphing

## Use

1. Start `transcriptico`. It lives in the tray or app menu.
2. Click into any text field (text editor, browser, office app, chat, …).
3. Press **Ctrl+Alt+Space**.
4. Speak. The popup shows the live text near the bottom of the screen. Finished sentences are typed into the app. Drag the popup by its edge if you need it somewhere else.
5. Hover the popup to show language buttons, **Writing**, **Copy**, **Done**, **Cancel**, **Settings**, and **History**. Drag across the text to select it, then click **Copy** or press **Ctrl+C**. If the text is taller than the popup, scroll with the mouse wheel.
6. If the detected language is wrong, hover the popup and click the right language. Dictation keeps going, the speech already captured is transcribed again in that language, and the text already typed is replaced. The globe button detects any language, not only the ones checked in Settings. If more languages are selected than fit on the row, open the dropdown for the rest.
7. Pause, hover and click **Done**, or press the hotkey again to finish. **Esc** cancels.
8. To caption a movie or other playback, press the shortcut, hover the popup, and click **Writing** so it is unselected. The popup shows the transcript and does not type into another app. Listening uses PC audio by default. That choice stays the default the next time you open the popup. Click **Done** or the hotkey again to stop.

The first time dictation needs the keyboard, the desktop asks to allow remote keyboard access. The first time the global shortcut is registered, the desktop asks to bind **Ctrl+Alt+Space**. Later launches reuse that shortcut. Accept the prompt so dictation can start from another app and type into the focused field. **Esc** cancels only while dictation is running.

Open **Settings** from the tray icon, or hover the popup and click the settings button, to:

- check the languages you speak, for example Arabic, English, and Turkish. When Settings opens, languages that are already selected are at the top, with a line between them and the rest. Checking or unchecking a language does not move it until Settings is opened again. The list has a scrollbar
- save to download any newly selected language packs automatically
- set how many seconds of silence to wait before dictation stops (1–60)
- turn on **Type only new speech into each text box I click**
- choose **Return to the original text box when typing**
- turn on **Save dictation history**
- set **Writing** inputs with **Microphone** and **PC audio**. Writing speaks and types, and the default is microphone only
- set **Listening** inputs with **Microphone** and **PC audio**. Listening only displays the transcript, and the default is PC audio only
- turn either input on or off for each choice. At least one stays on. Save Settings to keep the choice. Turn **Writing** on or off from the hovered popup. PC audio needs a monitor or loopback source from PulseAudio or PipeWire.

Both of those typing options are off by default. With neither chosen, dictation keeps one continuous transcript and writes the whole sentence. If you click another text box, that box also receives the whole sentence so far, then the rest of the dictation continues there.

**Type only new speech into each text box I click** changes that: each box gets only the speech after you click it, and earlier boxes keep what was already typed.

**Return to the original text box when typing** applies only while the follow-the-text-box option is off. Turn it on if you want dictation to pull focus back to the first text box whenever it types.

**Save dictation history** is off until you turn it on and save Settings. When it is on, Done, a silence stop, Esc, and Cancel keep the dictation text instead of dropping it. Open **History** from the tray, from Settings, or by hovering the popup and clicking the history button. From there you can copy a saved dictation or insert it into the last text box. History is stored in `~/.local/share/transcriptico/history.json`.

Language detection starts limited to the checked languages, so it is much less likely to pick the wrong one. If only one language is checked, that language is used directly. The globe button on the dictation popup lifts that limit for the current session when you click it.

On first launch the app downloads the shared models plus the packs for your preferred languages. English is the default until you change Settings.

## Build

This project needs the stable Rust toolchain and the usual Linux development packages for ALSA, OpenSSL, X11, Wayland, and xkbcommon. Run these commands from the `Linux` folder.

```bash
# If vendor/tinyasr is missing:
git clone --depth 1 --filter=blob:none --sparse https://github.com/dkaraush/tinyasr.git vendor/tinyasr
git -C vendor/tinyasr sparse-checkout set src include
git -C vendor/tinyasr checkout 27a9038d667b49350b529dfcadb45c210f98be75

cargo build --release
./target/release/transcriptico
```

Useful commands:

```bash
./target/release/transcriptico --download-models
./target/release/transcriptico --download-models --all
./target/release/transcriptico --transcribe sample.wav --lang auto
```

Models are stored in `~/.local/share/transcriptico/models`. Settings are stored in `~/.local/share/transcriptico/config.json`.

## License

TinyASR, tinylid, and the model files are **GPL-3.0-or-later**. This application links that library and is distributed under the same license. See `LICENSE`.
