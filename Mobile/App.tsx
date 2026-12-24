import { StatusBar } from "expo-status-bar";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AppState,
  BackHandler,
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
import { isRtl, themeFor } from "./src/theme";

type Screen = "home" | "settings" | "history";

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
  const controller = useRef<DictationController | null>(null);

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
    });
    return () => {
      alive = false;
      sub.remove();
      appState.remove();
    };
  }, []);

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
        <View style={styles.boot}>
          <View style={styles.bootMark}>
            <Text style={styles.bootMarkText}>t</Text>
          </View>
          <Text style={styles.title}>transcriptico</Text>
          <Text style={styles.muted}>Preparing models…</Text>
        </View>
      </SafeAreaView>
    );
  }

  return (
    <SafeAreaView style={styles.screen}>
      <StatusBar style={theme.dark ? "light" : "dark"} />
      <View style={styles.header}>
        {screen === "home" ? (
          <Text style={styles.title}>transcriptico</Text>
        ) : (
          <Pressable onPress={() => setScreen("home")} hitSlop={12} style={styles.back}>
            <Text style={styles.link}>Back</Text>
          </Pressable>
        )}
        <Text style={styles.headerTitle}>{screen === "home" ? "" : screen === "settings" ? "Settings" : "History"}</Text>
        {screen === "home" ? (
          <View style={styles.headerButtons}>
            <Pressable onPress={() => setScreen("settings")} hitSlop={10} style={styles.headerChip}>
              <Text style={styles.link}>Settings</Text>
            </Pressable>
            <Pressable onPress={() => setScreen("history")} hitSlop={10} style={styles.headerChip}>
              <Text style={styles.link}>History</Text>
            </Pressable>
          </View>
        ) : (
          <View style={styles.headerSpacer} />
        )}
      </View>

      {screen === "home" && (
        <Home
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
          themeStyles={styles}
          config={config}
          onClose={() => setScreen("home")}
          onSaved={async (next) => {
            setConfig(next);
            controller.current?.setConfig(next);
            await Transcriptico.setStartOnBoot(next.start_with_windows);
            await controller.current?.prepare();
          }}
        />
      )}

      {screen === "history" && (
        <HistoryScreen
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
          onClose={() => setScreen("home")}
        />
      )}
    </SafeAreaView>
  );
}

function Home(props: {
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
  const { themeStyles: styles, view } = props;
  const shown = view.transcript || (view.dictating ? "Listening…" : "Tap the mic, then speak.");
  const visibleLangs = view.languages.slice(0, 4);
  const extra = view.languages.slice(4);
  return (
    <KeyboardAvoidingView style={styles.body} behavior={Platform.OS === "ios" ? "padding" : undefined}>
      <View style={styles.statusRow}>
        <View style={[styles.dot, view.dictating && styles.dotLive]} />
        <Text style={styles.status}>{view.status}</Text>
      </View>
      {view.progress != null && (
        <View style={styles.barTrack}>
          <View style={[styles.barFill, { width: `${Math.round(view.progress * 100)}%` }]} />
        </View>
      )}
      <ScrollView style={styles.transcriptBox} contentContainerStyle={styles.transcriptPad}>
        <Text style={[styles.transcript, isRtl(shown) && styles.rtl]} selectable>
          {shown}
        </Text>
      </ScrollView>
      {view.mode === "listening" && (
        <ScrollView horizontal showsHorizontalScrollIndicator={false} contentContainerStyle={styles.langChips}>
          {visibleLangs.map((lang) => (
            <Pressable
              key={lang.code}
              onPress={() => props.onLang(lang.code)}
              style={[styles.chip, view.languageCode === lang.code && !view.detectAny && styles.chipOn]}
            >
              <Text style={[styles.chipText, view.languageCode === lang.code && !view.detectAny && styles.chipTextOn]}>
                {lang.name}
              </Text>
            </Pressable>
          ))}
          <Pressable onPress={props.onAny} style={[styles.chip, view.detectAny && styles.chipOn]}>
            <Text style={[styles.chipText, view.detectAny && styles.chipTextOn]}>Any</Text>
          </Pressable>
          {extra.length > 0 && (
            <Pressable onPress={props.onMenu} style={styles.chip}>
              <Text style={styles.chipText}>More</Text>
            </Pressable>
          )}
        </ScrollView>
      )}
      {props.menuOpen && (
        <ScrollView style={styles.menu}>
          {extra.map((lang) => (
            <Pressable key={lang.code} onPress={() => props.onLang(lang.code)} style={styles.menuRow}>
              <Text style={styles.text}>{lang.name}</Text>
            </Pressable>
          ))}
        </ScrollView>
      )}
      <TextInput
        style={[styles.field, isRtl(props.field) && styles.rtl]}
        multiline
        value={props.field}
        onChangeText={props.onField}
        placeholder="Text box"
        placeholderTextColor="#888"
      />
      <View style={styles.dictateBar}>
        {view.dictating ? (
          <Pressable style={styles.sideAction} onPress={props.onCancel}>
            <Text style={styles.text}>Cancel</Text>
          </Pressable>
        ) : (
          <Pressable style={styles.sideAction} onPress={props.onCopy}>
            <Text style={styles.text}>{props.copied ? "Copied" : "Copy"}</Text>
          </Pressable>
        )}
        <Pressable
          style={[styles.mic, view.dictating && styles.micLive]}
          onPress={view.mode === "error" ? props.onDone : props.onDictate}
        >
          <Text style={styles.micText}>{view.mode === "error" ? "Close" : view.dictating ? "Done" : "Dictate"}</Text>
        </Pressable>
        {view.dictating ? (
          <Pressable style={styles.sideAction} onPress={props.onCopy}>
            <Text style={styles.text}>{props.copied ? "Copied" : "Copy"}</Text>
          </Pressable>
        ) : (
          <View style={styles.sideAction} />
        )}
      </View>
      <PermissionNotes styles={styles} />
    </KeyboardAvoidingView>
  );
}

function PermissionNotes({ styles }: { styles: ReturnType<typeof makeStyles> }) {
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
    <View style={styles.note}>
      <Text style={styles.noteTitle}>Use transcriptico in other apps</Text>
      {Platform.OS === "android" && !overlay && (
        <Pressable style={styles.noteRow} onPress={() => void Transcriptico.openOverlaySettings()}>
          <Text style={styles.text}>Allow the floating mic button</Text>
          <Text style={styles.link}>Allow</Text>
        </Pressable>
      )}
      {Platform.OS === "android" && !accessibility && (
        <Pressable style={styles.noteRow} onPress={() => void Transcriptico.openAccessibilitySettings()}>
          <Text style={styles.text}>Turn on typing into other apps</Text>
          <Text style={styles.link}>Open</Text>
        </Pressable>
      )}
      {Platform.OS === "ios" && !keyboard && (
        <Pressable style={styles.noteRow} onPress={() => void Transcriptico.openKeyboardSettings()}>
          <Text style={styles.text}>Add the transcriptico keyboard</Text>
          <Text style={styles.link}>Open</Text>
        </Pressable>
      )}
    </View>
  );
}

function SettingsScreen(props: {
  themeStyles: ReturnType<typeof makeStyles>;
  config: Config;
  onClose: () => void;
  onSaved: (config: Config) => Promise<void>;
}) {
  const styles = props.themeStyles;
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
        {order.selected.map((lang) => (
          <LangRow key={lang.code} lang={lang} checked={!!checked[lang.code]} styles={styles} onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))} />
        ))}
        {order.selected.length > 0 && order.rest.length > 0 && <View style={styles.divider} />}
        {order.rest.map((lang) => (
          <LangRow key={lang.code} lang={lang} checked={!!checked[lang.code]} styles={styles} onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))} />
        ))}
        <Text style={styles.section}>Dictation</Text>
        <Row label="Stop automatically after silence" value={autoStop} onValue={setAutoStop} styles={styles} />
        <View style={styles.stepper}>
          <Text style={styles.muted}>Silence wait</Text>
          <View style={styles.stepperControls}>
            <Pressable style={styles.stepBtn} onPress={() => setSilence((n) => Math.max(1, n - 1))}>
              <Text style={styles.text}>−</Text>
            </Pressable>
            <Text style={styles.stepValue}>{Math.round(silence)}s</Text>
            <Pressable style={styles.stepBtn} onPress={() => setSilence((n) => Math.min(60, n + 1))}>
              <Text style={styles.text}>+</Text>
            </Pressable>
          </View>
        </View>
        <Row
          label={Platform.OS === "ios" ? "Start at login" : "Start with the phone"}
          value={startOnBoot}
          onValue={setStartOnBoot}
          styles={styles}
        />
        <Row label="Type only new speech into each text box I tap" value={follow} onValue={setFollow} styles={styles} />
        <Row
          label="Return to the original text box when typing"
          value={refocus && !follow}
          onValue={(value) => {
            if (!follow) setRefocus(value);
          }}
          styles={styles}
        />
        <Row label="Save dictation history" value={saveHistoryFlag} onValue={setSaveHistoryFlag} styles={styles} />
        <Text style={styles.muted}>{status}</Text>
        <Pressable
          style={styles.secondary}
          onPress={() =>
            void downloadPacks(
              packsForLangs(selectedCodes),
              (progress) => setStatus(`Downloading ${progress.label}`),
              setStatus,
            )
          }
        >
          <Text style={styles.text}>Download checked</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={() => void downloadAll((progress) => setStatus(`Downloading ${progress.label}`), setStatus)}>
          <Text style={styles.text}>Download all language packs</Text>
        </Pressable>
      </ScrollView>
      <View style={styles.footer}>
        <Pressable style={styles.primary} onPress={() => void save()}>
          <Text style={styles.primaryText}>Save</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={props.onClose}>
          <Text style={styles.text}>Close</Text>
        </Pressable>
      </View>
    </View>
  );
}

function LangRow(props: {
  lang: { code: string; name: string; pack: string };
  checked: boolean;
  styles: ReturnType<typeof makeStyles>;
  onToggle: () => void;
}) {
  return (
    <Pressable onPress={props.onToggle} style={props.styles.langItem}>
      <View style={[props.styles.box, props.checked && props.styles.boxOn]} />
      <View style={props.styles.langMeta}>
        <Text style={props.styles.text}>{props.lang.name}</Text>
        <Text style={props.styles.muted}>{props.lang.code}</Text>
      </View>
      <Text style={props.styles.muted}>{packReady(props.lang.pack) ? "Ready" : "Download"}</Text>
    </Pressable>
  );
}

function Row(props: {
  label: string;
  value: boolean;
  onValue: (value: boolean) => void;
  styles: ReturnType<typeof makeStyles>;
}) {
  return (
    <View style={props.styles.switchRow}>
      <Text style={[props.styles.text, { flex: 1 }]}>{props.label}</Text>
      <Switch value={props.value} onValueChange={props.onValue} />
    </View>
  );
}

function HistoryScreen(props: {
  themeStyles: ReturnType<typeof makeStyles>;
  entries: HistoryEntry[];
  selected: number;
  onSelect: (index: number) => void;
  onCopy: () => void;
  onInsert: () => void;
  onDelete: () => void;
  onClear: () => void;
  onClose: () => void;
}) {
  const styles = props.themeStyles;
  const current = props.entries[props.selected];
  return (
    <View style={styles.body}>
      <ScrollView style={styles.historyList}>
        {props.entries.length === 0 && <Text style={styles.muted}>No saved dictations.</Text>}
        {props.entries.map((entry, index) => (
          <Pressable
            key={`${entry.when}-${index}`}
            onPress={() => props.onSelect(index)}
            style={[styles.historyItem, props.selected === index && styles.historyItemOn]}
          >
            <Text style={styles.muted}>{entry.when}</Text>
            <Text style={styles.text} numberOfLines={2}>
              {entry.text}
            </Text>
          </Pressable>
        ))}
      </ScrollView>
      <ScrollView style={styles.transcriptBox} contentContainerStyle={styles.transcriptPad}>
        <Text style={[styles.transcript, current && isRtl(current.text) && styles.rtl]} selectable>
          {current?.text ?? "Select a dictation to read it."}
        </Text>
      </ScrollView>
      <View style={styles.footer}>
        <Pressable style={styles.secondary} onPress={props.onCopy}>
          <Text style={styles.text}>Copy</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={props.onInsert}>
          <Text style={styles.text}>Insert</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={props.onDelete}>
          <Text style={styles.text}>Delete</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={props.onClear}>
          <Text style={styles.text}>Clear</Text>
        </Pressable>
      </View>
    </View>
  );
}

function makeStyles(theme: ReturnType<typeof themeFor>) {
  return StyleSheet.create({
    screen: { flex: 1, backgroundColor: theme.bg },
    boot: { flex: 1, alignItems: "center", justifyContent: "center", gap: 10 },
    bootMark: {
      width: 64,
      height: 64,
      borderRadius: 32,
      backgroundColor: theme.accent,
      alignItems: "center",
      justifyContent: "center",
    },
    bootMarkText: { color: theme.accentText, fontSize: 28, fontWeight: "700" },
    header: {
      paddingHorizontal: 16,
      paddingVertical: 10,
      flexDirection: "row",
      justifyContent: "space-between",
      alignItems: "center",
    },
    headerButtons: { flexDirection: "row", gap: 8 },
    headerChip: { paddingHorizontal: 10, paddingVertical: 8 },
    headerTitle: { color: theme.text, fontSize: 18, fontWeight: "700" },
    headerSpacer: { width: 48 },
    back: { minWidth: 48, paddingVertical: 8 },
    title: { color: theme.text, fontSize: 24, fontWeight: "700" },
    body: { flex: 1, paddingHorizontal: 16, gap: 12 },
    statusRow: { flexDirection: "row", alignItems: "center", gap: 8 },
    dot: { width: 8, height: 8, borderRadius: 4, backgroundColor: theme.border },
    dotLive: { backgroundColor: theme.mic },
    status: { color: theme.muted, fontSize: 14, flex: 1 },
    text: { color: theme.text, fontSize: 16 },
    muted: { color: theme.muted, fontSize: 13 },
    link: { color: theme.accent, fontSize: 16, fontWeight: "600" },
    transcriptBox: {
      flex: 1,
      minHeight: 96,
      borderRadius: 18,
      backgroundColor: theme.bgElev,
    },
    transcriptPad: { padding: 14 },
    transcript: { color: theme.text, fontSize: 20, lineHeight: 28 },
    rtl: { textAlign: "right", writingDirection: "rtl" },
    field: {
      minHeight: 110,
      borderRadius: 18,
      padding: 14,
      color: theme.text,
      backgroundColor: theme.bgElev,
      textAlignVertical: "top",
      fontSize: 16,
    },
    dictateBar: {
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
      paddingBottom: 4,
    },
    sideAction: { minWidth: 72, minHeight: 44, alignItems: "center", justifyContent: "center" },
    mic: {
      width: 88,
      height: 88,
      borderRadius: 44,
      backgroundColor: theme.accent,
      alignItems: "center",
      justifyContent: "center",
    },
    micLive: { backgroundColor: theme.mic },
    micText: { color: "#ffffff", fontWeight: "700", fontSize: 15 },
    langChips: { gap: 8, paddingVertical: 2 },
    chip: {
      borderRadius: 18,
      paddingHorizontal: 12,
      paddingVertical: 8,
      backgroundColor: theme.bgElev,
    },
    chipOn: { backgroundColor: theme.accent },
    chipText: { color: theme.text, fontSize: 14 },
    chipTextOn: { color: theme.accentText, fontWeight: "700" },
    menu: { maxHeight: 160, borderRadius: 14, backgroundColor: theme.bgElev },
    menuRow: { paddingHorizontal: 14, paddingVertical: 12 },
    divider: { height: 1, backgroundColor: theme.border, marginVertical: 8 },
    box: { width: 22, height: 22, borderWidth: 2, borderColor: theme.text, borderRadius: 6 },
    boxOn: { backgroundColor: theme.accent, borderColor: theme.accent },
    switchRow: { flexDirection: "row", alignItems: "center", gap: 12, minHeight: 48 },
    barTrack: { height: 8, backgroundColor: theme.border, borderRadius: 4, overflow: "hidden" },
    barFill: { height: 8, backgroundColor: theme.accent },
    note: { gap: 8, paddingBottom: 12 },
    noteTitle: { color: theme.text, fontSize: 15, fontWeight: "700" },
    noteRow: {
      minHeight: 48,
      borderRadius: 14,
      paddingHorizontal: 14,
      backgroundColor: theme.bgElev,
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
      gap: 12,
    },
    settingsScroll: { flex: 1 },
    settingsPad: { paddingBottom: 16, gap: 8 },
    section: { color: theme.text, fontSize: 18, fontWeight: "700", marginTop: 8 },
    langItem: {
      minHeight: 52,
      flexDirection: "row",
      alignItems: "center",
      gap: 12,
      paddingVertical: 8,
    },
    langMeta: { flex: 1 },
    stepper: {
      minHeight: 48,
      flexDirection: "row",
      alignItems: "center",
      justifyContent: "space-between",
    },
    stepperControls: { flexDirection: "row", alignItems: "center", gap: 10 },
    stepBtn: {
      width: 44,
      height: 44,
      borderRadius: 22,
      alignItems: "center",
      justifyContent: "center",
      backgroundColor: theme.bgElev,
    },
    stepValue: { color: theme.text, fontSize: 16, minWidth: 36, textAlign: "center" },
    footer: { flexDirection: "row", flexWrap: "wrap", gap: 8, paddingVertical: 10 },
    primary: {
      backgroundColor: theme.accent,
      paddingHorizontal: 18,
      minHeight: 48,
      borderRadius: 14,
      alignItems: "center",
      justifyContent: "center",
    },
    primaryText: { color: theme.accentText, fontWeight: "700", fontSize: 16 },
    secondary: {
      minHeight: 48,
      paddingHorizontal: 14,
      borderRadius: 14,
      backgroundColor: theme.bgElev,
      alignItems: "center",
      justifyContent: "center",
    },
    historyList: { maxHeight: 220 },
    historyItem: { paddingVertical: 12, paddingHorizontal: 12, borderRadius: 14, gap: 4 },
    historyItemOn: { backgroundColor: theme.bgElev },
  });
}
