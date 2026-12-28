import { languageName, normalizeLang, packForLang } from './languages'
import { readJson, writeJson } from './storage'

export type EngineMode = 'local' | 'cloud' | 'hybrid'

export type Config = {
  language: string
  preferred_languages: string[]
  auto_stop: boolean
  silence_seconds: number
  save_history: boolean
  engine: EngineMode
}

export const DEFAULT_CONFIG: Config = {
  language: 'auto',
  preferred_languages: ['en'],
  auto_stop: true,
  silence_seconds: 3,
  save_history: false,
  engine: 'local',
}

export function normalizeConfig(input: Partial<Config> | null | undefined): Config {
  const cfg: Config = { ...DEFAULT_CONFIG, ...(input ?? {}) }
  cfg.silence_seconds = Math.min(60, Math.max(1, Number(cfg.silence_seconds) || 3))
  cfg.preferred_languages = (cfg.preferred_languages ?? [])
    .map((code) => normalizeLang(code))
    .filter((code) => packForLang(code))
  cfg.preferred_languages = Array.from(new Set(cfg.preferred_languages)).sort()
  if (cfg.preferred_languages.length === 0 && cfg.language && cfg.language !== 'auto') {
    const lang = normalizeLang(cfg.language)
    if (packForLang(lang)) cfg.preferred_languages = [lang]
  }
  if (cfg.preferred_languages.length === 0) {
    cfg.preferred_languages = ['en']
  }
  cfg.language = cfg.preferred_languages.length === 1 ? cfg.preferred_languages[0] : 'auto'
  cfg.auto_stop = cfg.auto_stop !== false
  cfg.save_history = !!cfg.save_history
  cfg.engine = cfg.engine === 'cloud' || cfg.engine === 'hybrid' ? cfg.engine : 'local'
  return cfg
}

export function isCloudEngine(config: Config): boolean {
  return config.engine === 'cloud'
}

export function usesCloud(config: Config): boolean {
  return config.engine === 'cloud' || config.engine === 'hybrid'
}

export function usesLocal(config: Config): boolean {
  return config.engine === 'local' || config.engine === 'hybrid'
}

export async function loadConfig(): Promise<Config> {
  const raw = await readJson<Partial<Config> | null>('config.json', null)
  return normalizeConfig(raw ?? DEFAULT_CONFIG)
}

export async function saveConfig(config: Config): Promise<Config> {
  const cfg = normalizeConfig(config)
  await writeJson('config.json', cfg)
  return cfg
}

export function preferredLabel(config: Config): string {
  if (config.preferred_languages.length === 0) return 'Auto · all downloaded'
  if (config.preferred_languages.length === 1) {
    return languageName(config.preferred_languages[0])
  }
  return config.preferred_languages.map((code) => code.toUpperCase()).join(' · ')
}
