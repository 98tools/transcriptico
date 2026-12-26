const API = '/ms/transcriptico-server'
const state = {
  view: 'overview',
  status: null,
  error: '',
  secret: '',
  tryText: '',
  tryStatus: '',
  recording: false,
  pendingLangs: null,
}

const $ = (html) => {
  const t = document.createElement('template')
  t.innerHTML = html.trim()
  return t.content
}

async function api(path, options = {}) {
  const res = await fetch(API + path, {
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json', ...(options.headers || {}) },
    ...options,
  })
  const data = await res.json().catch(() => ({}))
  if (!res.ok) throw new Error(data.error || res.statusText)
  return data
}

function setError(err) {
  state.error = err ? String(err.message || err) : ''
}

async function refresh() {
  state.status = await api('/admin/status')
}

function render() {
  const root = document.getElementById('app')
  root.replaceChildren()
  if (!state.status || state.status.setup_needed) {
    root.append(authView(true))
    return
  }
  if (state.status.unauthorized) {
    root.append(authView(false))
    return
  }
  root.append(shellView())
}

function authView(setup) {
  const wrap = document.createElement('div')
  wrap.className = 'auth'
  wrap.append($(`
    <form class="auth-card">
      <div class="brand">
        <img src="${API}/logo.svg" alt="" />
        <div>
          <h1>transcriptico Server</h1>
          <p>${setup ? 'Create the owner password to finish setup.' : 'Sign in to manage this server.'}</p>
        </div>
      </div>
      <label class="help" for="password">Password</label>
      <input id="password" name="password" type="password" minlength="8" required style="width:100%;margin:6px 0 14px" />
      <button class="btn" type="submit" style="width:100%">${setup ? 'Create server' : 'Sign in'}</button>
      <p class="error">${state.error}</p>
    </form>
  `))
  wrap.querySelector('form').onsubmit = async (event) => {
    event.preventDefault()
    setError('')
    const password = wrap.querySelector('#password').value
    try {
      await api(setup ? '/admin/setup' : '/admin/login', {
        method: 'POST',
        body: JSON.stringify({ password }),
      })
      await refresh()
      render()
    } catch (err) {
      setError(err)
      render()
    }
  }
  return wrap
}

function shellView() {
  const wrap = document.createElement('div')
  wrap.className = 'shell'
  wrap.append(sideView(), mainView())
  return wrap
}

function sideView() {
  const side = document.createElement('aside')
  side.className = 'side'
  const items = [
    ['overview', 'Overview'],
    ['sessions', 'Live sessions'],
    ['keys', 'API keys'],
    ['access', 'Access'],
    ['models', 'Models'],
    ['try', 'Try it'],
    ['integrate', 'Integration'],
  ]
  side.append($(`
    <div class="brand">
      <img src="${API}/logo.svg" alt="" />
      <div>
        <h1>transcriptico</h1>
        <p>Server admin</p>
      </div>
    </div>
  `))
  const nav = document.createElement('nav')
  nav.className = 'nav'
  for (const [id, label] of items) {
    const btn = document.createElement('button')
    btn.textContent = label
    btn.className = state.view === id ? 'active' : ''
    btn.onclick = () => {
      state.view = id
      render()
    }
    nav.append(btn)
  }
  side.append(nav)
  const spacer = document.createElement('div')
  spacer.className = 'grow'
  side.append(spacer)
  const out = document.createElement('button')
  out.className = 'btn secondary'
  out.textContent = 'Sign out'
  out.onclick = async () => {
    await api('/admin/logout', { method: 'POST', body: '{}' })
    state.status = { unauthorized: true }
    render()
  }
  side.append(out)
  return side
}

function mainView() {
  const main = document.createElement('main')
  main.className = 'main'
  const views = {
    overview: overviewView,
    sessions: sessionsView,
    keys: keysView,
    access: accessView,
    models: modelsView,
    try: tryView,
    integrate: integrateView,
  }
  main.append(views[state.view]())
  return main
}

function heading(title, subtitle) {
  const top = document.createElement('div')
  top.className = 'top'
  top.append($(`<div><h2>${title}</h2><p>${subtitle}</p></div>`))
  return top
}

function overviewView() {
  const s = state.status
  const wrap = document.createElement('div')
  wrap.append(heading('Overview', 'This server transcribes live audio and files for your apps.'))
  const cards = document.createElement('div')
  cards.className = 'grid cards'
  cards.append(
    card('Status', s.ready ? 'Ready' : 'Preparing models', s.ready ? 'ok' : 'bad'),
    card('Languages', String(s.enabled_languages.length)),
    card('Active sessions', String(s.sessions.length)),
    card('Uptime', formatUptime(s.uptime_seconds)),
  )
  wrap.append(cards)
  if (s.download?.active) {
    wrap.append(downloadCard(s.download))
  }
  if (s.download?.error) {
    wrap.append($(`<p class="error">${s.download.error}</p>`))
  }
  wrap.append($(`<p class="help" style="margin-top:18px">API base path: <code>/ms/transcriptico-server</code></p>`))
  return wrap
}

function card(label, value, cls = '') {
  const el = document.createElement('div')
  el.className = 'card'
  el.append($(`<div class="label">${label}</div><div class="value ${cls}">${value}</div>`))
  return el
}

function downloadCard(download) {
  const pct = download.total ? Math.round((download.got / download.total) * 100) : 0
  const el = document.createElement('div')
  el.className = 'card'
  el.style.marginTop = '14px'
  el.append($(`
    <div class="label">Downloading ${download.file || 'models'}</div>
    <div class="progress" style="margin-top:10px"><span style="width:${pct}%"></span></div>
    <p class="help">${formatBytes(download.got)}${download.total ? ' / ' + formatBytes(download.total) : ''}</p>
  `))
  return el
}

function sessionsView() {
  const wrap = document.createElement('div')
  wrap.append(heading('Live sessions', 'Current live sockets and file jobs.'))
  const cardEl = document.createElement('div')
  cardEl.className = 'card'
  if (!state.status.sessions.length) {
    cardEl.append($(`<p class="muted">No active sessions.</p>`))
  } else {
    const table = document.createElement('table')
    table.append($(`<tr><th>Kind</th><th>Language</th><th>Started</th><th></th></tr>`))
    for (const session of state.status.sessions) {
      const tr = document.createElement('tr')
      tr.append($(`<td>${session.kind}</td><td>${session.language}</td><td>${session.started_at}</td>`))
      const td = document.createElement('td')
      const btn = document.createElement('button')
      btn.className = 'btn secondary'
      btn.textContent = 'Drop'
      btn.onclick = async () => {
        await api('/admin/sessions/' + session.id, { method: 'DELETE' })
        await refresh()
        render()
      }
      td.append(btn)
      tr.append(td)
      table.append(tr)
    }
    cardEl.append(table)
  }
  wrap.append(cardEl)
  return wrap
}

function keysView() {
  const wrap = document.createElement('div')
  wrap.append(heading('API keys', 'Keep these on your backend. Customer apps never receive them.'))
  const create = document.createElement('div')
  create.className = 'card'
  create.append($(`<div class="row"><input id="key-name" placeholder="Key name, for example production backend" /><button class="btn" id="create-key">Create key</button></div>`))
  if (state.secret) {
    create.append($(`<p class="help">Copy this key now. It will not be shown again.</p><div class="secret">${state.secret}</div>`))
  }
  wrap.append(create)
  const list = document.createElement('div')
  list.className = 'card'
  list.style.marginTop = '14px'
  if (!state.status.keys.length) {
    list.append($(`<p class="muted">No API keys yet.</p>`))
  } else {
    const table = document.createElement('table')
    table.append($(`<tr><th>Name</th><th>Prefix</th><th>Created</th><th></th></tr>`))
    for (const key of state.status.keys) {
      const tr = document.createElement('tr')
      tr.append($(`<td>${key.name}</td><td>${key.prefix}…</td><td>${key.created_at}</td>`))
      const td = document.createElement('td')
      const btn = document.createElement('button')
      btn.className = 'btn secondary'
      btn.textContent = 'Revoke'
      btn.onclick = async () => {
        await api('/admin/keys/' + key.id, { method: 'DELETE' })
        await refresh()
        render()
      }
      td.append(btn)
      tr.append(td)
      table.append(tr)
    }
    list.append(table)
  }
  wrap.append(list)
  wrap.querySelector('#create-key').onclick = async () => {
    const name = wrap.querySelector('#key-name').value
    const created = await api('/admin/keys', { method: 'POST', body: JSON.stringify({ name }) })
    state.secret = created.secret
    await refresh()
    render()
  }
  return wrap
}

function accessView() {
  const wrap = document.createElement('div')
  wrap.append(heading('Access', 'Other browser apps may connect only from these origins. The admin Try it page is always allowed.'))
  const cardEl = document.createElement('div')
  cardEl.className = 'card grid'
  cardEl.append($(`
    <label class="help">Allowed origins, one per line</label>
    <textarea id="origins">${state.status.allowed_origins.join('\n')}</textarea>
    <label class="help">Session token lifetime in seconds</label>
    <input id="ttl" type="number" min="30" max="3600" value="${state.status.token_ttl_seconds}" />
    <div class="row"><button class="btn" id="save-access">Save access</button></div>
    <p class="error">${state.error}</p>
  `))
  wrap.append(cardEl)
  wrap.querySelector('#save-access').onclick = async () => {
    setError('')
    try {
      await api('/admin/access', {
        method: 'POST',
        body: JSON.stringify({
          allowed_origins: wrap.querySelector('#origins').value.split('\n'),
          token_ttl_seconds: Number(wrap.querySelector('#ttl').value),
        }),
      })
      await refresh()
      render()
    } catch (err) {
      setError(err)
      render()
    }
  }
  return wrap
}

function modelsView() {
  const wrap = document.createElement('div')
  wrap.append(heading('Models', 'Enable the languages this server should recognize. Missing packs download automatically.'))
  if (state.status.download?.active) wrap.append(downloadCard(state.status.download))
  const langs = document.createElement('div')
  langs.className = 'card'
  langs.style.marginTop = '14px'
  const toolbar = document.createElement('div')
  toolbar.className = 'row langs-toolbar'
  toolbar.append($(`
    <label class="select-all">
      <input type="checkbox" id="select-all" />
      <span>Select all</span>
    </label>
    <span class="help" id="lang-count"></span>
  `))
  langs.append(toolbar)
  const grid = document.createElement('div')
  grid.className = 'langs'
  const enabledNow = state.pendingLangs || state.status.enabled_languages
  for (const lang of state.status.languages) {
    const label = document.createElement('label')
    const checked = enabledNow.includes(lang.code) ? 'checked' : ''
    label.append($(`<input type="checkbox" value="${lang.code}" ${checked} /><span>${lang.name}</span>`))
    grid.append(label)
  }
  langs.append(grid)
  const selectAll = toolbar.querySelector('#select-all')
  const countEl = toolbar.querySelector('#lang-count')
  const boxes = () => [...grid.querySelectorAll('input[type=checkbox]')]
  function selectedLangs() {
    return boxes().filter((el) => el.checked).map((el) => el.value)
  }
  function syncSelectAll() {
    const all = boxes()
    const selected = all.filter((el) => el.checked).length
    selectAll.checked = all.length > 0 && selected === all.length
    selectAll.indeterminate = selected > 0 && selected < all.length
    countEl.textContent = `${selected} of ${all.length} selected`
    state.pendingLangs = selectedLangs()
  }
  selectAll.onchange = () => {
    for (const box of boxes()) box.checked = selectAll.checked
    syncSelectAll()
  }
  grid.addEventListener('change', syncSelectAll)
  syncSelectAll()
  const save = document.createElement('button')
  save.className = 'btn'
  save.style.marginTop = '12px'
  save.textContent = 'Save languages'
  save.onclick = async () => {
    const enabled = selectedLangs()
    await api('/admin/models', { method: 'POST', body: JSON.stringify({ enabled_languages: enabled }) })
    state.pendingLangs = null
    await refresh()
    render()
  }
  langs.append(save)
  wrap.append(langs)

  const files = document.createElement('div')
  files.className = 'card'
  files.style.marginTop = '14px'
  const table = document.createElement('table')
  table.append($(`<tr><th>File</th><th>Status</th><th>Size</th></tr>`))
  for (const model of state.status.models.filter((m) => m.kind === 'shared' || state.status.enabled_languages.some((code) => {
    const lang = state.status.languages.find((l) => l.code === code)
    return lang && m.pack === lang.pack
  }))) {
    table.append($(`<tr><td>${model.name}</td><td>${model.ready ? 'On disk' : 'Missing'}</td><td>${model.ready ? formatBytes(model.bytes) : '—'}</td></tr>`))
  }
  files.append(table)
  wrap.append(files)
  return wrap
}

function tryView() {
  const wrap = document.createElement('div')
  wrap.append(heading('Try it', 'Record from this browser or upload a file to confirm the server is working.'))
  const cardEl = document.createElement('div')
  cardEl.className = 'card grid'
  const options = ['<option value="auto">Auto-detect</option>']
    .concat(state.status.enabled_languages.map((code) => {
      const lang = state.status.languages.find((l) => l.code === code)
      return `<option value="${code}">${lang ? lang.name : code}</option>`
    }))
    .join('')
  cardEl.append($(`
    <div class="row">
      <select id="try-lang">${options}</select>
      <button class="btn" id="try-record">${state.recording ? 'Stop' : 'Record'}</button>
      <label class="btn secondary">Transcribe a file<input id="try-file" type="file" accept="audio/*,video/*" hidden /></label>
    </div>
    <p class="help">${state.tryStatus || 'Live text appears below while you speak.'}</p>
    <div class="transcript" id="try-text">${state.tryText || ''}</div>
    <p class="error">${state.error}</p>
  `))
  wrap.append(cardEl)
  wrap.querySelector('#try-record').onclick = () => toggleRecord(wrap)
  wrap.querySelector('#try-file').onchange = (event) => {
    const file = event.target.files[0]
    if (file) transcribeFile(file, wrap.querySelector('#try-lang').value)
  }
  return wrap
}

function integrateView() {
  const origin = location.origin
  const wrap = document.createElement('div')
  wrap.append(heading('Integration', 'Your backend mints a token. The customer app then connects directly.'))
  wrap.append($(`
    <div class="card">
      <p>1. Your backend creates a session token with an API key.</p>
      <pre>curl -X POST ${origin}${API}/v1/sessions \\
  -H "Authorization: Bearer YOUR_API_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"language":"auto"}'</pre>
      <p>2. Your customer app opens a WebSocket and sends audio directly.</p>
      <pre>const ws = new WebSocket('${origin.replace('http', 'ws')}${API}/v1/live')
ws.onopen = () => ws.send(JSON.stringify({ type: 'start', token, language: 'auto' }))
// then send 16 kHz mono PCM16 frames
// read { type: 'partial' | 'commit' | 'end', text }</pre>
      <p>3. For a finished file, upload it with the same token.</p>
      <pre>curl -X POST ${origin}${API}/v1/transcribe \\
  -H "Authorization: Bearer SESSION_TOKEN" \\
  -F file=@voice.ogg \\
  -F language=auto</pre>
    </div>
  `))
  return wrap
}

let media = null
let socket = null
let audioCtx = null
let processor = null

async function toggleRecord(wrap) {
  if (state.recording) {
    stopRecord()
    return
  }
  setError('')
  state.tryText = ''
  state.tryStatus = 'Starting…'
  render()
  try {
    const lang = document.getElementById('try-lang')?.value || 'auto'
    if (!state.status?.ready) throw new Error('Models are still downloading. Wait until the server is ready.')
    if (!navigator.mediaDevices?.getUserMedia) {
      throw new Error('This browser blocked the microphone. Open the admin page over HTTPS, or use localhost.')
    }
    const { token } = await api('/admin/try-token', { method: 'POST', body: JSON.stringify({ language: lang }) })
    media = await navigator.mediaDevices.getUserMedia({ audio: true })
    audioCtx = new AudioContext()
    const source = audioCtx.createMediaStreamSource(media)
    processor = audioCtx.createScriptProcessor(4096, 1, 1)
    const proto = location.protocol === 'https:' ? 'wss' : 'ws'
    socket = new WebSocket(`${proto}://${location.host}${API}/v1/live`)
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => socket.send(JSON.stringify({ type: 'start', token, language: lang }))
    socket.onerror = () => {
      setError(new Error('Could not open the live connection.'))
      stopRecord()
      render()
    }
    socket.onmessage = (event) => {
      const msg = JSON.parse(event.data)
      if (msg.type === 'ready') state.tryStatus = 'Listening…'
      if (msg.type === 'partial' || msg.type === 'replace') state.tryText = msg.text
      if (msg.type === 'commit' && !state.tryText) state.tryText = msg.text
      if (msg.type === 'end') {
        state.tryText = msg.text || state.tryText
        state.tryStatus = 'Done.'
        state.recording = false
      }
      if (msg.type === 'error') {
        setError(msg.message)
        stopRecord()
      }
      const box = document.getElementById('try-text')
      const status = document.querySelector('.help')
      if (box) box.textContent = state.tryText
      if (status && state.tryStatus) status.textContent = state.tryStatus
    }
    processor.onaudioprocess = (event) => {
      if (!socket || socket.readyState !== 1) return
      const input = event.inputBuffer.getChannelData(0)
      const pcm = downsample(input, audioCtx.sampleRate, 16000)
      socket.send(floatTo16(pcm))
    }
    source.connect(processor)
    processor.connect(audioCtx.destination)
    state.recording = true
    state.tryStatus = 'Listening…'
    render()
  } catch (err) {
    setError(err)
    stopRecord()
    render()
  }
}

function stopRecord() {
  state.recording = false
  if (socket && socket.readyState === 1) socket.send(JSON.stringify({ type: 'finish' }))
  processor?.disconnect()
  audioCtx?.close()
  media?.getTracks().forEach((t) => t.stop())
  processor = null
  audioCtx = null
  media = null
}

async function transcribeFile(file, language) {
  setError('')
  state.tryStatus = 'Transcribing file…'
  state.tryText = ''
  render()
  try {
    if (!state.status?.ready) throw new Error('Models are still downloading. Wait until the server is ready.')
    const { token } = await api('/admin/try-token', { method: 'POST', body: JSON.stringify({ language }) })
    const body = new FormData()
    body.append('file', file)
    body.append('language', language)
    const res = await fetch(API + '/v1/transcribe', {
      method: 'POST',
      headers: { Authorization: 'Bearer ' + token },
      body,
    })
    const data = await res.json().catch(() => ({}))
    if (!res.ok) throw new Error(data.error || 'Transcription failed')
    state.tryText = data.text
    state.tryStatus = `Done. ${data.language}, ${data.duration.toFixed(1)}s`
  } catch (err) {
    setError(err)
    state.tryStatus = ''
  }
  render()
}

function downsample(buffer, from, to) {
  if (from === to) return buffer
  const ratio = from / to
  const length = Math.floor(buffer.length / ratio)
  const out = new Float32Array(length)
  for (let i = 0; i < length; i++) {
    const idx = i * ratio
    const i0 = Math.floor(idx)
    const i1 = Math.min(i0 + 1, buffer.length - 1)
    const t = idx - i0
    out[i] = buffer[i0] * (1 - t) + buffer[i1] * t
  }
  return out
}

function floatTo16(float32) {
  const out = new Int16Array(float32.length)
  for (let i = 0; i < float32.length; i++) {
    const s = Math.max(-1, Math.min(1, float32[i]))
    out[i] = s < 0 ? s * 0x8000 : s * 0x7fff
  }
  return out.buffer
}

function formatBytes(n) {
  if (!n) return '0 B'
  if (n < 1e6) return (n / 1e3).toFixed(1) + ' KB'
  return (n / 1e6).toFixed(1) + ' MB'
}

function formatUptime(seconds) {
  const h = Math.floor(seconds / 3600)
  const m = Math.floor((seconds % 3600) / 60)
  return h ? `${h}h ${m}m` : `${m}m`
}

async function boot() {
  try {
    await refresh()
  } catch (err) {
    if (String(err.message).includes('admin login')) {
      state.status = { unauthorized: true }
    } else {
      try {
        const health = await fetch(API + '/admin/status', { credentials: 'same-origin' }).then((r) => r.json())
        state.status = health.setup_needed ? health : { unauthorized: true }
      } catch {
        state.status = { unauthorized: true }
      }
    }
  }
  render()
  setInterval(async () => {
    if (!state.status || state.status.setup_needed || state.status.unauthorized) return
    if (state.recording) return
    try {
      await refresh()
      if (state.view === 'overview' || state.view === 'sessions' || state.view === 'models') render()
    } catch {}
  }, 2000)
}

boot()
