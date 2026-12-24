import { MaterialIcons } from "@expo/vector-icons";
import { StatusBar } from "expo-status-bar";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AppState,
  BackHandler,
  Image,
  KeyboardAvoidingView,
  Linking,
  Platform,
  Pressable,
  ScrollView,
  StyleSheet,
  Switch,
  Text,
  TextInput,
  View,
  useColorScheme,
} from "react-native";
import { SafeAreaProvider, SafeAreaView } from "react-native-safe-area-context";
import Transcriptico from "./modules/transcriptico";
import { Config, loadConfig, preferredLabel, saveConfig } from "./src/config";
import { DictationController, DictationView } from "./src/dictation";
import { HistoryEntry, clearHistory, loadHistory, removeHistory } from "./src/history";
import { LANGUAGES, packsForLangs } from "./src/languages";
import { downloadAll, downloadPacks, packReady } from "./src/models";
import { fsPath, modelsDir } from "./src/storage";
import { Theme, isRtl, themeFor } from "./src/theme";
import { AppBar, BottomNav, Card, CheckBox, FilledButton, Slider, StatusChip, TonalButton, ripple } from "./src/ui";

type Screen = "home" | "files" | "settings" | "history";

export default function App() {
  return (
    <SafeAreaProvider>
      <Root />
    </SafeAreaProvider>
  );
}

function Root() {
  const scheme = useColorScheme();
  const theme = themeFor(scheme === "dark");
  const [screen, setScreen] = useState<Screen>("home");
  const [config, setConfig] = useState<Config | null>(null);
  const [view, setView] = useState<DictationView | null>(null);
  const [field, setField] = useState("");
  const [history, setHistory] = useState<HistoryEntry[]>([]);
  const [selected, setSelected] = useState(0);
  const [copied, setCopied] = useState(false);
  const [menuOpen, setMenuOpen] = useState(false);
  const [fileName, setFileName] = useState("");
  const [fileStatus, setFileStatus] = useState("Choose an audio file, or share one from another app.");
  const [fileTranscript, setFileTranscript] = useState("");
  const [fileBusy, setFileBusy] = useState(false);
  const controller = useRef<DictationController | null>(null);
  const fileBusyRef = useRef(false);

  useEffect(() => {
    let alive = true;
    (async () => {
      const loaded = await loadConfig();
      if (!alive) return;
      setConfig(loaded);
      const dictation = new DictationController(loaded);
      controller.current = dictation;
      dictation.subscribe((next, fieldText) => {
        setView(next);
        setField(fieldText);
      });
      dictation.onHistory(() => {
        void loadHistory().then(setHistory);
      });
      dictation.onUi((next) => setScreen(next));
      setHistory(await loadHistory());
      await Transcriptico.setStartOnBoot(loaded.start_with_windows);
      await dictation.boot(fsPath(modelsDir().uri));
      try {
        await Transcriptico.setOverlayVisible(false);
      } catch {
        // Overlay permission can be granted later from the home screen.
      }
      await consumeSharedAudio();
    })();
    const appState = AppState.addEventListener("change", (state) => {
      if (state === "active") {
        void Transcriptico.setOverlayVisible(false).catch(() => undefined);
      } else if (state === "background") {
        void Transcriptico.setOverlayVisible(true).catch(() => undefined);
      }
    });
    const sub = Linking.addEventListener("url", ({ url }) => {
      if (url.includes("dictate")) void controller.current?.toggle(true);
      else if (url.startsWith("file:") || url.startsWith("content:")) void openSharedUrl(url);
    });
    const shared = Transcriptico.addListener("onSharedAudio", () => {
      void consumeSharedAudio();
    });
    const active = AppState.addEventListener("change", (state) => {
      if (state === "active") void consumeSharedAudio();
    });
    void Linking.getInitialURL().then((url) => {
      if (url && (url.startsWith("file:") || url.startsWith("content:"))) void openSharedUrl(url);
    });
    return () => {
      alive = false;
      sub.remove();
      shared.remove();
      active.remove();
      appState.remove();
    };
  }, []);

  async function transcribePaths(paths: string[], names: string[]) {
    if (fileBusyRef.current) return;
    fileBusyRef.current = true;
    setFileBusy(true);
    setScreen("files");
    setFileTranscript("");
    const parts: string[] = [];
    try {
      setFileStatus("Preparing models…");
      for (let i = 0; i < 150 && !controller.current?.view.ready; i += 1) {
        await new Promise((resolve) => setTimeout(resolve, 200));
      }
      if (!controller.current?.view.ready) {
        throw new Error("Models are still preparing.");
      }
      for (let i = 0; i < paths.length; i += 1) {
        const name = names[i] || `Audio ${i + 1}`;
        setFileName(name);
        setFileStatus(paths.length > 1 ? `Transcribing ${name} (${i + 1} of ${paths.length})…` : `Transcribing ${name}…`);
        const text = (await Transcriptico.transcribeFile(paths[i], "auto")).trim();
        if (text) parts.push(text);
      }
      const transcript = parts.join("\n\n");
      setFileTranscript(transcript);
      setFileStatus(transcript ? "Transcript ready." : "No speech was found in this audio.");
    } catch (error) {
      setFileStatus(error instanceof Error ? error.message : String(error));
    } finally {
      fileBusyRef.current = false;
      setFileBusy(false);
    }
  }

  async function consumeSharedAudio() {
    try {
      const shared = await Transcriptico.takeSharedAudio();
      if (!shared?.path) return;
      const paths = (shared.paths || shared.path).split("\n").filter(Boolean);
      const names = (shared.names || shared.name).split("\n").filter(Boolean);
      await transcribePaths(paths, names);
    } catch {
      // Sharing is optional until a file actually arrives.
    }
  }

  async function openSharedUrl(url: string) {
    try {
      if (Transcriptico.captureSharedAudio) {
        const captured = await Transcriptico.captureSharedAudio(url);
        if (captured?.path) await transcribePaths([captured.path], [captured.name]);
        return;
      }
      await consumeSharedAudio();
    } catch (error) {
      setScreen("files");
      setFileStatus(error instanceof Error ? error.message : String(error));
    }
  }

  useEffect(() => {
    const sub = BackHandler.addEventListener("hardwareBackPress", () => {
      if (screen !== "home") {
        setScreen("home");
        return true;
      }
      return false;
    });
    return () => sub.remove();
  }, [screen]);

  const styles = useMemo(() => makeStyles(theme), [theme]);

  if (!config || !view) {
    return (
      <SafeAreaView style={styles.screen}>
        <StatusBar style={theme.dark ? "light" : "dark"} />
        <View style={styles.boot}>
          <Image source={require("./assets/icon.png")} style={styles.bootLogo} />
          <Text style={styles.bootTitle}>transcriptico</Text>
          <Text style={styles.muted}>Preparing on-device models…</Text>
        </View>
      </SafeAreaView>
    );
  }

  const subtitle =
    screen === "home"
      ? view.dictating
        ? view.language
        : preferredLabel(config)
      : screen === "settings"
        ? "Languages, silence stop, and history"
        : screen === "files"
          ? "Transcribe audio files on this device"
          : `${history.length} saved dictation${history.length === 1 ? "" : "s"}`;

  return (
    <SafeAreaView style={styles.screen} edges={["top", "left", "right"]}>
      <StatusBar style={theme.dark ? "light" : "dark"} />
      <AppBar
        theme={theme}
        title={
          screen === "home" ? "transcriptico" : screen === "settings" ? "Settings" : screen === "files" ? "Files" : "History"
        }
        subtitle={subtitle}
        onBack={screen === "home" ? undefined : () => setScreen("home")}
      />

      {screen === "home" && (
        <Home
          theme={theme}
          themeStyles={styles}
          view={view}
          field={field}
          copied={copied}
          menuOpen={menuOpen}
          onField={(text) => {
            setField(text);
            controller.current?.setFieldText(text);
          }}
          onDictate={() => void controller.current?.toggle(false)}
          onDone={() => void controller.current?.finish()}
          onCancel={() => void controller.current?.cancel()}
          onCopy={async () => {
            const text = view.transcript || field;
            if (!text) return;
            await Transcriptico.copyText(text);
            setCopied(true);
            setTimeout(() => setCopied(false), 1200);
          }}
          onLang={(code) => void controller.current?.setLanguage(code)}
          onAny={() => void controller.current?.detectAny()}
          onMenu={() => setMenuOpen((open) => !open)}
        />
      )}

      {screen === "settings" && (
        <SettingsScreen
          theme={theme}
          themeStyles={styles}
          config={config}
          onSaved={async (next) => {
            setConfig(next);
            controller.current?.setConfig(next);
            await Transcriptico.setStartOnBoot(next.start_with_windows);
            await controller.current?.prepare();
          }}
        />
      )}

      {screen === "files" && (
        <FilesScreen
          theme={theme}
          themeStyles={styles}
          name={fileName}
          status={fileStatus}
          transcript={fileTranscript}
          busy={fileBusy}
          copied={copied}
          onPick={async () => {
            try {
              const picked = await Transcriptico.pickAudio();
              if (!picked?.path) return;
              await transcribePaths([picked.path], [picked.name]);
            } catch (error) {
              setFileStatus(error instanceof Error ? error.message : String(error));
            }
          }}
          onCopy={async () => {
            if (!fileTranscript) return;
            await Transcriptico.copyText(fileTranscript);
            setCopied(true);
            setTimeout(() => setCopied(false), 1200);
          }}
        />
      )}

      {screen === "history" && (
        <HistoryScreen
          theme={theme}
          themeStyles={styles}
          entries={history}
          selected={selected}
          onSelect={setSelected}
          onCopy={async () => {
            const entry = history[selected];
            if (entry) await Transcriptico.copyText(entry.text);
          }}
          onInsert={async () => {
            const entry = history[selected];
            if (!entry) return;
            const wrote = await controller.current?.insertHistory(entry.text);
            if (wrote) setScreen("home");
          }}
          onDelete={async () => {
            setHistory(await removeHistory(selected));
            setSelected(0);
          }}
          onClear={async () => {
            setHistory(await clearHistory());
            setSelected(0);
          }}
        />
      )}

      <SafeAreaView edges={["bottom"]} style={{ backgroundColor: theme.nav }}>
        <BottomNav theme={theme} screen={screen} onChange={setScreen} />
      </SafeAreaView>
    </SafeAreaView>
  );
}

function Home(props: {
  theme: Theme;
  themeStyles: ReturnType<typeof makeStyles>;
  view: DictationView;
  field: string;
  copied: boolean;
  menuOpen: boolean;
  onField: (text: string) => void;
  onDictate: () => void;
  onDone: () => void;
  onCancel: () => void;
  onCopy: () => void;
  onLang: (code: string) => void;
  onAny: () => void;
  onMenu: () => void;
}) {
  const { theme, themeStyles: styles, view } = props;
  const shown = view.transcript || (view.dictating ? "Listening…" : "Tap Dictate, then speak.");
  const visibleLangs = view.languages.slice(0, 4);
  const extra = view.languages.slice(4);
  const actionLabel = view.mode === "error" ? "Close" : view.dictating ? "Done" : "Dictate";
  return (
    <KeyboardAvoidingView style={styles.body} behavior={Platform.OS === "ios" ? "padding" : undefined}>
      <StatusChip theme={theme} label={view.status} live={view.dictating} />
      {view.progress != null && (
        <View style={styles.barTrack}>
          <View style={[styles.barFill, { width: `${Math.round(view.progress * 100)}%` }]} />
        </View>
      )}
      <Card theme={theme} style={styles.transcriptCard}>
        <Text style={styles.cardLabel}>Live transcript</Text>
        <ScrollView style={styles.transcriptBox} contentContainerStyle={styles.transcriptPad}>
          <Text style={[styles.transcript, isRtl(shown) && styles.rtl]} selectable>
            {shown}
          </Text>
        </ScrollView>
      </Card>
      {view.mode === "listening" && (
        <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.langChips}>
          {visibleLangs.map((lang) => {
            const on = view.languageCode === lang.code && !view.detectAny;
            return (
              <Pressable
                key={lang.code}
                onPress={() => props.onLang(lang.code)}
                android_ripple={ripple(theme)}
                style={[styles.chip, on && styles.chipOn]}
              >
                <Text style={[styles.chipText, on && styles.chipTextOn]}>{lang.name}</Text>
              </Pressable>
            );
          })}
          <Pressable onPress={props.onAny} android_ripple={ripple(theme)} style={[styles.chip, view.detectAny && styles.chipOn]}>
            <Text style={[styles.chipText, view.detectAny && styles.chipTextOn]}>Any</Text>
          </Pressable>
          {extra.length > 0 && (
            <Pressable onPress={props.onMenu} android_ripple={ripple(theme)} style={styles.chip}>
              <Text style={styles.chipText}>{props.menuOpen ? "Less" : "More"}</Text>
            </Pressable>
          )}
        </ScrollView>
      )}
      {props.menuOpen && extra.length > 0 && (
        <Card theme={theme}>
          <ScrollView style={styles.menu}>
            {extra.map((lang) => (
              <Pressable key={lang.code} onPress={() => props.onLang(lang.code)} android_ripple={ripple(theme)} style={styles.menuRow}>
                <Text style={styles.text}>{lang.name}</Text>
              </Pressable>
            ))}
          </ScrollView>
        </Card>
      )}
      <Card theme={theme} style={styles.fieldCard}>
        <Text style={styles.cardLabel}>Text box</Text>
        <TextInput
          style={[styles.field, isRtl(props.field) && styles.rtl]}
          multiline
          value={props.field}
          onChangeText={props.onField}
          placeholder="Dictation appears here when you start inside transcriptico"
          placeholderTextColor={theme.muted}
        />
      </Card>
      <View style={styles.dictateBar}>
        <View style={styles.sideSlot}>
          {view.dictating ? (
            <TonalButton theme={theme} label="Cancel" icon="close" onPress={props.onCancel} />
          ) : (
            <TonalButton theme={theme} label={props.copied ? "Copied" : "Copy"} icon="content-copy" onPress={props.onCopy} />
          )}
        </View>
        <View style={styles.micWrap}>
          <Pressable
            android_ripple={{ color: "rgba(255,255,255,0.24)", borderless: true }}
            style={[styles.mic, view.dictating && styles.micLive]}
            onPress={view.mode === "error" ? props.onDone : props.onDictate}
          >
            <MaterialIcons name={view.dictating ? "stop" : view.mode === "error" ? "close" : "mic"} size={32} color="#FFFFFF" />
          </Pressable>
          <Text style={styles.micCaption}>{actionLabel}</Text>
        </View>
        <View style={styles.sideSlot}>
          {view.dictating ? (
            <TonalButton theme={theme} label={props.copied ? "Copied" : "Copy"} icon="content-copy" onPress={props.onCopy} />
          ) : (
            <View style={styles.sidePlaceholder} />
          )}
        </View>
      </View>
      <PermissionNotes theme={theme} styles={styles} />
    </KeyboardAvoidingView>
  );
}

function PermissionNotes({ theme, styles }: { theme: Theme; styles: ReturnType<typeof makeStyles> }) {
  const [overlay, setOverlay] = useState(true);
  const [accessibility, setAccessibility] = useState(true);
  const [keyboard, setKeyboard] = useState(true);
  useEffect(() => {
    const refresh = () => {
      void Transcriptico.permissionState().then((state) => {
        setOverlay(state.overlay);
        setAccessibility(state.accessibility);
        setKeyboard(state.keyboard);
      });
    };
    refresh();
    const sub = AppState.addEventListener("change", (state) => {
      if (state === "active") refresh();
    });
    return () => sub.remove();
  }, []);
  if (Platform.OS === "android" && overlay && accessibility) return null;
  if (Platform.OS === "ios" && keyboard) return null;
  if (Platform.OS !== "android" && Platform.OS !== "ios") return null;
  return (
    <Card theme={theme} style={styles.note}>
      <Text style={styles.noteTitle}>Finish setup</Text>
      <Text style={styles.muted}>Allow these so dictation can type into other apps.</Text>
      {Platform.OS === "android" && !overlay && (
        <Pressable style={styles.noteRow} android_ripple={ripple(theme)} onPress={() => void Transcriptico.openOverlaySettings()}>
          <MaterialIcons name="picture-in-picture-alt" size={22} color={theme.accent} />
          <Text style={[styles.text, { flex: 1 }]}>Display over other apps</Text>
          <Text style={styles.link}>Allow</Text>
        </Pressable>
      )}
      {Platform.OS === "android" && !accessibility && (
        <Pressable style={styles.noteRow} android_ripple={ripple(theme)} onPress={() => void Transcriptico.openAccessibilitySettings()}>
          <MaterialIcons name="accessibility" size={22} color={theme.accent} />
          <Text style={[styles.text, { flex: 1 }]}>Type into other apps</Text>
          <Text style={styles.link}>Open</Text>
        </Pressable>
      )}
      {Platform.OS === "ios" && !keyboard && (
        <Pressable style={styles.noteRow} android_ripple={ripple(theme)} onPress={() => void Transcriptico.openKeyboardSettings()}>
          <MaterialIcons name="keyboard" size={22} color={theme.accent} />
          <Text style={[styles.text, { flex: 1 }]}>Add the transcriptico keyboard</Text>
          <Text style={styles.link}>Open</Text>
        </Pressable>
      )}
    </Card>
  );
}

function SettingsScreen(props: {
  theme: Theme;
  themeStyles: ReturnType<typeof makeStyles>;
  config: Config;
  onSaved: (config: Config) => Promise<void>;
}) {
  const styles = props.themeStyles;
  const theme = props.theme;
  const [checked, setChecked] = useState<Record<string, boolean>>(() => {
    const initial: Record<string, boolean> = {};
    for (const lang of LANGUAGES) {
      initial[lang.code] =
        props.config.preferred_languages.includes(lang.code) ||
        (props.config.preferred_languages.length === 0 && packReady(lang.pack));
    }
    return initial;
  });
  const order = useMemo(() => {
    const selected = LANGUAGES.filter((lang) =>
      props.config.preferred_languages.includes(lang.code) ||
      (props.config.preferred_languages.length === 0 && packReady(lang.pack)),
    );
    const rest = LANGUAGES.filter((lang) => !selected.includes(lang));
    return { selected, rest };
  }, [props.config]);
  const [autoStop, setAutoStop] = useState(props.config.auto_stop);
  const [silence, setSilence] = useState(props.config.silence_seconds);
  const [startOnBoot, setStartOnBoot] = useState(props.config.start_with_windows);
  const [follow, setFollow] = useState(props.config.follow_focus);
  const [refocus, setRefocus] = useState(props.config.refocus_target);
  const [saveHistoryFlag, setSaveHistoryFlag] = useState(props.config.save_history);
  const [status, setStatus] = useState("Save to keep these languages, silence timeout, and history.");

  const selectedCodes = LANGUAGES.filter((lang) => checked[lang.code]).map((lang) => lang.code);

  async function save() {
    if (selectedCodes.length === 0) {
      setStatus("Check at least one language.");
      return;
    }
    const next = await saveConfig({
      ...props.config,
      preferred_languages: selectedCodes,
      auto_stop: autoStop,
      silence_seconds: silence,
      start_with_windows: startOnBoot,
      follow_focus: follow,
      refocus_target: refocus,
      save_history: saveHistoryFlag,
    });
    const missing = packsForLangs(next.preferred_languages).filter((pack) => !packReady(pack));
    if (missing.length === 0) {
      setStatus(
        `Saved. Detecting among ${preferredLabel(next)}. Silence wait: ${Math.round(next.silence_seconds)}s.${
          next.follow_focus ? " New speech follows each text box." : ""
        }`,
      );
    } else {
      setStatus(`Saved. Downloading ${missing.length} new language pack${missing.length === 1 ? "" : "s"}…`);
    }
    await props.onSaved(next);
  }

  return (
    <View style={styles.body}>
      <ScrollView style={styles.settingsScroll} contentContainerStyle={styles.settingsPad}>
        <Text style={styles.section}>Languages</Text>
        <Card theme={theme}>
          {order.selected.map((lang) => (
            <LangRow
              key={lang.code}
              lang={lang}
              checked={!!checked[lang.code]}
              theme={theme}
              styles={styles}
              onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))}
            />
          ))}
          {order.selected.length > 0 && order.rest.length > 0 && <View style={styles.divider} />}
          {order.rest.map((lang) => (
            <LangRow
              key={lang.code}
              lang={lang}
              checked={!!checked[lang.code]}
              theme={theme}
              styles={styles}
              onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))}
            />
          ))}
        </Card>
        <Text style={styles.section}>Dictation</Text>
        <Card theme={theme} style={styles.settingsCard}>
          <Row label="Stop automatically after silence" value={autoStop} onValue={setAutoStop} styles={styles} theme={theme} />
          <View style={styles.sliderBlock}>
            <View style={styles.sliderHead}>
              <Text style={styles.text}>Silence wait</Text>
              <Text style={styles.muted}>{Math.round(silence)}s</Text>
            </View>
            <Slider theme={theme} value={silence} min={1} max={60} onChange={setSilence} />
          </View>
          <Row
            label={Platform.OS === "ios" ? "Start at login" : "Start with the phone"}
            value={startOnBoot}
            onValue={setStartOnBoot}
            styles={styles}
            theme={theme}
          />
          <Row label="Type only new speech into each text box I tap" value={follow} onValue={setFollow} styles={styles} theme={theme} />
          <Row
            label="Return to the original text box when typing"
            value={refocus && !follow}
            onValue={(value) => {
              if (!follow) setRefocus(value);
            }}
            styles={styles}
            theme={theme}
          />
          <Row label="Save dictation history" value={saveHistoryFlag} onValue={setSaveHistoryFlag} styles={styles} theme={theme} />
        </Card>
        <Text style={styles.section}>Language packs</Text>
        <Card theme={theme} style={styles.settingsCard}>
          <Text style={styles.muted}>{status}</Text>
          <TonalButton
            theme={theme}
            label="Download checked"
            icon="download"
            onPress={() =>
              void downloadPacks(
                packsForLangs(selectedCodes),
                (progress) => setStatus(`Downloading ${progress.label}`),
                setStatus,
              )
            }
          />
          <TonalButton
            theme={theme}
            label="Download all language packs"
            icon="cloud-download"
            onPress={() => void downloadAll((progress) => setStatus(`Downloading ${progress.label}`), setStatus)}
          />
        </Card>
      </ScrollView>
      <View style={styles.footer}>
        <FilledButton theme={theme} label="Save" onPress={() => void save()} />
      </View>
    </View>
  );
}

function LangRow(props: {
  lang: { code: string; name: string; pack: string };
  checked: boolean;
  theme: Theme;
  styles: ReturnType<typeof makeStyles>;
  onToggle: () => void;
}) {
  const ready = packReady(props.lang.pack);
  return (
    <Pressable onPress={props.onToggle} android_ripple={ripple(props.theme)} style={props.styles.langItem}>
      <CheckBox theme={props.theme} checked={props.checked} />
      <View style={props.styles.langMeta}>
        <Text style={props.styles.text}>{props.lang.name}</Text>
        <Text style={props.styles.muted}>{props.lang.code}</Text>
      </View>
      <View style={[props.styles.readyChip, { backgroundColor: ready ? props.theme.accentContainer : props.theme.surfaceVariant }]}>
        <Text style={[props.styles.readyText, { color: ready ? props.theme.onAccentContainer : props.theme.muted }]}>
          {ready ? "Ready" : "Download"}
        </Text>
      </View>
    </Pressable>
  );
}

function Row(props: {
  label: string;
  value: boolean;
  onValue: (value: boolean) => void;
  styles: ReturnType<typeof makeStyles>;
  theme: Theme;
}) {
  return (
    <View style={props.styles.switchRow}>
      <Text style={[props.styles.text, { flex: 1 }]}>{props.label}</Text>
      <Switch
        value={props.value}
        onValueChange={props.onValue}
        trackColor={{ false: props.theme.border, true: props.theme.accentContainer }}
        thumbColor={props.value ? props.theme.accent : props.theme.surface}
      />
    </View>
  );
}

function HistoryScreen(props: {
  theme: Theme;
  themeStyles: ReturnType<typeof makeStyles>;
  entries: HistoryEntry[];
  selected: number;
  onSelect: (index: number) => void;
  onCopy: () => void;
  onInsert: () => void;
  onDelete: () => void;
  onClear: () => void;
}) {
  const styles = props.themeStyles;
  const current = props.entries[props.selected];
  if (props.entries.length === 0) {
    return (
      <View style={styles.empty}>
        <MaterialIcons name="history" size={48} color={props.theme.muted} />
        <Text style={styles.emptyTitle}>No saved dictations</Text>
        <Text style={styles.muted}>Turn on Save dictation history in Settings to keep transcripts here.</Text>
      </View>
    );
  }
  return (
    <View style={styles.body}>
      <ScrollView style={styles.historyList} contentContainerStyle={styles.historyPad}>
        {props.entries.map((entry, index) => (
          <Pressable
            key={`${entry.when}-${index}`}
            onPress={() => props.onSelect(index)}
            android_ripple={ripple(props.theme)}
            style={[styles.historyItem, props.selected === index && styles.historyItemOn]}
          >
            <Text style={styles.muted}>{entry.when}</Text>
            <Text style={styles.text} numberOfLines={2}>
              {entry.text}
            </Text>
          </Pressable>
        ))}
      </ScrollView>
      <Card theme={props.theme} style={styles.transcriptCard}>
        <Text style={styles.cardLabel}>Selected dictation</Text>
        <ScrollView style={styles.transcriptBox} contentContainerStyle={styles.transcriptPad}>
          <Text style={[styles.transcript, current && isRtl(current.text) && styles.rtl]} selectable>
            {current?.text ?? "Select a dictation to read it."}
          </Text>
        </ScrollView>
      </Card>
      <View style={styles.historyActions}>
        <TonalButton theme={props.theme} label="Copy" icon="content-copy" onPress={props.onCopy} />
        <TonalButton theme={props.theme} label="Insert" icon="input" onPress={props.onInsert} />
        <TonalButton theme={props.theme} label="Delete" icon="delete-outline" onPress={props.onDelete} />
        <TonalButton theme={props.theme} label="Clear" icon="delete-sweep" onPress={props.onClear} />
      </View>
    </View>
  );
}

function FilesScreen(props: {
  theme: Theme;
  themeStyles: ReturnType<typeof makeStyles>;
  name: string;
  status: string;
  transcript: string;
  busy: boolean;
  copied: boolean;
  onPick: () => void;
  onCopy: () => void;
}) {
  const styles = props.themeStyles;
  return (
    <View style={styles.body}>
      <Card theme={props.theme} style={styles.note}>
        <Text style={styles.noteTitle}>Transcribe an audio file</Text>
        <Text style={styles.muted}>
          WAV, MP3, M4A, AAC, OGG, OPUS, FLAC, AMR, 3GP, WebM, and other audio files the phone can open.
        </Text>
        <FilledButton theme={props.theme} label={props.busy ? "Transcribing…" : "Choose audio file"} onPress={props.onPick} disabled={props.busy} />
        {props.name ? <Text style={styles.text}>{props.name}</Text> : null}
        <Text style={styles.muted}>{props.status}</Text>
      </Card>
      <Card theme={props.theme} style={styles.transcriptCard}>
        <Text style={styles.cardLabel}>File transcript</Text>
        <ScrollView style={styles.transcriptBox} contentContainerStyle={styles.transcriptPad}>
          <Text style={[styles.transcript, props.transcript && isRtl(props.transcript) && styles.rtl]} selectable>
            {props.transcript || "The transcript will appear here."}
          </Text>
        </ScrollView>
      </Card>
      <TonalButton
        theme={props.theme}
        label={props.copied ? "Copied" : "Copy"}
        icon="content-copy"
        onPress={props.onCopy}
      />
    </View>
  );
}

function makeStyles(theme: Theme) {
  return StyleSheet.create({
    screen: { flex: 1, backgroundColor: theme.bg },
    boot: { flex: 1, alignItems: "center", justifyContent: "center", gap: 12, paddingHorizontal: 24 },
    bootLogo: { width: 88, height: 88, borderRadius: 24 },
    bootTitle: { color: theme.text, fontSize: 28, fontWeight: "600" },
    body: { flex: 1, paddingHorizontal: 16, paddingBottom: 8, gap: 12 },
    text: { color: theme.text, fontSize: 16 },
    muted: { color: theme.muted, fontSize: 13, lineHeight: 18 },
    link: { color: theme.accent, fontSize: 14, fontWeight: "700" },
    cardLabel: {
      color: theme.muted,
      fontSize: 12,
      fontWeight: "700",
      letterSpacing: 0.4,
      textTransform: "uppercase",
      paddingHorizontal: 16,
      paddingTop: 12,
    },
    transcriptCard: { flex: 1, minHeight: 120 },
    transcriptBox: { flex: 1 },
    transcriptPad: { paddingHorizontal: 16, paddingVertical: 12 },
    transcript: { color: theme.text, fontSize: 20, lineHeight: 28 },
    rtl: { textAlign: "right", writingDirection: "rtl" },
    fieldCard: { minHeight: 112 },
    field: {
      minHeight: 72,
      paddingHorizontal: 16,
      paddingBottom: 14,
      paddingTop: 8,
      color: theme.text,
      textAlignVertical: "top",
      fontSize: 16,
    },
    dictateBar: {
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
      paddingBottom: 4,
    },
    sideSlot: { flex: 1, alignItems: "center" },
    sidePlaceholder: { minHeight: 44 },
    micWrap: { alignItems: "center", gap: 6 },
    mic: {
      width: 72,
      height: 72,
      borderRadius: 36,
      backgroundColor: theme.accent,
      alignItems: "center",
      justifyContent: "center",
      elevation: 4,
    },
    micLive: { backgroundColor: theme.mic },
    micCaption: { color: theme.text, fontSize: 13, fontWeight: "700" },
    langChips: { gap: 8, paddingVertical: 2 },
    chip: {
      borderRadius: 18,
      paddingHorizontal: 14,
      paddingVertical: 8,
      backgroundColor: theme.surfaceVariant,
    },
    chipOn: { backgroundColor: theme.accent },
    chipText: { color: theme.text, fontSize: 14, fontWeight: "600" },
    chipTextOn: { color: theme.accentText },
    menu: { maxHeight: 160 },
    menuRow: { paddingHorizontal: 16, paddingVertical: 14 },
    divider: { height: StyleSheet.hairlineWidth, backgroundColor: theme.border, marginHorizontal: 16 },
    switchRow: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 56, paddingHorizontal: 16 },
    barTrack: { height: 6, backgroundColor: theme.surfaceVariant, borderRadius: 3, overflow: "hidden" },
    barFill: { height: 6, backgroundColor: theme.accent },
    note: { padding: 16, gap: 10 },
    noteTitle: { color: theme.text, fontSize: 16, fontWeight: "700" },
    noteRow: {
      minHeight: 48,
      borderRadius: 12,
      paddingHorizontal: 4,
      flexDirection: "row",
      alignItems: "center",
      gap: 12,
    },
    settingsScroll: { flex: 1 },
    settingsPad: { paddingBottom: 16, gap: 10 },
    settingsCard: { paddingVertical: 8, gap: 8 },
    section: { color: theme.accent, fontSize: 13, fontWeight: "700", letterSpacing: 0.6, textTransform: "uppercase", marginTop: 6 },
    langItem: {
      minHeight: 56,
      flexDirection: "row",
      alignItems: "center",
      gap: 12,
      paddingHorizontal: 16,
      paddingVertical: 8,
    },
    langMeta: { flex: 1 },
    readyChip: { borderRadius: 12, paddingHorizontal: 8, paddingVertical: 4 },
    readyText: { fontSize: 12, fontWeight: "700" },
    sliderBlock: { paddingHorizontal: 16, paddingBottom: 8, gap: 4 },
    sliderHead: { flexDirection: "row", justifyContent: "space-between", alignItems: "center" },
    footer: { paddingVertical: 10 },
    historyList: { maxHeight: 220 },
    historyPad: { gap: 6, paddingBottom: 4 },
    historyItem: {
      paddingVertical: 12,
      paddingHorizontal: 14,
      borderRadius: 16,
      gap: 4,
      backgroundColor: theme.surface,
      borderWidth: StyleSheet.hairlineWidth,
      borderColor: theme.border,
    },
    historyItemOn: { backgroundColor: theme.accentContainer, borderColor: theme.accentContainer },
    historyActions: { flexDirection: "row", flexWrap: "wrap", gap: 8, paddingBottom: 4 },
    empty: { flex: 1, alignItems: "center", justifyContent: "center", paddingHorizontal: 32, gap: 10 },
    emptyTitle: { color: theme.text, fontSize: 20, fontWeight: "600" },
  });
}
