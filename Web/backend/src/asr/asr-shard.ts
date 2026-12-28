import { DurableObject } from 'cloudflare:workers'
import { CREDITS_PER_MINUTE } from '../lib/billing'
import { chargeCloudCredits, insufficientCreditsMessage } from '../lib/charge'
import { consumePoints } from '../db/auth-points'
import { createTranscripticoRequest } from '../db/auth-requests'
import { modelFileForPack, packForLang } from '../lib/languages'
import type { Bindings } from '../types'
import { gunzip, readModelFile } from './models'
import tinyasrModule from './tinyasr.wasm'
import tinyasrRelaxedModule from './tinyasr-relaxed.wasm'
import { TinyAsrRuntime } from './tinyasr-runtime'

type Attachment = {
  sessionId: string
  pack: string
  lang: string
  langs: string
  beam: number
  paragraphs: boolean
  auto: boolean
  started: boolean
  userId: string
  kind: string
  prepaid: number
  billed: number
  nextChargeAt: number
}

type LiveSession = {
  handle: number
  lang: string
  autoPending: boolean
  buffered: Float32Array[]
  bufferedSamples: number
}

type InboxItem = {
  ws: WebSocket
  payload?: string | ArrayBuffer
  close?: boolean
}

export class AsrShard extends DurableObject<Bindings> {
  private runtime: TinyAsrRuntime | null = null
  private loadedPack: string | null = null
  private vad: Uint8Array | null = null
  private lidBytes: Uint8Array | null = null
  private para: Uint8Array | null = null
  private live = new Map<WebSocket, LiveSession>()
  private origin = ''
  private inbox: InboxItem[] = []
  private draining: Promise<void> | null = null
  private loading: Promise<TinyAsrRuntime> | null = null

  constructor(ctx: DurableObjectState, env: Bindings) {
    super(ctx, env)
  }

  private maxSessions(): number {
    return Math.max(1, Number(this.env.MAX_SESSIONS_PER_SHARD || '4'))
  }

  async fetch(request: Request): Promise<Response> {
    const url = new URL(request.url)
    if (url.pathname.endsWith('/capacity')) {
      return Response.json({
        sessions: this.ctx.getWebSockets().length,
        max: this.maxSessions(),
      })
    }

    if (request.headers.get('Upgrade') !== 'websocket') {
      return new Response('expected websocket', { status: 426 })
    }
    if (this.ctx.getWebSockets().length >= this.maxSessions()) {
      return new Response('shard full', { status: 503 })
    }

    const pair = new WebSocketPair()
    const client = pair[0]
    const server = pair[1]
    this.ctx.acceptWebSocket(server)
    const pack = url.searchParams.get('pack') || 'en-ru-uk'
    this.origin = url.searchParams.get('origin') || this.origin
    server.serializeAttachment({
      sessionId: crypto.randomUUID(),
      pack,
      lang: url.searchParams.get('lang') || 'en',
      langs: url.searchParams.get('langs') || '',
      beam: Number(url.searchParams.get('beam') || '4'),
      paragraphs: url.searchParams.get('paragraphs') !== '0',
      auto: url.searchParams.get('auto') === '1',
      started: false,
      userId: url.searchParams.get('userId') || '',
      kind: url.searchParams.get('kind') || 'live',
      prepaid: Math.max(0, Number(url.searchParams.get('prepaid') || '0') || 0),
      billed: Math.max(0, Number(url.searchParams.get('billed') || '0') || 0),
      nextChargeAt: 0,
    } satisfies Attachment)
    server.send(JSON.stringify({ type: 'ready', pack }))
    return new Response(null, { status: 101, webSocket: client })
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    // TinyASR WASM is not reentrant. Enqueue and return so Cloudflare does not
    // treat every 100 ms packet as a blocked Durable Object request.
    this.enqueue({
      ws,
      payload: typeof message === 'string' ? message : message.slice(0),
    })
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    this.enqueue({ ws, close: true })
  }

  async webSocketError(ws: WebSocket): Promise<void> {
    this.enqueue({ ws, close: true })
  }

  private enqueue(item: InboxItem): void {
    this.inbox.push(item)
    this.ensureDraining()
  }

  private ensureDraining(): void {
    if (this.draining) return
    this.draining = this.drain().finally(() => {
      this.draining = null
      if (this.inbox.length) this.ensureDraining()
    })
    this.ctx.waitUntil(this.draining)
  }

  private async drain(): Promise<void> {
    while (this.inbox.length) {
      const item = this.inbox.shift()!
      if (item.close) {
        this.dropSession(item.ws)
        continue
      }
      if (item.payload === undefined) continue
      if (typeof item.payload === 'string') {
        await this.handleMessage(item.ws, item.payload)
        continue
      }
      await this.handleMessage(item.ws, this.coalesceAudio(item))
      // TinyASR's second pass can block for >1s. Yield so queued packets land
      // in the inbox and can be coalesced instead of overflowing the DO queue.
      await this.yieldForInbox()
    }
  }

  private yieldForInbox(): Promise<void> {
    return new Promise((resolve) => setTimeout(resolve, 0))
  }

  private coalesceAudio(first: InboxItem): ArrayBuffer {
    const parts = [new Float32Array(first.payload as ArrayBuffer)]
    let samples = parts[0].length
    // Catch up when the shard is behind: one TinyASR push can take several packets.
    const maxSamples = 16000 * 2
    while (this.inbox.length && samples < maxSamples) {
      const next = this.inbox[0]
      if (next.close || next.ws !== first.ws || typeof next.payload !== 'object' || !next.payload) break
      this.inbox.shift()
      const pcm = new Float32Array(next.payload)
      parts.push(pcm)
      samples += pcm.length
    }
    if (parts.length === 1) return first.payload as ArrayBuffer
    const out = new Float32Array(samples)
    let offset = 0
    for (const part of parts) {
      out.set(part, offset)
      offset += part.length
    }
    return out.buffer
  }

  private async handleMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    try {
      if (typeof message === 'string') {
        await this.onControl(ws, message)
        return
      }
      await this.onAudio(ws, message)
    } catch (error) {
      ws.send(JSON.stringify({ type: 'error', text: error instanceof Error ? error.message : String(error) }))
    }
  }

  private attachment(ws: WebSocket): Attachment {
    return (ws.deserializeAttachment() as Attachment | null) ?? {
      sessionId: 'unknown',
      pack: 'en-ru-uk',
      lang: 'en',
      langs: '',
      beam: 4,
      paragraphs: true,
      auto: false,
      started: false,
      userId: '',
      kind: 'live',
      prepaid: 0,
      billed: 0,
      nextChargeAt: 0,
    }
  }

  async alarm(): Promise<void> {
    const now = Date.now()
    let next = 0
    for (const ws of this.ctx.getWebSockets()) {
      const meta = this.attachment(ws)
      if (!meta.started || !meta.userId || !meta.nextChargeAt) continue
      if (now >= meta.nextChargeAt) {
        const charged = await this.chargeNextMinute(ws, meta)
        if (!charged) continue
      }
      const updated = this.attachment(ws)
      if (updated.started && updated.nextChargeAt) {
        next = next ? Math.min(next, updated.nextChargeAt) : updated.nextChargeAt
      }
    }
    if (next) await this.ctx.storage.setAlarm(next)
  }

  private async scheduleAlarm(at: number): Promise<void> {
    const current = await this.ctx.storage.getAlarm()
    if (!current || at < current) await this.ctx.storage.setAlarm(at)
  }

  private async chargeNextMinute(ws: WebSocket, meta: Attachment): Promise<boolean> {
    const points = CREDITS_PER_MINUTE
    if (!this.env.AUTH_DB || !meta.userId) {
      const nextChargeAt = Date.now() + 60_000
      ws.serializeAttachment({ ...meta, billed: meta.billed + 1, nextChargeAt })
      await this.scheduleAlarm(nextChargeAt)
      return true
    }
    const result = await consumePoints(this.env.AUTH_DB, meta.userId, points)
    if (!result.ok) {
      const message =
        result.error === 'insufficient_points'
          ? insufficientCreditsMessage(points, result.currentPoints)
          : 'Could not charge credits for cloud recognition.'
      ws.send(JSON.stringify({ type: 'error', text: message }))
      try {
        ws.close(4002, 'insufficient credits')
      } catch {
        // already closing
      }
      this.dropSession(ws)
      return false
    }
    try {
      await createTranscripticoRequest(this.env.AUTH_DB, meta.userId, points, {
        kind: 'live-tick',
        backend: 'cf',
        minutes: meta.billed + 1,
        sessionId: meta.sessionId,
      })
    } catch (err) {
      console.error('transcriptico request log failed', err)
    }
    const nextChargeAt = Date.now() + 60_000
    const billed = meta.billed + 1
    ws.serializeAttachment({ ...meta, billed, nextChargeAt })
    ws.send(
      JSON.stringify({
        type: 'billing',
        points,
        remainingPoints: result.remainingPoints,
        minutes: billed,
      }),
    )
    await this.scheduleAlarm(nextChargeAt)
    return true
  }

  private async startBilling(ws: WebSocket, meta: Attachment): Promise<Attachment | null> {
    if (!meta.userId) return meta
    const nextChargeAt = Date.now() + 60_000
    if (meta.prepaid > 0 || meta.billed > 0) {
      const next = { ...meta, nextChargeAt }
      ws.serializeAttachment(next)
      await this.scheduleAlarm(nextChargeAt)
      return next
    }
    try {
      const charged = await chargeCloudCredits(this.env, meta.userId, CREDITS_PER_MINUTE, {
        kind: 'live',
        backend: 'cf',
        minutes: 1,
        sessionId: meta.sessionId,
      })
      const next = { ...meta, billed: 1, nextChargeAt }
      ws.serializeAttachment(next)
      ws.send(
        JSON.stringify({
          type: 'billing',
          points: CREDITS_PER_MINUTE,
          remainingPoints: charged.remainingPoints,
          minutes: 1,
        }),
      )
      await this.scheduleAlarm(nextChargeAt)
      return next
    } catch (error) {
      const text = error instanceof Error ? error.message : 'Could not charge credits for cloud recognition.'
      ws.send(JSON.stringify({ type: 'error', text }))
      try {
        ws.close(4002, 'insufficient credits')
      } catch {
        // already closing
      }
      this.dropSession(ws)
      return null
    }
  }

  private dropSession(ws: WebSocket): void {
    const live = this.live.get(ws)
    if (live && this.runtime && live.handle) {
      try {
        this.runtime.drop(live.handle)
      } catch {
        // session may already be gone after a runtime reset
      }
    }
    this.live.delete(ws)
  }

  private async ensureRuntime(pack: string, paragraphs: boolean): Promise<TinyAsrRuntime> {
    if (this.runtime && this.vad && this.loadedPack === pack && (!paragraphs || this.para)) {
      return this.runtime
    }
    if (this.loading) await this.loading
    if (this.runtime && this.vad && this.loadedPack === pack && (!paragraphs || this.para)) {
      return this.runtime
    }
    const load = this.loadRuntime(pack, paragraphs)
    this.loading = load
    try {
      return await load
    } finally {
      if (this.loading === load) this.loading = null
    }
  }

  private async loadRuntime(pack: string, paragraphs: boolean): Promise<TinyAsrRuntime> {
    if (!this.runtime) {
      try {
        this.runtime = await TinyAsrRuntime.create(tinyasrRelaxedModule)
      } catch {
        this.runtime = await TinyAsrRuntime.create(tinyasrModule)
      }
    }
    if (!this.vad) {
      this.vad = await gunzip(await readModelFile(this.env, 'silero_vad.onnx.gz'))
    }
    if (paragraphs && !this.para) {
      this.para = await gunzip(await readModelFile(this.env, 'tinypar.tpar.gz'))
    }
    if (this.loadedPack !== pack) {
      const asr = await gunzip(await readModelFile(this.env, modelFileForPack(pack)))
      this.runtime.loadModels(asr, this.vad, paragraphs ? (this.para ?? undefined) : undefined)
      this.loadedPack = pack
    }
    return this.runtime
  }

  private async ensureLid(): Promise<void> {
    if (!this.runtime || !this.vad) return
    if (!this.lidBytes) {
      this.lidBytes = await gunzip(await readModelFile(this.env, 'tinylid.bin.gz'))
    }
    this.runtime.loadLid(this.lidBytes, this.vad)
  }

  private async onControl(ws: WebSocket, raw: string): Promise<void> {
    const msg = JSON.parse(raw) as {
      type: string
      lang?: string
      pack?: string
      langs?: string
      beam?: number
      paragraphs?: boolean
      auto?: boolean
    }
    const current = this.attachment(ws)
    if (msg.type === 'start') {
      const lang = msg.lang || current.lang
      const pack = msg.pack || packForLang(lang) || current.pack
      const next: Attachment = {
        ...current,
        lang,
        pack,
        langs: msg.langs ?? current.langs,
        beam: msg.beam ?? current.beam,
        paragraphs: msg.paragraphs ?? current.paragraphs,
        auto: msg.auto ?? current.auto,
        started: true,
      }
      ws.serializeAttachment(next)
      if (!(await this.startBilling(ws, next))) return
      ws.send(JSON.stringify({ type: 'status', text: 'Loading TinyASR on the shard…' }))
      const runtime = await this.ensureRuntime(pack, next.paragraphs)
      if (next.auto) {
        await this.ensureLid()
        this.live.set(ws, {
          handle: 0,
          lang: next.lang,
          autoPending: true,
          buffered: [],
          bufferedSamples: 0,
        })
        ws.send(JSON.stringify({ type: 'status', text: 'Listening — detecting language' }))
        return
      }
      const handle = runtime.startSession(next.lang, next.beam)
      this.live.set(ws, {
        handle,
        lang: next.lang,
        autoPending: false,
        buffered: [],
        bufferedSamples: 0,
      })
      ws.send(JSON.stringify({ type: 'status', text: 'Listening on Cloudflare' }))
      return
    }
    if (msg.type === 'finish') {
      await this.finishSession(ws)
    }
  }

  private concat(chunks: Float32Array[]): Float32Array {
    const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0)
    const out = new Float32Array(total)
    let offset = 0
    for (const chunk of chunks) {
      out.set(chunk, offset)
      offset += chunk.length
    }
    return out
  }

  private detectLang(audio: Float32Array, meta: Attachment): string {
    return this.runtime?.detect(audio, meta.langs) || packFallback(meta)
  }

  private async onAudio(ws: WebSocket, buffer: ArrayBuffer): Promise<void> {
    const live = this.live.get(ws)
    const meta = this.attachment(ws)
    if (!meta.started) return
    const runtime = await this.ensureRuntime(meta.pack, meta.paragraphs)
    const pcm = new Float32Array(buffer)
    if (!live) {
      const handle = meta.auto ? 0 : runtime.startSession(meta.lang, meta.beam)
      this.live.set(ws, {
        handle,
        lang: meta.lang,
        autoPending: meta.auto,
        buffered: meta.auto ? [pcm] : [],
        bufferedSamples: meta.auto ? pcm.length : 0,
      })
      if (!meta.auto) {
        const events = runtime.push(handle, pcm)
        if (events.length) ws.send(JSON.stringify({ type: 'events', ev: events }))
      }
      return
    }

    if (live.autoPending) {
      live.buffered.push(pcm)
      live.bufferedSamples += pcm.length
      if (live.bufferedSamples < 16000 * 1.6) return
      await this.ensureLid()
      const audio = this.concat(live.buffered)
      const detected = this.detectLang(audio, meta)
      const pack = packForLang(detected) || meta.pack
      if (pack !== meta.pack) {
        await this.ensureRuntime(pack, meta.paragraphs)
      }
      live.lang = detected
      live.handle = runtime.startSession(detected, meta.beam)
      live.autoPending = false
      ws.serializeAttachment({ ...meta, lang: detected, pack, auto: false })
      ws.send(JSON.stringify({ type: 'language', code: detected }))
      for (const chunk of live.buffered) {
        const events = runtime.push(live.handle, chunk)
        if (events.length) ws.send(JSON.stringify({ type: 'events', ev: events }))
      }
      live.buffered = []
      live.bufferedSamples = 0
      return
    }

    const events = runtime.push(live.handle, pcm)
    if (events.length) ws.send(JSON.stringify({ type: 'events', ev: events }))
  }

  private async finishSession(ws: WebSocket): Promise<void> {
    const live = this.live.get(ws)
    const meta = this.attachment(ws)
    if (live?.autoPending) {
      await this.ensureRuntime(meta.pack, meta.paragraphs)
      await this.ensureLid()
      const audio = this.concat(live.buffered)
      const detected = (audio.length ? this.detectLang(audio, meta) : null) || packFallback(meta)
      live.handle = this.runtime!.startSession(detected, meta.beam)
      for (const chunk of live.buffered) this.runtime!.push(live.handle, chunk)
      live.autoPending = false
      ws.send(JSON.stringify({ type: 'language', code: detected }))
    }
    if (live?.handle && this.runtime) {
      const events = this.runtime.finish(live.handle)
      if (events.length) ws.send(JSON.stringify({ type: 'events', ev: events }))
    }
    this.live.delete(ws)
    ws.serializeAttachment({ ...meta, started: false })
    ws.send(JSON.stringify({ type: 'done' }))
  }
}

function packFallback(meta: Attachment): string {
  if (meta.lang && meta.lang !== 'auto') return meta.lang
  const first = meta.langs.split(',').map((item) => item.trim()).find(Boolean)
  return first || 'en'
}
