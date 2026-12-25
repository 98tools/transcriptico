export type Language = { code: string; name: string; pack: string }

export const LANGUAGES: Language[] = [
  { code: 'en', name: 'English', pack: 'en-ru-uk' },
  { code: 'ru', name: 'Russian', pack: 'en-ru-uk' },
  { code: 'uk', name: 'Ukrainian', pack: 'en-ru-uk' },
  { code: 'es', name: 'Spanish', pack: 'en-es-it-pt' },
  { code: 'it', name: 'Italian', pack: 'en-es-it-pt' },
  { code: 'pt', name: 'Portuguese', pack: 'en-es-it-pt' },
  { code: 'fr', name: 'French', pack: 'fr-de' },
  { code: 'de', name: 'German', pack: 'fr-de' },
  { code: 'ar', name: 'Arabic', pack: 'ar' },
  { code: 'fa', name: 'Persian', pack: 'fa' },
  { code: 'zh', name: 'Chinese', pack: 'zh' },
  { code: 'yue', name: 'Cantonese', pack: 'yue' },
  { code: 'ja', name: 'Japanese', pack: 'ja' },
  { code: 'ko', name: 'Korean', pack: 'ko' },
  { code: 'hi', name: 'Hindi', pack: 'hi-mr-ur' },
  { code: 'mr', name: 'Marathi', pack: 'hi-mr-ur' },
  { code: 'ur', name: 'Urdu', pack: 'hi-mr-ur' },
  { code: 'bn', name: 'Bengali', pack: 'bn' },
  { code: 'tr', name: 'Turkish', pack: 'tr-az' },
  { code: 'az', name: 'Azerbaijani', pack: 'tr-az' },
  { code: 'pl', name: 'Polish', pack: 'pl-cs-sk' },
  { code: 'cs', name: 'Czech', pack: 'pl-cs-sk' },
  { code: 'sk', name: 'Slovak', pack: 'pl-cs-sk' },
  { code: 'id', name: 'Indonesian', pack: 'id-ms' },
  { code: 'ms', name: 'Malay', pack: 'id-ms' },
  { code: 'vi', name: 'Vietnamese', pack: 'vi' },
  { code: 'th', name: 'Thai', pack: 'th-lo' },
  { code: 'lo', name: 'Lao', pack: 'th-lo' },
  { code: 'nl', name: 'Dutch', pack: 'nl-sv-no-da-is-af' },
  { code: 'sv', name: 'Swedish', pack: 'nl-sv-no-da-is-af' },
  { code: 'no', name: 'Norwegian', pack: 'nl-sv-no-da-is-af' },
  { code: 'nb', name: 'Norwegian Bokmål', pack: 'nl-sv-no-da-is-af' },
  { code: 'nn', name: 'Norwegian Nynorsk', pack: 'nl-sv-no-da-is-af' },
  { code: 'da', name: 'Danish', pack: 'nl-sv-no-da-is-af' },
  { code: 'is', name: 'Icelandic', pack: 'nl-sv-no-da-is-af' },
  { code: 'af', name: 'Afrikaans', pack: 'nl-sv-no-da-is-af' },
  { code: 'hu', name: 'Hungarian', pack: 'hu-fi-et' },
  { code: 'fi', name: 'Finnish', pack: 'hu-fi-et' },
  { code: 'et', name: 'Estonian', pack: 'hu-fi-et' },
  { code: 'el', name: 'Greek', pack: 'el' },
  { code: 'he', name: 'Hebrew', pack: 'he' },
  { code: 'ro', name: 'Romanian', pack: 'ro-sq' },
  { code: 'sq', name: 'Albanian', pack: 'ro-sq' },
  { code: 'bg', name: 'Bulgarian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'sr', name: 'Serbian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'hr', name: 'Croatian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'bs', name: 'Bosnian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'sl', name: 'Slovenian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'mk', name: 'Macedonian', pack: 'bg-sr-hr-bs-sl-mk' },
  { code: 'ta', name: 'Tamil', pack: 'ta-te-kn-ml' },
  { code: 'te', name: 'Telugu', pack: 'ta-te-kn-ml' },
  { code: 'kn', name: 'Kannada', pack: 'ta-te-kn-ml' },
  { code: 'ml', name: 'Malayalam', pack: 'ta-te-kn-ml' },
  { code: 'gu', name: 'Gujarati', pack: 'gu-bn-pa-si-or-as' },
  { code: 'pa', name: 'Punjabi', pack: 'gu-bn-pa-si-or-as' },
  { code: 'si', name: 'Sinhala', pack: 'gu-bn-pa-si-or-as' },
  { code: 'or', name: 'Odia', pack: 'gu-bn-pa-si-or-as' },
  { code: 'as', name: 'Assamese', pack: 'gu-bn-pa-si-or-as' },
  { code: 'uz', name: 'Uzbek', pack: 'uz' },
  { code: 'kk', name: 'Kazakh', pack: 'kk-ky' },
  { code: 'ky', name: 'Kyrgyz', pack: 'kk-ky' },
  { code: 'ka', name: 'Georgian', pack: 'ka-hy' },
  { code: 'hy', name: 'Armenian', pack: 'ka-hy' },
  { code: 'lt', name: 'Lithuanian', pack: 'lt-lv' },
  { code: 'lv', name: 'Latvian', pack: 'lt-lv' },
  { code: 'be', name: 'Belarusian', pack: 'be' },
  { code: 'am', name: 'Amharic', pack: 'am' },
  { code: 'my', name: 'Burmese', pack: 'my' },
  { code: 'km', name: 'Khmer', pack: 'en-km' },
  { code: 'ku', name: 'Kurdish', pack: 'ku' },
  { code: 'tg', name: 'Tajik', pack: 'tg' },
  { code: 'tk', name: 'Turkmen', pack: 'tk' },
  { code: 'tt', name: 'Tatar', pack: 'tt-ba' },
  { code: 'ba', name: 'Bashkir', pack: 'tt-ba' },
  { code: 'mn', name: 'Mongolian', pack: 'mn' },
]

export const PACKS = Array.from(new Set(LANGUAGES.map((lang) => lang.pack)))

export const SHARED_FILES = ['tinylid.bin.gz', 'silero_vad.onnx.gz', 'tinypar.tpar.gz'] as const

export function normalizeLang(code: string): string {
  const lower = code.trim().toLowerCase().replace(/_/g, '-')
  const base = lower.split('-')[0] ?? lower
  if (lower === 'ckb' || lower === 'ku-sorani' || lower === 'kmr' || lower === 'ku-kurmanji') return 'ku'
  if (lower === 'iw') return 'he'
  if (lower === 'in') return 'id'
  if (lower === 'nb' || lower === 'nn') return 'no'
  if (lower === 'cmn' || lower === 'zh-cn' || lower === 'zh-hans' || lower === 'zh-tw' || lower === 'zh-hant') return 'zh'
  if (lower === 'fil') return 'en'
  if (lower.startsWith('uz')) return 'uz'
  if (lower.startsWith('sr')) return 'sr'
  if (lower.startsWith('ja')) return 'ja'
  if (lower.startsWith('zh')) return 'zh'
  return base
}

export function languageName(code: string): string {
  const n = normalizeLang(code)
  return LANGUAGES.find((lang) => lang.code === n)?.name ?? n
}

export function packForLang(code: string): string | undefined {
  const n = normalizeLang(code)
  return LANGUAGES.find((lang) => lang.code === n)?.pack
}

export function packsForLangs(langs: string[]): string[] {
  const packs: string[] = []
  for (const lang of langs) {
    const pack = packForLang(lang)
    if (pack && !packs.includes(pack)) packs.push(pack)
  }
  return packs
}

export function unpackedName(gzName: string): string {
  return gzName.endsWith('.gz') ? gzName.slice(0, -3) : gzName
}

export function isRtlText(text: string): boolean {
  return /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFF]/.test(text)
}

const MODEL_LANG: Record<string, string> = {
  no: 'no-Bokmål',
  zh: 'zh-Hans',
  ku: 'ku-Kurmanji',
  uz: 'uz-Latn',
}

export function asrLangCode(code: string): string {
  const n = normalizeLang(code)
  return MODEL_LANG[n] ?? n
}
