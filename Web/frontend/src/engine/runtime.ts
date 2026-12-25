import { publicAssetUrl } from '../federation/resolveAssetUrl'
import { loadModelBytes } from '../lib/models'
import { packForLang } from '../lib/languages'
import type { AsrWord, SessionEvent } from './text'

type WorkerReady = { type: 'ready'; threads?: number; langs?: string[] }

async function fetchWasm(name: string): Promise<ArrayBuffer> {
  const relaxed = await fetch(publicAssetUrl(`${name}-relaxed.wasm`)).catch(() => null)
  if (relaxed?.ok) {
    const buf = await relaxed.arrayBuffer()
    if (WebAssembly.validate(buf)) return buf
  }
  const plain = await fetch(publicAssetUrl(`${name}.wasm`))
  if (!plain.ok) throw new Error(`Could not load ${name}.wasm`)
  return plain.arrayBuffer()
}

function threadCount(): number {
  if (typeof SharedArrayBuffer === 'function' && self.crossOriginIsolated) {
    return Math.min(4, navigator.hardwareConcurrency || 1)
  }
  return 1
}

function workerUrl(file: string): string {
  return publicAssetUrl(`engine/${file}`)
}

export class TinyRuntime {
  private asr: Worker | null = null
  private lid: Worker | null = null
  private asrReady: Promise<void> | null = null
  private loaded = new Set<string>()
  private lidLangs: string[] = []
  private lidSeq = 0
  private lidWait = new Map<number, (probs: Float32Array | null) => void>()
  private helper = ''
  threads = 1
  onAsrMessage: ((msg: Record<string, unknown>) => void) | null = null

  reset(): void {
    this.asr?.terminate()
    this.lid?.terminate()
    this.asr = null
    this.lid = null
    this.asrReady = null
    this.loaded.clear()
    this.lidLangs = []
    this.lidWait.clear()
  }

  async boot(onStatus?: (status: string) => void): Promise<void> {
    if (this.asrReady) return this.asrReady
    this.asrReady = this.start(onStatus).catch((err) => {
      this.asrReady = null
      this.asr?.terminate()
      this.lid?.terminate()
      this.asr = null
      this.lid = null
      throw err
    })
    return this.asrReady
  }

  private async start(onStatus?: (status: string) => void): Promise<void> {
    onStatus?.('Loading recognition engine…')
    this.helper = await fetch(workerUrl('helper.js')).then((r) => r.text())
    const threads = threadCount()
    const [wasm, mt] = await Promise.all([
      fetchWasm('tinyasr'),
      threads > 1 ? fetchWasm('tinyasr-mt').catch(() => null) : Promise.resolve(null),
    ])
    const vad = await loadModelBytes('silero_vad.onnx')
    const para = await loadModelBytes('tinypar.tpar').catch(() => null)
    const lidModel = await loadModelBytes('tinylid.bin')
    const vadAsr = vad.slice(0)
    const vadLid = vad.slice(0)
    const paraAsr = para ? para.slice(0) : null

    this.asr = new Worker(workerUrl('asr.worker.js'))
    this.lid = new Worker(workerUrl('lid.worker.js'))

    const asrReady = new Promise<void>((resolve, reject) => {
      this.asr!.onmessage = (ev) => {
        const msg = ev.data as WorkerReady & Record<string, unknown>
        if (msg.type === 'ready') {
          this.threads = msg.threads ?? 1
          resolve()
          return
        }
        if (msg.type === 'error') {
          reject(new Error(String(msg.text ?? 'engine error')))
        }
        this.onAsrMessage?.(msg)
      }
      this.asr!.onerror = (err) => reject(err)
    })

    const lidReady = new Promise<void>((resolve, reject) => {
      this.lid!.onmessage = (ev) => {
        const msg = ev.data as WorkerReady & { id?: number; probs?: Float32Array | null; text?: string }
        if (msg.type === 'ready') {
          this.lidLangs = msg.langs ?? []
          resolve()
          return
        }
        if (msg.type === 'probs' && msg.id != null) {
          this.lidWait.get(msg.id)?.(msg.probs ?? null)
          this.lidWait.delete(msg.id)
        }
        if (msg.type === 'error') reject(new Error(String(msg.text ?? 'lid error')))
      }
      this.lid!.onerror = (err) => reject(err)
    })

    const lidWasm = wasm.slice(0)
    const lidMt = mt ? mt.slice(0) : null
    this.asr.postMessage(
      { type: 'init', wasm, vad: vadAsr, para: paraAsr, mt, threads, helper: this.helper },
      [wasm, vadAsr, ...(paraAsr ? [paraAsr] : []), ...(mt ? [mt] : [])],
    )
    this.lid.postMessage(
      { type: 'init', wasm: lidWasm, model: lidModel, vad: vadLid, mt: lidMt, threads, helper: this.helper },
      [lidWasm, lidModel, vadLid, ...(lidMt ? [lidMt] : [])],
    )

    await Promise.all([asrReady, lidReady])
  }

  async ensurePack(pack: string): Promise<string> {
    await this.boot()
    const file = `${pack}.tzf`
    if (this.loaded.has(file)) return file
    const buf = await loadModelBytes(file)
    await new Promise<void>((resolve, reject) => {
      const worker = this.asr!
      const prev = worker.onmessage
      worker.onmessage = (ev) => {
        const msg = ev.data as Record<string, unknown>
        if (msg.type === 'loaded' && msg.file === file) {
          this.loaded.add(file)
          worker.onmessage = prev
          resolve()
          return
        }
        if (msg.type === 'error') {
          worker.onmessage = prev
          reject(new Error(String(msg.text ?? 'model load failed')))
          return
        }
        prev?.call(worker, ev)
      }
      worker.postMessage({ type: 'model', file, buf }, [buf])
    })
    return file
  }

  async ensureLang(lang: string): Promise<string> {
    const pack = packForLang(lang)
    if (!pack) throw new Error(`No language pack for ${lang}`)
    return this.ensurePack(pack)
  }

  startSession(file: string, langs: string, start: string): void {
    this.asr?.postMessage({ type: 'start', file, langs, start })
  }

  pushAudio(pcm: Float32Array): void {
    const copy = pcm.slice()
    this.asr?.postMessage({ type: 'audio', x: copy }, [copy.buffer])
  }

  replay(file: string, langs: string, start: string, chunks: Float32Array[], finish: boolean): void {
    const copies = chunks.map((c) => c.slice())
    this.asr?.postMessage({ type: 'replay', file, langs, start, chunks: copies, finish })
  }

  stopSession(): void {
    this.asr?.postMessage({ type: 'stop' })
  }

  transcribeFile(file: string, langs: string, pcm: Float32Array): void {
    const copy = pcm.slice()
    this.asr?.postMessage({ type: 'file', file, langs, x: copy }, [copy.buffer])
  }

  async detect(audio: Float32Array, allowed: string[], exact: boolean): Promise<{ lang: string; p: number } | null> {
    await this.boot()
    if (!this.lid || this.lidLangs.length === 0) return null
    const id = ++this.lidSeq
    const copy = audio.slice()
    const probs = await new Promise<Float32Array | null>((resolve) => {
      this.lidWait.set(id, resolve)
      this.lid!.postMessage(
        { type: 'predict', id, x: copy, allowed: allowed.join(','), exact },
        [copy.buffer],
      )
    })
    if (!probs) return null
    let best = -1
    let bestP = -1
    for (let i = 0; i < probs.length; i++) {
      if (probs[i] > bestP) {
        bestP = probs[i]
        best = i
      }
    }
    if (best < 0) return null
    return { lang: this.lidLangs[best] ?? 'en', p: bestP }
  }
}

export const runtime = new TinyRuntime()

export function eventsFromMessage(msg: Record<string, unknown>): SessionEvent[] {
  if (msg.type !== 'events' || !Array.isArray(msg.ev)) return []
  return msg.ev as SessionEvent[]
}

export function wordsFromFile(msg: Record<string, unknown>): AsrWord[] {
  if (!Array.isArray(msg.words)) return []
  return msg.words as AsrWord[]
}
