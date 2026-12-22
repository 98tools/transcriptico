import { File } from "expo-file-system";
import { appDir, readJson, writeJson } from "./storage";
import { languageName, normalizeLang, packForLang } from "./languages";

export type Config = {
  language: string;
  preferred_languages: string[];
  auto_stop: boolean;
  silence_seconds: number;
  start_with_windows: boolean;
  follow_focus: boolean;
  refocus_target: boolean;
  save_history: boolean;
};

export const DEFAULT_CONFIG: Config = {
  language: "auto",
  preferred_languages: ["en"],
  auto_stop: true,
  silence_seconds: 3,
  start_with_windows: false,
  follow_focus: false,
  refocus_target: false,
  save_history: false,
};

function configFile(): File {
  return new File(appDir(), "config.json");
}

export function normalizeConfig(input: Partial<Config> | null | undefined): Config {
  const cfg: Config = { ...DEFAULT_CONFIG, ...(input ?? {}) };
  cfg.silence_seconds = Math.min(60, Math.max(1, Number(cfg.silence_seconds) || 3));
  cfg.preferred_languages = (cfg.preferred_languages ?? [])
    .map((code) => normalizeLang(code))
    .filter((code) => packForLang(code));
  cfg.preferred_languages = Array.from(new Set(cfg.preferred_languages)).sort();
  if (cfg.preferred_languages.length === 0 && cfg.language && cfg.language !== "auto") {
    const lang = normalizeLang(cfg.language);
    if (packForLang(lang)) cfg.preferred_languages = [lang];
  }
  if (cfg.preferred_languages.length === 0) {
    cfg.preferred_languages = ["en"];
  }
  cfg.language = cfg.preferred_languages.length === 1 ? cfg.preferred_languages[0] : "auto";
  cfg.auto_stop = cfg.auto_stop !== false;
  cfg.start_with_windows = !!cfg.start_with_windows;
  cfg.follow_focus = !!cfg.follow_focus;
  cfg.refocus_target = !!cfg.refocus_target;
  cfg.save_history = !!cfg.save_history;
  return cfg;
}

export async function loadConfig(): Promise<Config> {
  const raw = await readJson<Partial<Config> | null>(configFile(), null);
  return normalizeConfig(raw ?? DEFAULT_CONFIG);
}

export async function saveConfig(config: Config): Promise<Config> {
  const cfg = normalizeConfig(config);
  await writeJson(configFile(), cfg);
  return cfg;
}

export function preferredLabel(config: Config): string {
  if (config.preferred_languages.length === 0) return "Auto · all downloaded";
  if (config.preferred_languages.length === 1) {
    const code = config.preferred_languages[0];
    return languageName(code);
  }
  return config.preferred_languages.map((code) => code.toUpperCase()).join(" · ");
}
