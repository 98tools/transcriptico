import { API_BASE, HF_BASE } from './config-api'
import { LANGUAGES, PACKS, SHARED_FILES, packsForLangs, unpackedName } from './languages'
import { hasModel, readModel, writeModel } from './storage'

export type DownloadProgress = {
  label: string
  got: number
  total: number | null
}

export async function packReady(pack: string): Promise<boolean> {
  return hasModel(`${pack}.tzf`)
}

export async function sharedReady(): Promise<boolean> {
  return (
    (await hasModel('tinylid.bin')) &&
    (await hasModel('silero_vad.onnx')) &&
    (await hasModel('tinypar.tpar'))
  )
}

export async function missingShared(): Promise<string[]> {
  const missing: string[] = []
  for (const name of SHARED_FILES) {
    if (!(await hasModel(unpackedName(name)))) missing.push(name)
  }
  return missing
}

export async function downloadedLanguages(): Promise<string[]> {
  const ready: string[] = []
  for (const lang of LANGUAGES) {
    if (await packReady(lang.pack)) ready.push(lang.code)
  }
  return ready
}

export async function needsSetup(preferred: string[]): Promise<boolean> {
  if (!(await sharedReady())) return true
  const langs = preferred.length ? preferred : ['en']
  for (const pack of packsForLangs(langs)) {
    if (!(await packReady(pack))) return true
  }
  return false
}

async function gunzip(buf: ArrayBuffer): Promise<ArrayBuffer> {
  const bytes = new Uint8Array(buf)
  if (bytes.length < 2 || bytes[0] !== 0x1f || bytes[1] !== 0x8b) return buf
  const stream = new Blob([buf]).stream().pipeThrough(new DecompressionStream('gzip'))
  return new Response(stream).arrayBuffer()
}

async function fetchWithProgress(
  url: string,
  onProgress: (progress: DownloadProgress) => void,
  label: string,
): Promise<ArrayBuffer> {
  const res = await fetch(url)
  if (!res.ok) throw new Error(`${label}: ${res.status} ${res.statusText}`)
  const totalHeader = res.headers.get('content-length')
  const total = totalHeader ? Number(totalHeader) : null
  if (!res.body) {
    const buf = await res.arrayBuffer()
    onProgress({ label, got: buf.byteLength, total: buf.byteLength })
    return buf
  }
  const reader = res.body.getReader()
  const parts: Uint8Array[] = []
  let got = 0
  for (;;) {
    const { done, value } = await reader.read()
    if (done) break
    parts.push(value)
    got += value.length
    onProgress({ label, got, total: total && total > 0 ? total : null })
  }
  const out = new Uint8Array(got)
  let offset = 0
  for (const part of parts) {
    out.set(part, offset)
    offset += part.length
  }
  return out.buffer
}

async function downloadBytes(
  gzName: string,
  onProgress: (progress: DownloadProgress) => void,
): Promise<ArrayBuffer> {
  const urls = [`${HF_BASE}/${gzName}`, `${API_BASE}/api/v1/models/${gzName}`]
  let lastError: unknown
  for (const url of urls) {
    try {
      return await fetchWithProgress(url, onProgress, gzName)
    } catch (err) {
      lastError = err
    }
  }
  throw lastError instanceof Error ? lastError : new Error(`download ${gzName} failed`)
}

export async function downloadAndUnpack(
  gzName: string,
  onProgress: (progress: DownloadProgress) => void,
): Promise<void> {
  const dest = unpackedName(gzName)
  if (await hasModel(dest)) return
  const packed = await downloadBytes(gzName, onProgress)
  const unpacked = await gunzip(packed)
  await writeModel(dest, unpacked)
}

export async function loadModelBytes(name: string): Promise<ArrayBuffer> {
  const bytes = await readModel(name)
  if (!bytes) throw new Error(`${name} is not downloaded`)
  return bytes
}

export async function ensureModels(
  preferred: string[],
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  for (const file of await missingShared()) {
    onStatus(`Downloading ${file}…`)
    await downloadAndUnpack(file, onProgress)
  }
  const langs = preferred.length ? preferred : ['en']
  let packs = packsForLangs(langs)
  if (packs.length === 0) packs = ['en-ru-uk']
  for (const pack of packs) {
    if (!(await packReady(pack))) {
      onStatus(`Downloading ${pack}.tzf.gz…`)
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress)
    }
  }
}

export async function downloadPacks(
  packs: string[],
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  for (const file of await missingShared()) {
    onStatus(`Downloading ${file}…`)
    await downloadAndUnpack(file, onProgress)
  }
  if (packs.length === 0) {
    throw new Error('Check at least one language to download')
  }
  for (const pack of packs) {
    if (!(await packReady(pack))) {
      onStatus(`Downloading ${pack}.tzf.gz…`)
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress)
    }
  }
}

export async function downloadAll(
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  for (const file of SHARED_FILES) {
    if (!(await hasModel(unpackedName(file)))) {
      onStatus(`Downloading ${file}…`)
      await downloadAndUnpack(file, onProgress)
    }
  }
  for (const pack of PACKS) {
    if (!(await packReady(pack))) {
      onStatus(`Downloading ${pack}.tzf.gz…`)
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress)
    }
  }
  onStatus('All language packs downloaded')
}
