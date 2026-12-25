# transcriptico Web

Browser speech-to-text for 98tools. The recognition stack matches the other transcriptico apps: Telegram TinyASR, tinylid, Silero VAD, and tinypar. Models download into the browser and stay there. Audio is not sent to a server.

## Services

| Service | Port | Path |
| --- | --- | --- |
| transcriptico-mf (UI) | 9851 | `./frontend` |
| transcriptico-ms (API) | 9852 | `./backend` |

The Hono microservice serves health, the language catalog, and an optional model-file proxy. It does not run recognition.

## Quick start

```bash
cd others/transcriptico/Web/backend
npm install
npm run dev:local
```

```bash
cd others/transcriptico/Web/frontend
npm install
npm run dev
```

Open http://localhost:9851

Or start both from `Web/`:

```bash
./run-all.sh
```

## Storage

The web app keeps the same file names as the other platforms, in this browser's IndexedDB database `transcriptico`:

- models: unpacked TinyASR files (`tinylid.bin`, `silero_vad.onnx`, `tinypar.tpar`, `*.tzf`)
- `config.json`
- `history.json`

## License

TinyASR, tinylid, and the model files are **GPL-3.0-or-later**. This application links that library and is distributed under the same license. See `LICENSE`.
