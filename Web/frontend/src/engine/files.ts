import type { EngineMode } from '../lib/app-config'
import { SAMPLE_RATE, decodeToMono16k } from '../lib/audio'
import { getAccessToken } from '../lib/session'
import { languageName, normalizeLang, packForLang } from '../lib/languages'
import { downloadedLanguages, downloadAndUnpack, packReady } from '../lib/models'
import { cloudBackend, transcribeOnCf } from './cloud'
import { runtime } from './runtime'
import { transcribeOnServer } from './server'
import { joinWords, type AsrWord } from './text'

export type FileProgress = {
  status: string
  progress: number | null
}

async function transcribeOnCloud(
  file: File,
  preferred: string[],
  onProgress: (progress: FileProgress) => void,
  language: string,
): Promise<{ text: string; language: string }> {
  const backend = await cloudBackend()
  if (backend === 'server') {
    onProgress({ status: `Decoding ${file.name}…`, progress: null })
    const pcm = await decodeToMono16k(await file.arrayBuffer())
    onProgress({ status: `Sending ${file.name} to the server…`, progress: null })
    const result = await transcribeOnServer(file, language, pcm.length / SAMPLE_RATE)
    return {
      text: result.text.trim(),
      language: languageName(result.language || language),
    }
  }
  onProgress({ status: `Decoding ${file.name}…`, progress: null })
  const pcm = await decodeToMono16k(await file.arrayBuffer())
  onProgress({ status: `Transcribing ${file.name} on Cloudflare…`, progress: null })
  const result = await transcribeOnCf(pcm, language, preferred, (status) => {
    onProgress({ status, progress: null })
  })
  return {
    text: result.text.trim(),
    language: languageName(result.language || language),
  }
}

export async function transcribeAudioFile(
  file: File,
  preferred: string[],
  onProgress: (progress: FileProgress) => void,
  options?: { engine?: EngineMode; language?: string },
): Promise<{ text: string; language: string }> {
  if (options?.engine === 'cloud') {
    if (!getAccessToken()) throw new Error('Sign in to use cloud recognition.')
    const language = options.language && options.language !== 'auto'
      ? options.language
      : preferred.length === 1
        ? preferred[0]
        : 'auto'
    return transcribeOnCloud(file, preferred, onProgress, language)
  }
  onProgress({ status: `Decoding ${file.name}…`, progress: null })
  const pcm = await decodeToMono16k(await file.arrayBuffer())
  const downloaded = await downloadedLanguages()
  let allowed = preferred.length ? preferred : downloaded
  if (allowed.length === 0) allowed = ['en']

  let lang = allowed.length === 1 ? allowed[0] : ''
  if (!lang) {
    onProgress({ status: 'Detecting language…', progress: null })
    await runtime.boot()
    const guess = await runtime.detect(pcm, allowed, true)
    const detected = guess ? normalizeLang(guess.lang) : ''
    lang =
      detected && packForLang(detected) && allowed.includes(detected)
        ? detected
        : allowed.includes('en')
          ? 'en'
          : allowed[0]
  }

  const pack = packForLang(lang)
  if (!pack) throw new Error(`No language pack for ${lang}`)
  if (!(await packReady(pack))) {
    onProgress({ status: `Downloading ${pack}.tzf.gz…`, progress: 0 })
    await downloadAndUnpack(`${pack}.tzf.gz`, (p) => {
      onProgress({
        status: `Downloading ${p.label}`,
        progress: p.total ? p.got / p.total : null,
      })
    })
  }

  await runtime.boot()
  const model = await runtime.ensureLang(lang)
  onProgress({ status: `Transcribing ${file.name}…`, progress: 0 })

  const words: AsrWord[] = []
  const result = await new Promise<{ text: string; language: string }>((resolve, reject) => {
    const prev = runtime.onAsrMessage
    runtime.onAsrMessage = (msg) => {
      prev?.(msg)
      if (msg.type === 'filewords' && Array.isArray(msg.words)) {
        words.push(...(msg.words as AsrWord[]))
      } else if (msg.type === 'progress') {
        onProgress({
          status: `Transcribing ${file.name}…`,
          progress: typeof msg.done === 'number' ? msg.done : null,
        })
      } else if (msg.type === 'filedone') {
        runtime.onAsrMessage = prev
        const finalWords = Array.isArray(msg.words) && msg.words.length ? (msg.words as AsrWord[]) : words
        resolve({
          text: joinWords(finalWords).trim(),
          language: languageName(typeof msg.lang === 'string' ? msg.lang : lang),
        })
      } else if (msg.type === 'error') {
        runtime.onAsrMessage = prev
        reject(new Error(String(msg.text ?? 'Transcription failed')))
      }
    }
    runtime.transcribeFile(model, lang, pcm)
  })

  return result
}
