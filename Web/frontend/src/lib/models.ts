import { API_BASE, HF_BASE } from './config-api'
import { LANGUAGES, SHARED_FILES, packsForLangs, unpackedName } from './languages'
import {
  deleteAllModels as clearStoredModels,
  deleteModel as removeStoredModel,
  hasModel,
  listModelNames,
  modelByteLength,
  readModel,
  writeModel,
} from './storage'

export type DownloadProgress = {
  label: string
  got: number
  total: number | null
}

export type ModelDownloadState = {
  file: string | null
  got: number
  total: number | null
  active: boolean
}

export type StoredModel = {
  name: string
  bytes: number
}

type DownloadListener = (state: ModelDownloadState) => void
type ModelsListener = () => void

const downloadListeners = new Set<DownloadListener>()
const modelsListeners = new Set<ModelsListener>()
let downloadState: ModelDownloadState = { file: null, got: 0, total: null, active: false }

function setDownloadState(next: ModelDownloadState) {
  downloadState = next
  for (const listener of downloadListeners) listener(downloadState)
}

function notifyModelsChanged() {
  for (const listener of modelsListeners) listener()
}

export function getModelDownload(): ModelDownloadState {
  return downloadState
}

export function subscribeModelDownload(listener: DownloadListener): () => void {
  downloadListeners.add(listener)
  listener(downloadState)
  return () => {
    downloadListeners.delete(listener)
  }
}

export function subscribeModelsChanged(listener: ModelsListener): () => void {
  modelsListeners.add(listener)
  return () => {
    modelsListeners.delete(listener)
  }
}

export function modelLabel(name: string): string {
  if (name === 'tinylid.bin') return 'Language detection'
  if (name === 'silero_vad.onnx') return 'Speech detection'
  if (name === 'tinypar.tpar') return 'Paragraphs'
  if (name.endsWith('.tzf')) {
    const pack = name.slice(0, -4)
    const langs = LANGUAGES.filter((lang) => lang.pack === pack).map((lang) => lang.name)
    if (langs.length === 0) return `${pack} pack`
    if (langs.length <= 3) return `${langs.join(', ')} pack`
    return `${langs.slice(0, 3).join(', ')} +${langs.length - 3} pack`
  }
  return name
}

export function neededModelFiles(preferred: string[]): string[] {
  return [...SHARED_FILES.map(unpackedName), ...neededPacks(preferred).map((pack) => `${pack}.tzf`)]
}

export async function deleteStoredModel(name: string): Promise<void> {
  await removeStoredModel(name)
  notifyModelsChanged()
}

export async function deleteAllStoredModels(): Promise<void> {
  await clearStoredModels()
  notifyModelsChanged()
}

export async function listStoredModels(): Promise<StoredModel[]> {
  const names = await listModelNames()
  const stored: StoredModel[] = []
  for (const name of names) {
    const bytes = await modelByteLength(name)
    if (bytes != null) stored.push({ name, bytes })
  }
  return stored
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

export function neededPacks(preferred: string[]): string[] {
  const langs = preferred.length ? preferred : ['en']
  const packs = packsForLangs(langs)
  return packs.length ? packs : ['en-ru-uk']
}

export async function missingNeeded(preferred: string[]): Promise<string[]> {
  const missing = await missingShared()
  for (const pack of neededPacks(preferred)) {
    if (!(await packReady(pack))) missing.push(`${pack}.tzf.gz`)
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

export async function storedPacks(): Promise<string[]> {
  const names = await listModelNames()
  return names.filter((name) => name.endsWith('.tzf')).map((name) => name.slice(0, -4))
}

export async function needsSetup(preferred: string[]): Promise<boolean> {
  return (await missingNeeded(preferred)).length > 0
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
  setDownloadState({ file: gzName, got: 0, total: null, active: true })
  try {
    const packed = await downloadBytes(gzName, (progress) => {
      setDownloadState({ file: gzName, got: progress.got, total: progress.total, active: true })
      onProgress(progress)
    })
    const unpacked = await gunzip(packed)
    await writeModel(dest, unpacked)
    notifyModelsChanged()
  } finally {
    setDownloadState({ file: null, got: 0, total: null, active: false })
  }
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
  for (const pack of neededPacks(preferred)) {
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
