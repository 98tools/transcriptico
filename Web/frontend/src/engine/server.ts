import { API_BASE } from '../lib/config-api'
import { ensureSession } from '../lib/ensure-session'
import { applyUserCurrentPoints } from '../lib/user-points'
import { authHeaders } from '../lib/session'

export type ServerSession = {
  token: string
  billing_token?: string
  expires_at: string
  server_url: string
  points_charged?: number
  remaining_points?: number
  billed_minutes?: number
}

export type ServerLiveEvent = {
  type: string
  text?: string
  code?: string
  name?: string
  language?: string
  message?: string
  cancelled?: boolean
  points?: number
  remainingPoints?: number
  minutes?: number
}

function trimSlash(value: string): string {
  return value.replace(/\/$/, '')
}

export function resolveServerBase(serverUrl: string): string {
  const raw = trimSlash(serverUrl || '')
  const absolute = raw.startsWith('http')
    ? raw
    : `${location.origin}${raw.startsWith('/') ? raw : `/${raw}`}`
  return absolute.endsWith('/ms/transcriptico-server') ? absolute : `${absolute}/ms/transcriptico-server`
}

export function serverWsUrl(serverUrl: string): string {
  return `${resolveServerBase(serverUrl).replace(/^http/, 'ws')}/v1/live`
}

export function floatToPcm16(pcm: Float32Array): ArrayBuffer {
  const out = new Int16Array(pcm.length)
  for (let i = 0; i < pcm.length; i++) {
    const sample = Math.max(-1, Math.min(1, pcm[i]))
    out[i] = sample < 0 ? sample * 0x8000 : sample * 0x7fff
  }
  return out.buffer
}

export async function fetchServerHealth(): Promise<{
  ok: boolean
  ready: boolean
  backend?: 'cf' | 'server'
}> {
  const res = await fetch(`${API_BASE}/api/v1/server/health`)
  const data = (await res.json().catch(() => null)) as {
    ok?: boolean
    ready?: boolean
    backend?: string
    error?: string
  } | null
  if (!res.ok || !data) throw new Error(data?.error || 'Cloud recognition is not reachable.')
  return {
    ok: !!data.ok,
    ready: !!data.ready,
    backend: data.backend === 'server' ? 'server' : 'cf',
  }
}

async function authorizedJson(
  path: string,
  body: unknown,
  fallbackError: string,
  retried = false,
): Promise<ServerSession> {
  await ensureSession(retried)
  const res = await fetch(`${API_BASE}${path}`, {
    method: 'POST',
    headers: authHeaders({ 'Content-Type': 'application/json' }),
    credentials: 'include',
    body: JSON.stringify(body),
  })
  if (res.status === 401 && !retried) {
    return authorizedJson(path, body, fallbackError, true)
  }
  const data = (await res.json().catch(() => ({}))) as ServerSession & { error?: string }
  if (!res.ok) throw new Error(data.error || fallbackError)
  if (typeof data.remaining_points === 'number') applyUserCurrentPoints(data.remaining_points)
  return data
}

export async function mintServerSession(
  language?: string,
  options?: { kind?: 'live' | 'file'; durationSeconds?: number },
): Promise<ServerSession> {
  return authorizedJson(
    '/api/v1/server/session',
    {
      language: language || 'auto',
      kind: options?.kind ?? 'live',
      duration_seconds: options?.durationSeconds,
    },
    'Could not start a server session.',
  )
}

export async function tickServerBilling(billingToken: string): Promise<ServerSession> {
  return authorizedJson(
    '/api/v1/server/tick',
    { billing_token: billingToken },
    'Could not continue cloud billing.',
  )
}

export async function transcribeOnServer(
  file: File,
  language: string,
  durationSeconds?: number,
): Promise<{ text: string; language: string }> {
  const session = await mintServerSession(language, { kind: 'file', durationSeconds })
  const body = new FormData()
  body.append('file', file)
  body.append('language', language || 'auto')
  const res = await fetch(`${resolveServerBase(session.server_url)}/v1/transcribe`, {
    method: 'POST',
    headers: { Authorization: `Bearer ${session.token}` },
    body,
  })
  const data = (await res.json().catch(() => ({}))) as { text?: string; language?: string; error?: string }
  if (!res.ok) throw new Error(data.error || 'Server transcription failed.')
  return { text: data.text ?? '', language: data.language ?? language }
}

export class ServerLiveSession {
  private socket: WebSocket | null = null
  private startedOk = false
  private billingToken: string | null = null
  private tickTimer: number | null = null
  private resolveReady: (() => void) | null = null
  private rejectReady: ((err: Error) => void) | null = null
  private endWaiters: Array<(event: ServerLiveEvent) => void> = []
  onEvent: ((event: ServerLiveEvent) => void) | null = null

  async start(language: string): Promise<void> {
    const session = await mintServerSession(language, { kind: 'live' })
    this.billingToken = session.billing_token ?? null
    this.startTicks()
    const ready = new Promise<void>((resolve, reject) => {
      this.resolveReady = resolve
      this.rejectReady = reject
    })
    const socket = new WebSocket(serverWsUrl(session.server_url))
    this.socket = socket
    socket.binaryType = 'arraybuffer'
    socket.onopen = () => {
      socket.send(JSON.stringify({ type: 'start', token: session.token, language: language || 'auto' }))
    }
    socket.onmessage = (event) => {
      const msg = JSON.parse(String(event.data)) as ServerLiveEvent
      if (msg.type === 'ready') {
        this.startedOk = true
        this.resolveReady?.()
        this.resolveReady = null
        this.rejectReady = null
      }
      if (msg.type === 'error') {
        const err = new Error(msg.message || 'Server recognition error')
        this.rejectReady?.(err)
        this.resolveReady = null
        this.rejectReady = null
      }
      if (msg.type === 'end') {
        this.endWaiters.forEach((fn) => fn(msg))
        this.endWaiters = []
      }
      this.onEvent?.(msg)
    }
    socket.onerror = () => {
      if (!this.startedOk) this.rejectReady?.(new Error('Could not connect to the transcriptico server.'))
    }
    socket.onclose = () => {
      if (!this.startedOk) this.rejectReady?.(new Error('The server connection closed.'))
      this.endWaiters.forEach((fn) => fn({ type: 'end', text: '' }))
      this.endWaiters = []
    }
    await ready
  }

  push(pcm: Float32Array) {
    if (this.socket?.readyState === WebSocket.OPEN) {
      this.socket.send(floatToPcm16(pcm))
    }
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
    if (this.socket?.readyState === WebSocket.OPEN) {
      this.socket.send(JSON.stringify({ type: 'cancel' }))
    }
    this.close()
  }

  close() {
    this.stopTicks()
    this.socket?.close()
    this.socket = null
  }

  private startTicks() {
    this.stopTicks()
    if (!this.billingToken) return
    this.tickTimer = window.setInterval(() => {
      void this.tick()
    }, 60_000)
  }

  private stopTicks() {
    if (this.tickTimer != null) {
      window.clearInterval(this.tickTimer)
      this.tickTimer = null
    }
  }

  private async tick() {
    if (!this.billingToken) return
    try {
      const next = await tickServerBilling(this.billingToken)
      if (next.billing_token) this.billingToken = next.billing_token
      this.onEvent?.({
        type: 'billing',
        points: next.points_charged,
        remainingPoints: next.remaining_points,
        minutes: next.billed_minutes,
      })
    } catch (err) {
      this.onEvent?.({
        type: 'error',
        message: err instanceof Error ? err.message : 'Could not continue cloud billing.',
      })
      this.close()
    }
  }
}
