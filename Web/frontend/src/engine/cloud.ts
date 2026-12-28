import { SAMPLE_RATE } from '../lib/audio'
import { API_BASE } from '../lib/config-api'
import { packForLang } from '../lib/languages'
import { applyUserCurrentPoints } from '../lib/user-points'
import {
  mintServerSession,
  ServerLiveSession,
  type ServerLiveEvent,
} from './server'
import { joinWords, type SessionEvent } from './text'

export type CloudBackend = 'cf' | 'server'

export type CloudHealth = {
  ok: boolean
  ready: boolean
  backend: CloudBackend
  server_url?: string
}

export type CfLiveEvent = {
  type: string
  text?: string
  code?: string
  ev?: SessionEvent[]
  points?: number
  remainingPoints?: number
  minutes?: number
}

export type CloudStartOptions = {
  language: string
  languages?: string[]
  auto?: boolean
  beam?: number
  paragraphs?: boolean
  kind?: 'live' | 'file'
  durationSeconds?: number
}

function wsOrigin(): string {
  return location.origin.replace(/^http/, 'ws')
}

function cfWsUrl(ticket: string, options: CloudStartOptions): string {
  const lang = options.language && options.language !== 'auto' ? options.language : options.languages?.[0] || 'en'
  const pack = packForLang(lang) || 'en-ru-uk'
  const params = new URLSearchParams({
    ticket,
    lang,
    pack,
    beam: String(options.beam ?? 4),
    paragraphs: options.paragraphs === false ? '0' : '1',
    auto: options.auto ? '1' : '0',
    langs: (options.languages ?? []).join(','),
  })
  return `${wsOrigin()}${API_BASE}/api/v1/asr/ws?${params}`
}

let cachedHealth: CloudHealth | null = null

export async function fetchCloudHealth(): Promise<CloudHealth> {
  const res = await fetch(`${API_BASE}/api/v1/server/health`)
  const data = (await res.json().catch(() => null)) as
    | { ok?: boolean; ready?: boolean; backend?: string; error?: string }
    | null
  if (!res.ok || !data) throw new Error(data?.error || 'Cloud recognition is not reachable.')
  const health: CloudHealth = {
    ok: !!data.ok,
    ready: !!data.ready,
    backend: data.backend === 'server' ? 'server' : 'cf',
  }
  cachedHealth = health
  return health
}

export async function cloudBackend(): Promise<CloudBackend> {
  if (cachedHealth) return cachedHealth.backend
  return (await fetchCloudHealth()).backend
}

function pcmCopy(pcm: Float32Array): ArrayBuffer {
  const bytes = new ArrayBuffer(pcm.byteLength)
  new Uint8Array(bytes).set(new Uint8Array(pcm.buffer as ArrayBuffer, pcm.byteOffset, pcm.byteLength))
  return bytes
}

export class CfLiveSession {
  private socket: WebSocket | null = null
  private startedOk = false
  private ready = false
  private buffer: ArrayBuffer[] = []
  private resolveReady: (() => void) | null = null
  private rejectReady: ((err: Error) => void) | null = null
  private endWaiters: Array<(event: ServerLiveEvent) => void> = []
  onEvent: ((event: ServerLiveEvent) => void) | null = null
  onAsrEvents: ((events: SessionEvent[]) => void) | null = null

  async start(options: CloudStartOptions): Promise<void> {
    const session = await mintServerSession(options.language, {
      kind: options.kind ?? 'live',
      durationSeconds: options.durationSeconds,
    })
    const ready = new Promise<void>((resolve, reject) => {
      this.resolveReady = resolve
      this.rejectReady = reject
    })
    const socket = new WebSocket(cfWsUrl(session.token, options))
    this.socket = socket
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => {
      socket.send(
        JSON.stringify({
          type: 'start',
          lang: options.language && options.language !== 'auto' ? options.language : options.languages?.[0] || 'en',
          pack: packForLang(options.language !== 'auto' ? options.language : options.languages?.[0] || '') || 'en-ru-uk',
          beam: options.beam ?? 4,
          paragraphs: options.paragraphs !== false,
          auto: !!options.auto,
          langs: (options.languages ?? []).join(','),
        }),
      )
      this.startedOk = true
      this.ready = true
      this.flush()
      this.resolveReady?.()
      this.resolveReady = null
      this.rejectReady = null
    }
    socket.onmessage = (event) => {
      if (typeof event.data !== 'string') return
      const msg = JSON.parse(event.data) as CfLiveEvent
      if (msg.type === 'ready') return
      if (msg.type === 'billing') {
        if (typeof msg.remainingPoints === 'number') applyUserCurrentPoints(msg.remainingPoints)
        this.onEvent?.({
          type: 'billing',
          points: msg.points,
          remainingPoints: msg.remainingPoints,
          minutes: msg.minutes,
        })
      }
      if (msg.type === 'language' && msg.code) {
        this.onEvent?.({ type: 'language', code: msg.code })
      }
      if (msg.type === 'events' && msg.ev?.length) {
        this.onAsrEvents?.(msg.ev)
      }
      if (msg.type === 'error') {
        const err = new Error(msg.text || 'Cloud recognition error')
        this.rejectReady?.(err)
        this.resolveReady = null
        this.rejectReady = null
        this.onEvent?.({ type: 'error', message: msg.text })
      }
      if (msg.type === 'done') {
        const end = { type: 'end', text: '' }
        this.endWaiters.forEach((fn) => fn(end))
        this.endWaiters = []
        this.onEvent?.(end)
      }
    }
    socket.onerror = () => {
      if (!this.startedOk) this.rejectReady?.(new Error('Could not connect to Cloudflare recognition.'))
    }
    socket.onclose = () => {
      this.ready = false
      if (!this.startedOk) this.rejectReady?.(new Error('The cloud connection closed.'))
      this.endWaiters.forEach((fn) => fn({ type: 'end', text: '' }))
      this.endWaiters = []
    }
    await ready
  }

  push(pcm: Float32Array) {
    const bytes = pcmCopy(pcm)
    if (this.ready && this.socket?.readyState === WebSocket.OPEN) {
      this.socket.send(bytes)
    } else {
      this.buffer.push(bytes)
    }
  }

  private flush() {
    if (!this.ready || this.socket?.readyState !== WebSocket.OPEN) return
    for (const bytes of this.buffer) this.socket.send(bytes)
    this.buffer = []
  }

  finishAndWait(): Promise<ServerLiveEvent> {
    return new Promise((resolve) => {
      this.endWaiters.push(resolve)
      if (this.socket?.readyState === WebSocket.OPEN) {
        this.socket.send(JSON.stringify({ type: 'finish' }))
      } else {
        resolve({ type: 'end', text: '' })
      }
      setTimeout(() => resolve({ type: 'end', text: '' }), 8000)
    })
  }

  cancel() {
    this.buffer = []
    this.ready = false
    this.socket?.close()
    this.socket = null
  }

  close() {
    this.cancel()
  }
}

export type AnyCloudSession = ServerLiveSession | CfLiveSession

export async function startCloudSession(options: CloudStartOptions): Promise<AnyCloudSession> {
  const backend = await cloudBackend()
  if (backend === 'server') {
    const session = new ServerLiveSession()
    await session.start(options.language)
    return session
  }
  const session = new CfLiveSession()
  await session.start(options)
  return session
}

export async function transcribeOnCf(
  pcm: Float32Array,
  language: string,
  languages: string[],
  onStatus?: (status: string) => void,
): Promise<{ text: string; language: string }> {
  const session = new CfLiveSession()
  let committed = ''
  let partial = ''
  let detected = language
  let error: Error | null = null
  session.onEvent = (event) => {
    if (event.type === 'language' && event.code) detected = event.code
    if (event.type === 'error') error = new Error(event.message || 'Cloud recognition error')
  }
  session.onAsrEvents = (events) => {
    for (const event of events) {
      if (event.type === 'commit') {
        committed = `${committed}${committed && joinWords(event.words) ? ' ' : ''}${joinWords(event.words)}`.trim()
        partial = ''
      } else if (event.type === 'replace') {
        committed = joinWords(event.words)
        partial = ''
      } else if (event.type === 'partial') {
        partial = `${joinWords(event.open ?? [])} ${joinWords(event.tail ?? [])}`.trim()
      }
    }
  }
  onStatus?.('Connecting to Cloudflare…')
  await session.start({
    language: language === 'auto' ? 'en' : language,
    languages,
    auto: language === 'auto' || languages.length !== 1,
    kind: 'file',
    durationSeconds: pcm.length / SAMPLE_RATE,
  })
  const packet = 16000
  for (let i = 0; i < pcm.length; i += packet) {
    session.push(pcm.subarray(i, i + packet))
  }
  await session.finishAndWait()
  session.close()
  if (error) throw error
  return { text: (partial || committed).trim(), language: detected }
}

export function isCfSession(session: AnyCloudSession): session is CfLiveSession {
  return session instanceof CfLiveSession
}

