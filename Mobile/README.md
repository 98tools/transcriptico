# transcriptico

Expo React Native speech-to-text for Android and iOS. The recognition logic matches the Windows app: Telegram TinyASR, tinylid, Silero VAD, and tinypar, all on the device.

## Use

1. Open transcriptico. The first launch downloads the shared models and the English pack. On Android the Dictate, Files, History, and Settings screens sit in the bottom bar.
2. Tap **Dictate**, or use the floating app logo on Android and the transcriptico keyboard on iOS while you are in another app. The Android logo appears only while the keyboard is open. Tap it to start or finish dictation. Press and hold it to open the compact transparent control.
3. Speak. Finished sentences are written into the text box. The in-app text box receives them when dictation starts inside transcriptico.
4. Correct the language from the language chips while dictation is running. **Any** detects any language for the current dictation.
5. Tap **Done**, wait for silence, or tap **Cancel**.
6. Open **Files** to transcribe an audio file, or share an audio file to transcriptico from another app. File transcription stays on the device and does not use the overlay.

On Android, allow the microphone, display over other apps, and the transcriptico accessibility service so dictation can start from another app and type into the focused field. Leave the app and open the keyboard to show the app logo over other apps. Tap the logo to start or finish dictation, drag it to move it, and press and hold it to open the detailed control. **Hide** on that control hides the overlay until you open transcriptico again. Closing the keyboard hides the logo.

On iOS, add the transcriptico keyboard and allow Full Access. Recognition runs in the app. The keyboard inserts the committed text. If transcriptico is not running, Dictate on the keyboard opens the app.

Settings, language packs, silence stop, typing modes, and optional history follow [`../features.md`](../features.md).

Models are stored in the app document directory under `transcriptico/models`. Settings are `transcriptico/config.json`. History is `transcriptico/history.json`.

## Build

Run these commands from `others/transcriptico`, not from the `98tools` root. Android needs JDK 17, the Android SDK, and the NDK. iOS needs macOS and Xcode.

```bash
cd others/transcriptico/Mobile
npm install
npm run android
```

`npm run android` builds the TinyASR engine, then runs the Expo Android app. It uses `JAVA_HOME` and `ANDROID_HOME` when they are set. On this machine those can also be `~/.local/opt/jdk-17` and `~/.local/opt/android-sdk`.

```bash
cd others/transcriptico/Mobile
npm install
scripts/build-ios-engine.sh
npx expo prebuild --platform ios
npx expo run:ios
```

`npm install` patches ExpoModulesJSI so the iOS build succeeds on Xcode 26.2 and newer. The iOS keyboard target is generated from `targets/keyboard` during prebuild. GitHub release builds then run `scripts/prepare-ios-unsigned.py` so the generated project can compile without an Apple team.

`scripts/fetch-tinyasr.sh` checks out the same TinyASR revision used by the Windows and Linux apps.

## License

TinyASR, tinylid, and the model files are **GPL-3.0-or-later**. This application links that library and is distributed under the same license. See `LICENSE`.
