import { StatusBar } from "expo-status-bar";
import { useEffect, useMemo, useRef, useState } from "react";
import {
  AppState,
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

  const styles = useMemo(() => makeStyles(theme), [theme]);

  if (!config || !view) {
    return (
      <SafeAreaView style={styles.screen}>
        <Text style={styles.title}>transcriptico</Text>
        <Text style={styles.muted}>Preparing models…</Text>
      </SafeAreaView>
    );
  }

  return (
    <SafeAreaView style={styles.screen}>
      <StatusBar style={theme.dark ? "light" : "dark"} />
      <View style={styles.header}>
        <Text style={styles.title}>transcriptico</Text>
        <View style={styles.headerButtons}>
          <Pressable onPress={() => setScreen("settings")}>
            <Text style={styles.link}>Settings</Text>
          </Pressable>
          <Pressable onPress={() => setScreen("history")}>
            <Text style={styles.link}>History</Text>
          </Pressable>
        </View>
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
          onSettings={() => setScreen("settings")}
          onHistory={() => setScreen("history")}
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
  onSettings: () => void;
  onHistory: () => void;
}) {
  const { themeStyles: styles, view } = props;
  const shown = view.transcript || (view.dictating ? "Listening…" : "Tap Dictate, then speak.");
  const visibleLangs = view.languages.slice(0, 4);
  const extra = view.languages.slice(4);
  return (
    <View style={styles.body}>
      <Text style={styles.status}>{view.status}</Text>
      {view.progress != null && (
        <View style={styles.barTrack}>
          <View style={[styles.barFill, { width: `${Math.round(view.progress * 100)}%` }]} />
        </View>
      )}
      <ScrollView style={styles.transcriptBox}>
        <Text style={[styles.transcript, isRtl(shown) && styles.rtl]} selectable>
          {shown}
        </Text>
      </ScrollView>
      {view.mode === "listening" && (
        <View style={styles.langRow}>
          {visibleLangs.map((lang) => (
            <Pressable
              key={lang.code}
              onPress={() => props.onLang(lang.code)}
              style={[styles.chip, view.languageCode === lang.code && !view.detectAny && styles.chipOn]}
            >
              <Text style={styles.chipText}>{lang.name}</Text>
            </Pressable>
          ))}
          <Pressable onPress={props.onAny} style={[styles.chip, view.detectAny && styles.chipOn]}>
            <Text style={styles.chipText}>Any</Text>
          </Pressable>
          {extra.length > 0 && (
            <Pressable onPress={props.onMenu} style={styles.chip}>
              <Text style={styles.chipText}>More</Text>
            </Pressable>
          )}
        </View>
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
      <View style={styles.actions}>
        <Pressable style={styles.primary} onPress={props.onDictate}>
          <Text style={styles.primaryText}>{view.dictating ? "Done" : "Dictate"}</Text>
        </Pressable>
        {view.dictating && (
          <Pressable style={styles.secondary} onPress={props.onCancel}>
            <Text style={styles.text}>Cancel</Text>
          </Pressable>
        )}
        <Pressable style={styles.secondary} onPress={props.onCopy}>
          <Text style={styles.text}>{props.copied ? "Copied" : "Copy"}</Text>
        </Pressable>
      </View>
      {view.mode === "error" && (
        <Pressable style={styles.secondary} onPress={props.onDone}>
          <Text style={styles.text}>Close</Text>
        </Pressable>
      )}
      <PermissionNotes styles={styles} />
    </View>
  );
}

function PermissionNotes({ styles }: { styles: ReturnType<typeof makeStyles> }) {
  const [note, setNote] = useState("");
  useEffect(() => {
    const refresh = () => {
      void Transcriptico.permissionState().then((state) => {
        if (Platform.OS === "android" && !state.overlay && !state.accessibility) {
          setNote("To dictate into another app, allow display over other apps and turn on the transcriptico accessibility service.");
        } else if (Platform.OS === "android" && !state.overlay) {
          setNote("To dictate into another app, allow display over other apps.");
        } else if (Platform.OS === "android" && !state.accessibility) {
          setNote("To dictate into another app, turn on the transcriptico accessibility service.");
        } else if (Platform.OS === "ios" && !state.keyboard) {
          setNote("To dictate into another app, add the transcriptico keyboard and allow Full Access.");
        } else {
          setNote("");
        }
      });
    };
    refresh();
    const sub = AppState.addEventListener("change", (state) => {
      if (state === "active") refresh();
    });
    return () => sub.remove();
  }, []);
  if (!note) return null;
  return (
    <View style={styles.note}>
      <Text style={styles.muted}>{note}</Text>
      {Platform.OS === "android" && (
        <View style={styles.actions}>
          <Pressable onPress={() => void Transcriptico.openOverlaySettings()}>
            <Text style={styles.link}>Overlay</Text>
          </Pressable>
          <Pressable onPress={() => void Transcriptico.openAccessibilitySettings()}>
            <Text style={styles.link}>Accessibility</Text>
          </Pressable>
        </View>
      )}
      {Platform.OS === "ios" && (
        <Pressable onPress={() => void Transcriptico.openKeyboardSettings()}>
          <Text style={styles.link}>Keyboard settings</Text>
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
      <ScrollView style={styles.langList}>
        {order.selected.map((lang) => (
          <LangRow key={lang.code} lang={lang} checked={!!checked[lang.code]} styles={styles} onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))} />
        ))}
        {order.selected.length > 0 && order.rest.length > 0 && <View style={styles.divider} />}
        {order.rest.map((lang) => (
          <LangRow key={lang.code} lang={lang} checked={!!checked[lang.code]} styles={styles} onToggle={() => setChecked((prev) => ({ ...prev, [lang.code]: !prev[lang.code] }))} />
        ))}
      </ScrollView>
      <Row label="Stop automatically after silence" value={autoStop} onValue={setAutoStop} styles={styles} />
      <Text style={styles.muted}>Silence wait: {Math.round(silence)}s</Text>
      <View style={styles.actions}>
        <Pressable style={styles.secondary} onPress={() => setSilence((n) => Math.max(1, n - 1))}>
          <Text style={styles.text}>−</Text>
        </Pressable>
        <Pressable style={styles.secondary} onPress={() => setSilence((n) => Math.min(60, n + 1))}>
          <Text style={styles.text}>+</Text>
        </Pressable>
      </View>
      <Row
        label={Platform.OS === "ios" ? "Start at login" : "Start with the phone"}
        value={startOnBoot}
        onValue={setStartOnBoot}
        styles={styles}
      />
      <Row label="Type only new speech into each text box I click" value={follow} onValue={setFollow} styles={styles} />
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
      <View style={styles.actions}>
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
      </View>
      <View style={styles.actions}>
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
    <Pressable onPress={props.onToggle} style={props.styles.langRow}>
      <View style={[props.styles.box, props.checked && props.styles.boxOn]} />
      <Text style={props.styles.text}>
        {props.lang.name}  {props.lang.code}
      </Text>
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
      <ScrollView style={styles.langList}>
        {props.entries.map((entry, index) => (
          <Pressable key={`${entry.when}-${index}`} onPress={() => props.onSelect(index)} style={[styles.langRow, props.selected === index && styles.chipOn]}>
            <Text style={styles.muted}>{entry.when}</Text>
            <Text style={styles.text} numberOfLines={1}>
              {entry.text}
            </Text>
          </Pressable>
        ))}
      </ScrollView>
      <ScrollView style={styles.transcriptBox}>
        <Text style={[styles.transcript, current && isRtl(current.text) && styles.rtl]} selectable>
          {current?.text ?? "No saved dictations."}
        </Text>
      </ScrollView>
      <View style={styles.actions}>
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
        <Pressable style={styles.secondary} onPress={props.onClose}>
          <Text style={styles.text}>Close</Text>
        </Pressable>
      </View>
    </View>
  );
}

function makeStyles(theme: ReturnType<typeof themeFor>) {
  return StyleSheet.create({
    screen: { flex: 1, backgroundColor: theme.bg },
    header: { paddingHorizontal: 16, paddingVertical: 12, flexDirection: "row", justifyContent: "space-between", alignItems: "center" },
    headerButtons: { flexDirection: "row", gap: 16 },
    title: { color: theme.text, fontSize: 22, fontWeight: "700" },
    body: { flex: 1, paddingHorizontal: 16, gap: 10 },
    status: { color: theme.muted, fontSize: 14 },
    text: { color: theme.text, fontSize: 15 },
    muted: { color: theme.muted, fontSize: 13 },
    link: { color: theme.accent, fontSize: 15, fontWeight: "600" },
    transcriptBox: { maxHeight: 160, borderColor: theme.border, borderWidth: 1, borderRadius: 12, padding: 10, backgroundColor: theme.bgElev },
    transcript: { color: theme.text, fontSize: 18 },
    rtl: { textAlign: "right", writingDirection: "rtl" },
    field: { minHeight: 120, borderColor: theme.border, borderWidth: 1, borderRadius: 12, padding: 10, color: theme.text, backgroundColor: theme.bgElev, textAlignVertical: "top" },
    actions: { flexDirection: "row", flexWrap: "wrap", gap: 8, alignItems: "center" },
    primary: { backgroundColor: theme.accent, paddingHorizontal: 16, paddingVertical: 10, borderRadius: 10 },
    primaryText: { color: theme.accentText, fontWeight: "700" },
    secondary: { borderColor: theme.border, borderWidth: 1, paddingHorizontal: 12, paddingVertical: 10, borderRadius: 10, backgroundColor: theme.bgElev },
    langRow: { flexDirection: "row", alignItems: "center", gap: 8, paddingVertical: 8 },
    langList: { maxHeight: 280 },
    chip: { borderColor: theme.border, borderWidth: 1, borderRadius: 16, paddingHorizontal: 10, paddingVertical: 6 },
    chipOn: { backgroundColor: theme.accent },
    chipText: { color: theme.text },
    menu: { maxHeight: 160, borderColor: theme.border, borderWidth: 1, borderRadius: 10 },
    menuRow: { padding: 10 },
    divider: { height: 1, backgroundColor: theme.border, marginVertical: 6 },
    box: { width: 18, height: 18, borderWidth: 1, borderColor: theme.text, borderRadius: 3 },
    boxOn: { backgroundColor: theme.accent, borderColor: theme.accent },
    switchRow: { flexDirection: "row", alignItems: "center", gap: 8 },
    barTrack: { height: 8, backgroundColor: theme.border, borderRadius: 4, overflow: "hidden" },
    barFill: { height: 8, backgroundColor: theme.accent },
    note: { gap: 6, paddingBottom: 12 },
  });
}
