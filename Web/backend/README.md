# transcriptico-ms

Hono microservice for the transcriptico web app. It is mounted at `/ms/transcriptico` and exposes health, the language catalog, a model-file proxy, and Cloud session tokens. Local speech recognition runs in the browser. Cloud recognition runs on the transcriptico server. The server API key stays in `TRANSCRIPTICO_SERVER_API_KEY` and is never sent to the browser.
