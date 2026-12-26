# transcriptico Server

Self-hosted speech-to-text for your own apps. Customers connect directly over WebSocket or upload a file. Recognition uses the same TinyASR models as the other transcriptico apps, and runs on this machine.

The API lives under `/ms/transcriptico-server`. The admin page is served by the same process.

## Release files

Linux release archives are published with the other transcriptico builds:

- `transcriptico-server-<version>-linux-x64.tar.gz`
- `transcriptico-server-<version>-linux-arm64.tar.gz`

Each archive contains the `transcriptico-server` binary, this README, and the license.

```bash
tar -xzf transcriptico-server-<version>-linux-x64.tar.gz
./transcriptico-server
```

## Run

Needs the stable Rust toolchain. From this folder:

```bash
# If ../Linux/vendor/tinyasr is missing:
git clone --depth 1 --filter=blob:none --sparse https://github.com/dkaraush/tinyasr.git ../Linux/vendor/tinyasr
git -C ../Linux/vendor/tinyasr sparse-checkout set src include
git -C ../Linux/vendor/tinyasr checkout 27a9038d667b49350b529dfcadb45c210f98be75

cargo run --release
```

Open `http://127.0.0.1:9853/` and create the owner password. The server then downloads the shared models and the English pack.

Data is stored in `~/.local/share/transcriptico-server`. Override with `TRANSCRIPTICO_SERVER_DATA`. Bind address defaults to `0.0.0.0:9853`; override with `TRANSCRIPTICO_SERVER_BIND`.

Put TLS in front with Caddy, nginx, or Traefik. WebSockets need upgrade headers.

## Docker

The published image is `98tools/transcriptico-server`:

```bash
docker run --rm -p 9853:9853 -v transcriptico-server:/data \
  -e TRANSCRIPTICO_SERVER_DATA=/data \
  98tools/transcriptico-server:latest
```

To build it from the transcriptico repository root:

```bash
docker build -f Server/Dockerfile -t 98tools/transcriptico-server .
docker run --rm -p 9853:9853 -v transcriptico-server:/data \
  -e TRANSCRIPTICO_SERVER_DATA=/data \
  98tools/transcriptico-server
```

## Integration

1. In the admin page, create an API key. Keep it on your backend.
2. Add your app origin under Access. The transcriptico web app uses origins such as `http://localhost:9851`, `http://localhost:5173`, and `https://98tools.com`. The admin Try it page is allowed from the same address you used to open it.
3. Your backend mints a short-lived token:

```bash
curl -X POST http://127.0.0.1:9853/ms/transcriptico-server/v1/sessions \
  -H "Authorization: Bearer YOUR_API_KEY" \
  -H "Content-Type: application/json" \
  -d '{"language":"auto"}'
```

4. The customer app connects directly:

```js
const ws = new WebSocket('ws://127.0.0.1:9853/ms/transcriptico-server/v1/live')
ws.onopen = () => ws.send(JSON.stringify({ type: 'start', token, language: 'auto' }))
// send 16 kHz mono PCM16 frames
// read { type: 'partial' | 'commit' | 'replace' | 'end', text }
ws.send(JSON.stringify({ type: 'finish' }))
```

5. File transcription:

```bash
curl -X POST http://127.0.0.1:9853/ms/transcriptico-server/v1/transcribe \
  -H "Authorization: Bearer SESSION_TOKEN" \
  -F file=@voice.wav \
  -F language=auto
```

Unauthenticated connections are rejected. Browser calls must come from an allowed origin.

## License

TinyASR, tinylid, and the model files are GPL-3.0-or-later. This server links that library and is distributed under the same license. See `LICENSE`.
