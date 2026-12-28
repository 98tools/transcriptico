# transcriptico features

This file is the source of truth for transcriptico. Every platform build must match the behavior described here, so the Windows, Android, iOS, Linux, Mac, and Web apps stay the same product.

Windows is the finished reference implementation. Linux follows the same product behavior. Android and iOS use the Expo app in `Mobile/`. Where a platform cannot use the same control, it must provide the equivalent result. Example: Windows types into the focused text box; a phone build must still deliver the same transcript into the field the user is editing.

Status words used below:

- **Present**: implemented in the Windows app and required on every platform.
- **Future**: not built yet. The separate Mac app is future work and must implement every Present feature. Android and iOS are built from the Expo app. The Web app is in `Web/`. Those builds must implement every Present feature.

## Product

transcriptico is on-device speech-to-text. The user starts dictation, speaks, and the recognized text is written into the app they are using. Recognition and language detection run locally. Audio is not sent to a server.

The Windows app is a tray application named transcriptico. It works with ordinary text fields in other apps, including Notepad, browsers, Word, and chat apps.

Only one copy of the app may run at a time. Starting it again while it is already running does nothing.

## Recognition

Present.

- Speech recognition uses Telegram TinyASR language packs.
- Spoken language identification uses `tinylid`.
- Speech detection uses Silero VAD.
- Paragraph breaks use `tinypar`.
- Captured audio is converted to mono 16 kHz before recognition. Multi-channel input is mixed down to mono. Other sample rates are resampled to 16 kHz.
- The recognizer may use up to 4 threads.
- Live results include unfinished partial text and committed text. The popup shows the live transcript. Committed pieces are written into the target text box as they arrive.
- Paragraph breaks in the transcript become line breaks in the typed text.
- If the chosen audio source is missing or cannot start, dictation stops and the popup shows the error.

Shared model files:

- `tinylid.bin.gz`
- `silero_vad.onnx.gz`
- `tinypar.tpar.gz`

Language packs are `.tzf.gz` archives. A pack is ready when the unpacked `.tzf` file exists. Models are downloaded from:

`https://huggingface.co/TelegramMessenger/TinyASR/resolve/main/models`

On Windows they are stored in `%LOCALAPPDATA%\transcriptico\models`. On Linux they are stored in `~/.local/share/transcriptico/models`. On Android and iOS they are stored in the app document directory under `transcriptico/models`. On the Web they are stored in the browser IndexedDB database `transcriptico`. Other platforms must use that platform's normal per-user app data location, and must keep the same file names and ready checks.

## Languages

Present.

The app supports these languages. The third value is the TinyASR pack that must be downloaded for that language. Several languages share one pack.

| Code | Language | Pack |
| --- | --- | --- |
| en | English | en-ru-uk |
| ru | Russian | en-ru-uk |
| uk | Ukrainian | en-ru-uk |
| es | Spanish | en-es-it-pt |
| it | Italian | en-es-it-pt |
| pt | Portuguese | en-es-it-pt |
| fr | French | fr-de |
| de | German | fr-de |
| ar | Arabic | ar |
| fa | Persian | fa |
| zh | Chinese | zh |
| yue | Cantonese | yue |
| ja | Japanese | ja |
| ko | Korean | ko |
| hi | Hindi | hi-mr-ur |
| mr | Marathi | hi-mr-ur |
| ur | Urdu | hi-mr-ur |
| bn | Bengali | bn |
| tr | Turkish | tr-az |
| az | Azerbaijani | tr-az |
| pl | Polish | pl-cs-sk |
| cs | Czech | pl-cs-sk |
| sk | Slovak | pl-cs-sk |
| id | Indonesian | id-ms |
| ms | Malay | id-ms |
| vi | Vietnamese | vi |
| th | Thai | th-lo |
| lo | Lao | th-lo |
| nl | Dutch | nl-sv-no-da-is-af |
| sv | Swedish | nl-sv-no-da-is-af |
| no | Norwegian | nl-sv-no-da-is-af |
| nb | Norwegian Bokmål | nl-sv-no-da-is-af |
| nn | Norwegian Nynorsk | nl-sv-no-da-is-af |
| da | Danish | nl-sv-no-da-is-af |
| is | Icelandic | nl-sv-no-da-is-af |
| af | Afrikaans | nl-sv-no-da-is-af |
| hu | Hungarian | hu-fi-et |
| fi | Finnish | hu-fi-et |
| et | Estonian | hu-fi-et |
| el | Greek | el |
| he | Hebrew | he |
| ro | Romanian | ro-sq |
| sq | Albanian | ro-sq |
| bg | Bulgarian | bg-sr-hr-bs-sl-mk |
| sr | Serbian | bg-sr-hr-bs-sl-mk |
| hr | Croatian | bg-sr-hr-bs-sl-mk |
| bs | Bosnian | bg-sr-hr-bs-sl-mk |
| sl | Slovenian | bg-sr-hr-bs-sl-mk |
| mk | Macedonian | bg-sr-hr-bs-sl-mk |
| ta | Tamil | ta-te-kn-ml |
| te | Telugu | ta-te-kn-ml |
| kn | Kannada | ta-te-kn-ml |
| ml | Malayalam | ta-te-kn-ml |
| gu | Gujarati | gu-bn-pa-si-or-as |
| pa | Punjabi | gu-bn-pa-si-or-as |
| si | Sinhala | gu-bn-pa-si-or-as |
| or | Odia | gu-bn-pa-si-or-as |
| as | Assamese | gu-bn-pa-si-or-as |
| uz | Uzbek | uz |
| kk | Kazakh | kk-ky |
| ky | Kyrgyz | kk-ky |
| ka | Georgian | ka-hy |
| hy | Armenian | ka-hy |
| lt | Lithuanian | lt-lv |
| lv | Latvian | lt-lv |
| be | Belarusian | be |
| am | Amharic | am |
| my | Burmese | my |
| km | Khmer | en-km |
| ku | Kurdish | ku |
| tg | Tajik | tg |
| tk | Turkmen | tk |
| tt | Tatar | tt-ba |
| ba | Bashkir | tt-ba |
| mn | Mongolian | mn |

Language codes are normalized before use. Examples: `nb` and `nn` become `no`, `zh-cn` becomes `zh`, `iw` becomes `he`, `ckb` becomes `ku`.

If no preferred languages are saved, detection may use every language whose pack is already downloaded. If that list is also empty, English is the fallback.

## Starting and finishing dictation

Present.

- The user clicks into a text field, then starts dictation.
- On Windows the global hotkey is **Ctrl+Shift+Space**. On Linux the global hotkey is **Ctrl+Alt+Space**. The same hotkey finishes an active dictation. The tray menu can also start or finish dictation. A left click on the tray icon toggles dictation.
- On Android the reachable dictate control is the **Dictate** button in the app and the overlay logo shown over other apps while the keyboard is open. Tapping that logo starts or finishes dictation. On iOS it is the **Dictate** button in the app and on the transcriptico keyboard.
- Other platforms must offer an equivalent start and finish action that works while the user is in another app. Desktop platforms should keep a global shortcut. Phone and web builds should keep a clearly reachable dictate control.
- If models are still being prepared, starting dictation shows a setup popup that says the models are still preparing, and does not start audio capture.
- While dictation is active, **Esc** cancels it. On Windows, Esc is registered only during dictation.
- Dictation can also finish from the popup **Done** button, or automatically after silence when automatic stop is on.
- Finishing keeps the text that was already typed. If some recognized text never arrived as a live commit, that remaining text is typed once at the end.
- Cancel hides the popup and stops audio capture. Text already typed into the target app stays there. Cancel does not delete it.
- The desktop shortcut opens one popup. Hovering it shows a **Writing** control. **Writing** on listens and writes the recognized text into the focused app. **Writing** off only transcribes and shows the text in the popup, and never types into another app.
- Turning **Writing** off during a session stops typing. Text already typed stays. Turning **Writing** on types only speech after that point, and does not dump the earlier caption transcript.
- The last **Writing** choice is saved and becomes the default the next time the shortcut opens the popup. The default is **Writing** on.
- While **Writing** is on, the popup uses the Writing inputs saved in Settings. The default is the microphone only.
- While **Writing** is off, the popup uses the Listening inputs saved in Settings. The default is PC audio only. Switching **Writing** also switches those default inputs, unless the user changed them in Settings.
- In Settings, Writing and Listening each have **Microphone** and **PC audio** buttons. The user can turn either input on or off for each. At least one stays on.
- After Done, silence stop, Esc, Cancel, or an error, the popup closes or shows the error. The next dictation starts with an empty transcript.

## Automatic stop

Present.

- Setting name: **Stop automatically after silence**.
- Default: on.
- Silence wait default: 3 seconds.
- The wait can be set from 1 to 60 seconds.
- Automatic stop happens only after speech has been heard, a language session is ready, at least 1.2 seconds have passed since dictation started, and the silence wait has elapsed.
- If automatic stop is off, dictation continues until the user finishes or cancels it.
- With **Writing** off, the popup never stops automatically after silence. It continues until the user finishes or cancels it.

## Language detection and correction

Present.

- The user chooses the languages they speak in Settings.
- If exactly one language is selected, dictation uses that language and does not run detection.
- If several languages are selected, detection is limited to that list. This is the normal mode, and it is less likely to pick a language the user does not speak.
- Detection waits until there is about 1 second of audio and speech has been heard, or until about 3.5 seconds have passed with some audio. The status reads that the language is being detected.
- The popup shows the detected language name.
- While dictation is running, the user can correct the language from the popup. Choosing another language keeps dictation going, transcribes the speech already captured again in the new language, and replaces the text already typed for that dictation.
- The globe button means any language. It lifts the preferred-language limit for the current dictation only and detects again. The next dictation returns to the saved language list.
- If more selected languages fit on the popup row than the row can show, the extra languages go in a dropdown. The dropdown shows up to 5 rows and scrolls when more languages remain.
- Language chips show the language name. The active language is highlighted.

## Where the text is written

Present.

There are three typing modes. The two optional modes are off by default.

### Default: one continuous transcript

When neither optional typing mode is on:

- Dictation keeps one transcript for the whole session.
- Committed text is typed into the text box that was focused when dictation started, and continues there.
- If the user clicks another text box, that box receives the whole sentence dictated so far, and the rest of the dictation continues in that box.
- This keeps context when the user moves to a new field.

### Follow the text box

Setting name: **Type only new speech into each text box I click**.

- Each newly focused text box receives only the speech after that click.
- Earlier boxes keep what was already typed into them.
- Moving to a new box starts a new recognition segment. The unfinished tail from the previous box is dropped, because it was never typed.
- The popup transcript shows the current box only.
- If history saving is on, the text from the box being left is saved before the new segment starts.

### Return to the original text box

Setting name: **Return to the original text box when typing**.

- This option applies only while follow-the-text-box is off.
- When it is on, the app brings the original text box back before typing, so dictation stays in the first field even if focus moved.
- While follow-the-text-box is on, this option is ignored and shown as unavailable.

If the Settings, History, or another window of this app has focus while dictation is typing, the app restores the remembered target before it types. The app's own windows are never treated as the typing target.

Typed text uses Unicode, so Arabic, Hebrew, and other non-Latin text can be inserted. A newline is typed as Enter.

When a language correction replaces text, the app deletes the characters it inserted for the current insertion, then types the new transcript.

## Dictation popup

Present.

- The popup sits above the taskbar, centered in the work area, and stays above other windows.
- The user can drag the popup by its padding to another place. Dragging the transcript still selects text. The last dragged place is kept for the next time the popup opens. If it was never moved, it stays in the default bottom-center place.
- It does not take keyboard focus, so the target text box can keep receiving typed text.
- When the pointer is not over it, the popup is compact and shows the live transcript only. Empty live text is shown as **Listening…**, or as **Listening to PC audio…** while Writing is off and PC audio is the only input.
- Hovering expands the popup and shows the controls: language chips, the globe button, the overflow dropdown when needed, **Writing**, **Copy**, **Cancel**, **Done**, Settings, and History.
- **Copy** and **Writing** each show an icon next to the label.
- **Writing** is selected when the popup types into the focused app. Clicking it turns typing on or off and saves that choice as the default for the next shortcut open.
- The compact popup is narrower than the expanded popup. The transcript area grows with the text up to a limit, then scrolls.
- The user can drag across the transcript to select text. Double-click selects all.
- **Copy** copies the selection, or the whole transcript if nothing is selected. **Ctrl+C** does the same while the popup is in use. After a successful copy, the button reads **Copied**. The copy icon stays on the button.
- If the transcript is taller than the popup, the mouse wheel scrolls it and a scrollbar is shown.
- Text that contains Hebrew, Arabic, or other right-to-left characters is aligned to the right.
- **Done** finishes dictation. **Cancel** cancels it. In an error state, the finish button reads **Close**.
- During model download, the popup shows the file name and progress in megabytes, plus a progress bar.
- The popup follows the system light or dark appearance.

## Settings

Present.

Settings opens from the tray menu, or from the Settings button on the hovered popup.

The Settings window must stay usable on the current screen. Save and Close stay visible above the taskbar or system bar.

Languages:

- The user checks the languages they speak. At least one language must stay checked. Saving with none checked is refused.
- When Settings opens, languages that were already selected are at the top. A line separates them from the other languages.
- Checking or unchecking a language while Settings is open changes only that checkbox. The row does not move, and the list does not jump to the top.
- The order changes only when Settings is opened again. Newly selected languages then move into the top group.
- The language list has a scrollbar. The mouse wheel scrolls it. Clicking the scrollbar track pages the list. Dragging the thumb scrolls it.
- Each language row shows the language name, the code, and either **Ready** or **Download**.
- Unchecked boxes have a visible outline, so they do not blend into the background.

Other settings:

- **Stop automatically after silence**, with a slider from 1 to 60 seconds.
- **Start with Windows**. On other platforms this is the equivalent start-at-login option. Default: off.
- **Type only new speech into each text box I click**. Default: off.
- **Return to the original text box when typing**. Default: off. Disabled while follow-the-text-box is on.
- **Save dictation history**. Default: off.
- **Writing · speak and write**. **Microphone** and **PC audio** buttons for Writing. Default: Microphone on, PC audio off.
- **Listening · listen and display**. **Microphone** and **PC audio** buttons for listening with Writing off. Default: PC audio on, Microphone off.
- Each of those buttons has an icon and a label. Clicking a button turns that input on or off for that choice. At least one input stays on. Saving keeps both choices. The **Writing** choice itself is saved from the popup.
- **Download checked** downloads the packs for the languages currently checked.
- **Open history** opens the History window.
- **Save** stores the settings. **Close** closes the window.

Saving requires at least one language. After a successful save, any newly selected language whose pack is missing is downloaded automatically. The status line reports the save, the active languages, and the silence wait, or reports that the missing packs are downloading. Download progress is also shown in Settings.

Settings are stored as JSON. On Windows the file is `%LOCALAPPDATA%\transcriptico\config.json`. On Linux the file is `~/.local/share/transcriptico/config.json`. On Android and iOS the file is `transcriptico/config.json` in the app document directory. On the Web the same JSON is stored as `config.json` in the browser IndexedDB database `transcriptico`.

Default settings:

| Setting | Default |
| --- | --- |
| Preferred languages | English |
| Automatic stop after silence | On |
| Silence wait | 3 seconds |
| Start with Windows | Off |
| Follow each text box | Off |
| Return to the original text box | Off |
| Save dictation history | Off |
| Writing | On |
| Writing inputs | Microphone |
| Listening inputs | PC audio |

Older config files that stored a single `language` value still load. An empty preferred-language list with a specific old language is treated as that one language.

## Downloads

Present.

- First launch downloads the shared models and the packs for the preferred languages. English is the default preferred language.
- Saving Settings downloads every newly selected pack that is not already present. Shared models are downloaded too if they are missing.
- The tray command **Download all language packs** downloads every pack.
- The command-line flag `--download-models` downloads the shared models and the default English pack. `--download-models --all` downloads every pack.
- Download progress is shown with the file name and megabytes received.
- A failed download is shown as an error.

## History

Present, and optional.

- History is saved only when **Save dictation history** is on and the setting has been saved.
- When it is on, the transcript is kept after Done, a silence stop, Esc, Cancel, a move to the next text box in follow mode, or an error.
- Empty text is not saved. If the newest saved text is identical to the new text, it is not saved again.
- History keeps the newest 500 dictations. Each entry stores the local time as `YYYY-MM-DD HH:MM` and the full text.
- On Windows the file is `%LOCALAPPDATA%\transcriptico\history.json`. On Linux the file is `~/.local/share/transcriptico/history.json`. On Android and iOS the file is `transcriptico/history.json` in the app document directory. On the Web the same JSON is stored as `history.json` in the browser IndexedDB database `transcriptico`.
- History opens from the tray, from Settings, or from the History button on the hovered popup.
- The History window lists saved dictations, newest first, and shows the full text of the selected entry.
- **Copy** copies the selected entry.
- **Insert** types the selected entry into the last text box. If no text box is known, it asks the user to click a text box first.
- **Delete** removes the selected entry. **Clear** removes every entry. **Close** closes the window.
- If History is open when a new dictation is saved, the list refreshes.

## Tray or app menu

Present.

The tray icon tooltip is `transcriptico  •  Ctrl+Shift+Space` on Windows, and `transcriptico  •  Ctrl+Alt+Space` on Linux. Right-click opens:

- Dictate, with the hotkey shown
- Settings
- History
- The current language label, which is not clickable
- Download all language packs
- Stop automatically after a pause, checked when that option is on
- Start with Windows, checked when that option is on
- Type only new speech into each text box, checked when that option is on
- Quit

Other platforms must expose the same actions from the platform's normal menu, even if the control is not a Windows tray icon.

## Desktop audio and live transcription

Present on Windows and Linux.

- The desktop app can hear system playback, not only the microphone. On Windows this uses WASAPI loopback of the default output device. On Linux it uses a monitor or loopback input when the desktop provides one.
- Settings has separate **Microphone** and **PC audio** buttons for Writing and for Listening.
- The same shortcut popup can caption a movie or other playback. Hover the popup, turn **Writing** off, and the popup shows captions without typing. Listening uses PC audio by default.
- Listening uses the same language settings, popup, Copy, Done, Cancel, and Esc as writing.
- The hotkey starts or finishes the popup. The tray Dictate item and a tray click do the same.
- If desktop audio cannot be captured, the popup shows the error.

## Command line

Present on Windows and Linux, and required on desktop platforms that have a command line.

- `--transcribe file.wav` transcribes a WAV file and prints the text. `--lang auto` or a language code may be passed. The default language is `auto`. The result is also written to `transcriptico-last.txt` in the temporary directory.
- `--download-models` downloads the shared models and the default pack.
- `--download-models --all` downloads the shared models and every pack.

## Appearance

Present.

- The app name is transcriptico, and the app icon is the transcriptico mark.
- The interface follows the system light or dark theme.
- Text, muted labels, selected controls, and warnings must stay readable against their backgrounds. Unchecked boxes, selected rows, and timestamps must not use the same color as the surface behind them.
- The layout must account for display scaling, so controls stay clickable and windows stay inside the usable screen area.

## Privacy and license

Present.

- Recognition runs on the device. The app downloads model files, and does not upload dictation audio for recognition.
- TinyASR, tinylid, and the model files are GPL-3.0-or-later. Apps that link that library are distributed under the same license.

## Phone builds

Present on Android and iOS.

- The phone app keeps the same recognition, languages, typing modes, language correction, settings, downloads, and optional history. Android uses a Material layout with Dictate, Files, History, and Settings.
- Android types into another app through the transcriptico accessibility service, and keeps a dictate overlay above other apps.
- The Android overlay appears only while the on-screen keyboard is open. While it is idle it stays a small circular app logo, so it does not cover the screen. Tapping the logo starts dictation, and tapping it again finishes dictation. The logo is brighter while dictation is on and more transparent while it is off. During dictation the logo pulses, a ring animates around it, and a live dot blinks. Pressing and holding the logo opens a compact transparent control with the live transcript, language chips, **Dictate** or **Done**, **Cancel**, **Copy**, **Hide**, and a close button. After dictation ends, an open control collapses back to the logo. The close button collapses it immediately. If the expanded control is left idle, it collapses on its own. The logo can be dragged. **Hide** hides the overlay until transcriptico is opened again. Closing the keyboard hides the overlay.
- iOS types into another app through the transcriptico keyboard. The keyboard asks the app to run recognition, then inserts the committed text.
- **Start with Windows** is **Start with the phone** on Android and **Start at login** on iOS. On Android it starts the dictate overlay after the phone starts. On iOS the keyboard remains the dictate control after the phone starts.
- Esc is the **Cancel** button. The tray menu is the Settings and History screens, plus **Download all language packs**.
- The phone app can transcribe audio files. This is separate from dictation and does not change the overlay or popup. The Files screen lets the user choose an audio file, shows progress, and shows the transcript with **Copy**. Recognition stays on the device.
- Supported file types are the audio formats the phone can decode, including WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, AMR, 3GP, WebM, AIFF, CAF, and WMA when the system decoder supports them. Several files shared together are transcribed in order.
- Other apps can share or open those audio files with transcriptico. The app appears in the system share list for those types. A shared file opens the Files screen and starts transcription.

## Web build

Present.

- The web app keeps the same recognition, languages, language correction, settings, downloads, and optional history. The layout is a browser workspace with Dictate, Files, History, and Settings.
- Recognition can run in the browser with TinyASR WebAssembly, on Cloud, or in **Hybrid**. The user chooses **Cloud**, **Hybrid**, or **Local**. Cloud is the default. Local models download into the browser. Cloud sends audio to recognition in the cloud. Hybrid starts on Cloud immediately and switches to on-device recognition once the local models are ready.
- Cloud is either this web backend on Cloudflare (`TRANSCRIPTICO_CLOUD_BACKEND=cf`) or the self-hosted transcriptico server (`TRANSCRIPTICO_CLOUD_BACKEND=server`). GitLab CI supplies that value from project variables.
- Cloud recognition uses **5 credits per minute**. Any fraction of a minute counts as a full minute. Local recognition does not use credits. Hybrid bills only the time spent on Cloud, with the same 5-credits-per-minute rule, then stops charging after it switches to on-device recognition.
- Cloud and Hybrid use the 98tools account. If no user is signed in, the web app creates a guest account on the first Cloud or Hybrid use, the same way the other 98tools do.
- First launch in Local downloads the shared models and only the packs for the preferred languages. Saving Settings downloads only newly selected packs that are missing. The web app does not download every language pack. Cloud does not download browser models. Hybrid downloads browser models in the background during dictation.
- The reachable dictate control is the **Dictate** button. The same button finishes an active dictation. **Esc** cancels dictation. **Done**, **Cancel**, and **Copy** stay available while dictation is running. Tapping **Dictate** changes the control immediately and shows a starting spinner until the microphone is active. Tapping **Done** or the stop control changes the control immediately and shows a finishing spinner until the transcript is ready.
- Dictation writes into the in-app text box. The browser cannot type into another app, so follow-the-text-box and return-to-the-original-text-box stay unused.
- **Start with Windows** is unused on the Web.
- The Files screen lets the user choose one or more audio files, shows progress, and shows the transcript with **Copy**. Several files are transcribed in order. Recognition follows the Local, Hybrid, or Cloud choice. Hybrid file transcription stays on-device once models are ready.
- Supported file types are the audio formats the browser can decode, including WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, AMR, 3GP, WebM, AIFF, CAF, and WMA when the browser decoder supports them.
- The Vite microfrontend is served at `/mf/transcriptico`. The Hono microservice is served at `/ms/transcriptico` and provides health, the language catalog, a model-file proxy, Cloud session tokens, and Cloudflare ASR WebSockets when `TRANSCRIPTICO_CLOUD_BACKEND` is `cf`. When Cloud uses the transcriptico server, the server API key stays on the microservice.
- On 98tools the tool is mounted in FE-main at `/transcriptico`.

## Future platform builds

Future.

A separate application will be developed for:

- Mac

That app must implement every Present feature in this file. The user-facing behavior, defaults, language list, typing modes, language correction, settings, downloads, and optional history must match. Platform-specific controls may differ only where the operating system requires it, and the result for the user must stay the same.

A platform build is not complete until it matches this file.
