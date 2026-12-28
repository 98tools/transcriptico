# transcriptico-ms

Hono microservice for the transcriptico web app. It is mounted at `/ms/transcriptico` and exposes health, the language catalog, a model-file proxy, and Cloud recognition.

`TRANSCRIPTICO_CLOUD_BACKEND` chooses how Cloud (and Hybrid warmup) run:

- `cf` (default) — TinyASR WASM in Durable Objects on this Worker. The browser opens a WebSocket at `/ms/transcriptico/api/v1/asr/ws`.
- `server` — the self-hosted transcriptico server. This service mints session tokens; the server API key stays in `TRANSCRIPTICO_SERVER_API_KEY` and is never sent to the browser.

Local recognition still runs in the browser. Hybrid starts on Cloud, then switches to the browser when local models are ready.
