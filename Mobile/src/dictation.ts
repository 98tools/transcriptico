import { AppState, PermissionsAndroid, Platform } from "react-native";
import Transcriptico from "../modules/transcriptico";
import type { EngineEvent } from "../modules/transcriptico";
import { Config, preferredLabel } from "./config";
import { pushHistory } from "./history";
import { languageName, packForLang } from "./languages";
import { downloadAndUnpack, downloadedLanguages, packReady } from "./models";

export type DictationView = {
  mode: "hidden" | "setup" | "listening" | "error";
  status: string;
  transcript: string;
  language: string;
  languageCode: string;
  languages: { code: string; name: string }[];
  detectAny: boolean;
  progress: number | null;
  progressLabel: string;
  ready: boolean;
  dictating: boolean;
};

type Listener = (view: DictationView, fieldText: string) => void;

const emptyView = (): DictationView => ({
  mode: "setup",
  status: "Preparing models…",
  transcript: "",
  language: "English",
  languageCode: "",
  languages: [],
  detectAny: false,
  progress: null,
  progressLabel: "",
  ready: false,
  dictating: false,
});

export class DictationController {
  config: Config;
  view: DictationView = emptyView();
  fieldText = "";
  private pendingInsert = "";
  private sessionText = "";
  private focusKey: string | null = null;
  private followFocus = false;
  private refocusTarget = false;
  private systemTarget = false;
  private listener: Listener | null = null;
  private historyListeners: (() => void)[] = [];
  private uiListeners: ((screen: "settings" | "history") => void)[] = [];
  private lastTarget: "field" | "system" | null = "field";

  constructor(config: Config) {
    this.config = config;
  }

  subscribe(listener: Listener) {
    this.listener = listener;
    listener(this.view, this.fieldText);
    return () => {
      if (this.listener === listener) this.listener = null;
    };
  }

  onHistory(listener: () => void) {
    this.historyListeners.push(listener);
  }

  onUi(listener: (screen: "settings" | "history") => void) {
    this.uiListeners.push(listener);
  }

  setConfig(config: Config) {
    this.config = config;
  }

  setFieldText(text: string) {
    this.fieldText = text;
  }

  async boot(modelsPath: string) {
    await Transcriptico.setModelsDir(modelsPath);
    await Transcriptico.setPreferred(this.config.preferred_languages);
    Transcriptico.addListener("onEngine", (event) => {
      void this.onEngine(event);
    });
    Transcriptico.addListener("onFocus", (event) => {
      void this.onFocus(event.key, event.ours);
    });
    Transcriptico.addListener("onDictate", (event) => {
      if (event.action === "cancel") void this.cancel();
      else if (event.action === "copy") void Transcriptico.copyText(this.view.transcript);
      else if (event.action === "any") void this.detectAny();
      else if (event.action === "lang" && event.code) void this.setLanguage(event.code);
      else if (event.action === "settings") {
        this.uiListeners.forEach((listener) => listener("settings"));
      } else if (event.action === "history") {
        this.uiListeners.forEach((listener) => listener("history"));
      } else void this.toggle(true);
    });
    await this.prepare();
  }

  async prepare() {
    this.patch({ mode: "setup", status: "Preparing models…", progress: null });
    try {
      await Transcriptico.setPreferred(this.config.preferred_languages);
      await needsDownload(this.config.preferred_languages, (status, progress, label) => {
        this.patch({ mode: "setup", status, progress, progressLabel: label, transcript: label });
      });
      await Transcriptico.prepare();
    } catch (error) {
      this.patch({
        mode: "error",
        status: error instanceof Error ? error.message : String(error),
        ready: false,
      });
    }
  }

  async toggle(fromSystem = false) {
    if (this.view.dictating) await this.finish();
    else await this.start(fromSystem);
  }

  async start(fromSystem = false) {
    if (!this.view.ready) {
      this.patch({ mode: "setup", status: "Still preparing models…" });
      await this.prepare();
      return;
    }
    this.systemTarget = fromSystem || (Platform.OS === "android" && AppState.currentState !== "active");
    this.lastTarget = this.systemTarget ? "system" : "field";
    this.followFocus = this.config.follow_focus;
    this.refocusTarget = this.config.refocus_target && !this.followFocus;
    this.pendingInsert = "";
    this.sessionText = "";
    this.focusKey = null;
    await Transcriptico.rememberTarget();
    const granted = await ensureMicrophone();
    if (!granted) {
      this.patch({ mode: "error", status: "Cannot start microphone", dictating: false });
      return;
    }
    this.patch({
      mode: "listening",
      status: "Listening…",
      transcript: "",
      language: preferredLabel(this.config),
      languageCode: "",
      languages: dictationLanguages(this.config),
      detectAny: false,
      progress: null,
      dictating: true,
    });
    try {
      await Transcriptico.startMic();
    } catch (error) {
      this.patch({
        mode: "error",
        status: error instanceof Error ? error.message : "Cannot start microphone",
        dictating: false,
      });
      return;
    }
    await Transcriptico.start(
      this.config.preferred_languages,
      this.config.auto_stop,
      this.config.silence_seconds,
      this.followFocus,
    );
    await Transcriptico.setOverlayTranscript("", "Listening…");
  }

  async finish() {
    if (!this.view.dictating) {
      this.patch({ mode: "hidden" });
      return;
    }
    await Transcriptico.stopMic();
    await Transcriptico.stop();
  }

  async cancel() {
    await this.rememberHistory("");
    await Transcriptico.stopMic();
    this.patch({ dictating: false, mode: "hidden", transcript: "" });
    await Transcriptico.cancel();
  }

  async setLanguage(code: string) {
    if (!this.view.dictating) return;
    const pack = packForLang(code);
    if (!pack) return;
    if (!packReady(pack)) {
      this.patch({ status: `Downloading ${languageName(code)} pack…` });
      await downloadAndUnpack(`${pack}.tzf.gz`, (progress) => {
        this.showDownload(progress.label, progress.got, progress.total);
      });
    }
    this.patch({
      detectAny: false,
      language: languageName(code),
      languageCode: code,
      status: "Switching language…",
    });
    await Transcriptico.setLanguage(code);
  }

  async detectAny() {
    if (!this.view.dictating) return;
    this.patch({ detectAny: true, status: "Detecting any language…" });
    await Transcriptico.detectAny();
  }

  async insertHistory(text: string): Promise<boolean> {
    if (this.lastTarget === "system" || this.usesSystemTarget() || this.view.dictating) {
      await Transcriptico.restoreTarget();
      const wrote = await Transcriptico.insertText(text);
      if (!wrote) {
        this.patch({ status: "Click a text box first." });
      }
      return wrote;
    }
    this.fieldText += text;
    this.emit();
    return true;
  }

  private async onEngine(event: EngineEvent) {
    switch (event.type) {
      case "ready":
        this.patch({
          ready: true,
          mode: this.view.dictating ? "listening" : "hidden",
          status: "Ready",
          transcript: this.view.dictating ? this.view.transcript : "",
          progress: null,
          progressLabel: "",
        });
        break;
      case "status":
        this.patch({ status: event.text ?? this.view.status });
        break;
      case "download":
        this.showDownload(event.label ?? "", event.got ?? 0, event.total ?? null);
        break;
      case "level":
        break;
      case "partial":
        this.patch({ transcript: event.text ?? "" });
        await Transcriptico.setOverlayTranscript(event.text || "Listening…", this.view.status);
        break;
      case "commit":
        if (event.text) await this.commit(event.text);
        break;
      case "replaceAll":
        await this.replaceAll(event.text ?? "");
        break;
      case "language":
        this.patch({ language: event.name ?? this.view.language, languageCode: event.code ?? "" });
        break;
      case "finished":
        await this.onFinished(event.text ?? "");
        break;
      case "cancelled":
        await this.rememberHistory("");
        this.patch({ dictating: false, mode: "hidden" });
        break;
      case "error":
        await this.rememberHistory("");
        await Transcriptico.stopMic();
        this.patch({ dictating: false, mode: "error", status: event.text ?? "Error", ready: this.view.ready });
        break;
    }
  }

  private async onFocus(key: string, ours: boolean) {
    if (!this.view.dictating || ours) return;
    if (!this.followFocus && this.refocusTarget) return;
    if (this.focusKey === key) return;
    const hadFocus = this.focusKey !== null;
    this.focusKey = key;
    if (!hadFocus) return;
    if (this.followFocus) {
      await this.rememberHistory("");
      this.pendingInsert = "";
      this.sessionText = "";
      this.patch({ transcript: "" });
      await Transcriptico.newFocus();
      return;
    }
    this.pendingInsert = "";
    if (this.sessionText) {
      const wrote = await this.write(this.sessionText);
      if (wrote) this.pendingInsert = this.sessionText;
    }
  }

  private async commit(piece: string) {
    if (this.refocusTarget) await Transcriptico.restoreTarget();
    const wrote = await this.write(piece);
    if (wrote) this.pendingInsert += piece;
    this.sessionText += piece;
  }

  private async replaceAll(text: string) {
    if (this.refocusTarget) await Transcriptico.restoreTarget();
    if (this.pendingInsert) {
      await this.erase(this.pendingInsert);
    }
    const wrote = text ? await this.write(text) : true;
    this.pendingInsert = wrote ? text : "";
    this.sessionText = text;
  }

  private async onFinished(text: string) {
    await Transcriptico.stopMic();
    const leftover = text.trim();
    if (leftover && this.pendingInsert.trim() !== leftover) {
      if (this.refocusTarget) await Transcriptico.restoreTarget();
      if (this.pendingInsert) await this.erase(this.pendingInsert);
      const wrote = await this.write(leftover);
      if (wrote) this.pendingInsert = leftover;
      this.sessionText = leftover;
    }
    await this.rememberHistory(text.trim());
    this.patch({ dictating: false, mode: "hidden" });
  }

  private usesSystemTarget() {
    return this.systemTarget || (Platform.OS === "android" && AppState.currentState !== "active");
  }

  private async write(text: string): Promise<boolean> {
    if (this.usesSystemTarget()) {
      this.systemTarget = true;
      for (let attempt = 0; attempt < 4; attempt += 1) {
        const wrote = await Transcriptico.insertText(text);
        if (wrote) return true;
        await new Promise((resolve) => setTimeout(resolve, 80));
      }
      this.patch({ status: "Click a text box first." });
      return false;
    }
    this.fieldText += text;
    this.emit();
    return true;
  }

  private async erase(text: string) {
    if (this.usesSystemTarget()) {
      await Transcriptico.deleteInserted(text);
      return;
    }
    if (this.fieldText.endsWith(text)) {
      this.fieldText = this.fieldText.slice(0, -text.length);
      this.emit();
    }
  }

  private async rememberHistory(extra: string) {
    if (!this.config.save_history || this.view.mode === "setup") return;
    const live = (this.view.transcript || this.sessionText).trim();
    const text = extra.length >= live.length && extra ? extra : live;
    if (!text) return;
    await pushHistory(text);
    this.historyListeners.forEach((listener) => listener());
  }

  private showDownload(label: string, got: number, total: number | null) {
    const mb = (n: number) => (n / 1e6).toFixed(1);
    const progressLabel = total ? `${mb(got)} / ${mb(total)} MB` : `${mb(got)} MB`;
    this.patch({
      mode: this.view.dictating ? this.view.mode : "setup",
      status: `Downloading ${label}`,
      transcript: progressLabel,
      progress: total ? got / Math.max(total, 1) : null,
      progressLabel,
    });
  }

  private patch(partial: Partial<DictationView>) {
    this.view = { ...this.view, ...partial };
    this.emit();
  }

  private emit() {
    this.listener?.(this.view, this.fieldText);
    void Transcriptico.setOverlayState(
      JSON.stringify({
        mode: this.view.mode,
        status: this.view.status,
        transcript: this.view.transcript,
        language: this.view.language,
        languageCode: this.view.languageCode,
        languages: this.view.languages,
        detectAny: this.view.detectAny,
        dictating: this.view.dictating,
      }),
    );
  }
}

function dictationLanguages(config: Config) {
  const codes = config.preferred_languages.length ? config.preferred_languages : downloadedLanguages();
  return codes.map((code) => ({ code, name: languageName(code) }));
}

async function ensureMicrophone(): Promise<boolean> {
  if (Platform.OS === "android") {
    const result = await PermissionsAndroid.request(PermissionsAndroid.PERMISSIONS.RECORD_AUDIO);
    if (result === PermissionsAndroid.RESULTS.GRANTED && Platform.Version >= 33) {
      await PermissionsAndroid.request(PermissionsAndroid.PERMISSIONS.POST_NOTIFICATIONS);
    }
    return result === PermissionsAndroid.RESULTS.GRANTED;
  }
  return Transcriptico.requestMicrophone();
}

async function needsDownload(
  preferred: string[],
  report: (status: string, progress: number | null, label: string) => void,
) {
  const { ensureModels } = await import("./models");
  await ensureModels(
    preferred,
    (progress) => {
      const mb = (n: number) => (n / 1e6).toFixed(1);
      const label = progress.total
        ? `${mb(progress.got)} / ${mb(progress.total)} MB`
        : `${mb(progress.got)} MB`;
      report(`Downloading ${progress.label}`, progress.total ? progress.got / progress.total : null, label);
    },
    (status) => report(status, null, ""),
  );
}
