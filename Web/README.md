# transcriptico Web

Browser speech-to-text for 98tools. The recognition stack matches the other transcriptico apps: Telegram TinyASR, tinylid, Silero VAD, and tinypar. The user can choose **Cloud**, **Hybrid** (Cloud until local models are ready), or **Local** (models in the browser). Cloud is the default. Cloud uses 5 credits per minute (rounded up). Local is free. Hybrid bills only the cloud portion. If no 98tools user is signed in, Cloud and Hybrid create a guest account on first use.

Cloud is either this Cloudflare Worker (`TRANSCRIPTICO_CLOUD_BACKEND=cf`) or the self-hosted transcriptico server (`TRANSCRIPTICO_CLOUD_BACKEND=server`). GitLab CI reads `TRANSCRIPTICO_CLOUD_BACKEND_DEV` / `TRANSCRIPTICO_CLOUD_BACKEND_MAIN` from project variables.

## Services

| Service | Port | Path |
| --- | --- | --- |
| transcriptico-mf (UI) | 9851 | `./frontend` |
| transcriptico-ms (API) | 9852 | `./backend` |

The Hono microservice serves health, the language catalog, a model-file proxy, Cloudflare ASR WebSockets, and (when configured) Cloud session tokens for the transcriptico server.

Cloud on Cloudflare (`cf`):

- `TRANSCRIPTICO_CLOUD_BACKEND=cf`
- `TRANSCRIPTICO_CF_SECRET` — signs short-lived WebSocket tickets (see `backend/.dev.vars.example`)
- R2 bucket `transcriptico-models` caches Hugging Face packs for the Durable Objects

Cloud on the transcriptico server (`server`):

- `TRANSCRIPTICO_CLOUD_BACKEND=server`
- `TRANSCRIPTICO_SERVER_URL` — server address used by the microservice, for example `http://127.0.0.1:9853`
- `TRANSCRIPTICO_SERVER_PUBLIC_URL` — address the browser uses, for example `http://127.0.0.1:9853` or `/ms/transcriptico-server`
- `TRANSCRIPTICO_SERVER_API_KEY` — API key created on the server admin page

Add the web app origins on the server Access page, including `http://localhost:9851` and `http://localhost:5173`.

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

On 98tools, start FE-main as well and open http://localhost:5173/transcriptico. FE-main proxies `/mf/transcriptico` to port 9851, `/ms/transcriptico` to port 9852, and `/ms/transcriptico-server` to port 9853.

Or start both from `Web/`:

```bash
./run-all.sh
```

First launch in Local downloads the shared models and only the packs for the selected languages. English is the default. Hybrid and Cloud do not block on browser model downloads.

## Storage

The web app keeps the same file names as the other platforms, in this browser's IndexedDB database `transcriptico`:

- models: unpacked TinyASR files (`tinylid.bin`, `silero_vad.onnx`, `tinypar.tpar`, `*.tzf`)
- `config.json`
- `history.json`

## License

TinyASR, tinylid, and the model files are **GPL-3.0-or-later**. This application links that library and is distributed under the same license. See `LICENSE`.
