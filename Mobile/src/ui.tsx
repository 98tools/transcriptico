import { MaterialIcons } from "@expo/vector-icons";
import { ReactNode, useRef } from "react";
import {
  Image,
  PanResponder,
  Pressable,
  StyleSheet,
  Text,
  View,
  ViewStyle,
} from "react-native";
import { Theme } from "./theme";

export function ripple(theme: Theme) {
  return { color: theme.ripple, borderless: false };
}

export function AppBar(props: {
  theme: Theme;
  title: string;
  subtitle?: string;
  onBack?: () => void;
}) {
  return (
    <View style={[bar.wrap, { backgroundColor: props.theme.bg }]}>
      {props.onBack ? (
        <Pressable
          onPress={props.onBack}
          android_ripple={{ color: props.theme.ripple, borderless: true }}
          style={bar.iconBtn}
          hitSlop={8}
        >
          <MaterialIcons name="arrow-back" size={24} color={props.theme.text} />
        </Pressable>
      ) : (
        <Image source={require("../assets/icon.png")} style={bar.logo} />
      )}
      <View style={bar.titles}>
        <Text style={[bar.title, { color: props.theme.text }]}>{props.title}</Text>
        {props.subtitle ? (
          <Text style={[bar.subtitle, { color: props.theme.muted }]} numberOfLines={1}>
            {props.subtitle}
          </Text>
        ) : null}
      </View>
    </View>
  );
}

export function BottomNav(props: {
  theme: Theme;
  screen: "home" | "files" | "settings" | "history";
  onChange: (screen: "home" | "files" | "settings" | "history") => void;
}) {
  const items: { id: "home" | "files" | "history" | "settings"; label: string; icon: keyof typeof MaterialIcons.glyphMap }[] = [
    { id: "home", label: "Dictate", icon: "mic" },
    { id: "files", label: "Files", icon: "audio-file" },
    { id: "history", label: "History", icon: "history" },
    { id: "settings", label: "Settings", icon: "settings" },
  ];
  return (
    <View style={[nav.wrap, { backgroundColor: props.theme.nav, borderTopColor: props.theme.border }]}>
      {items.map((item) => {
        const on = props.screen === item.id;
        return (
          <Pressable
            key={item.id}
            onPress={() => props.onChange(item.id)}
            android_ripple={ripple(props.theme)}
            style={nav.item}
          >
            <View style={[nav.indicator, on && { backgroundColor: props.theme.accentContainer }]}>
              <MaterialIcons
                name={item.icon}
                size={22}
                color={on ? props.theme.onAccentContainer : props.theme.muted}
              />
            </View>
            <Text style={[nav.label, { color: on ? props.theme.text : props.theme.muted, fontWeight: on ? "700" : "500" }]}>
              {item.label}
            </Text>
          </Pressable>
        );
      })}
    </View>
  );
}

export function Card(props: { theme: Theme; children: ReactNode; style?: ViewStyle }) {
  return (
    <View
      style={[
        card.wrap,
        {
          backgroundColor: props.theme.surface,
          borderColor: props.theme.border,
          shadowColor: props.theme.dark ? "#000" : "#1A1C1E",
        },
        props.style,
      ]}
    >
      {props.children}
    </View>
  );
}

export function FilledButton(props: {
  theme: Theme;
  label: string;
  onPress: () => void;
  danger?: boolean;
  disabled?: boolean;
}) {
  const bg = props.danger ? props.theme.mic : props.theme.accent;
  const fg = props.danger ? "#FFFFFF" : props.theme.accentText;
  return (
    <Pressable
      onPress={props.onPress}
      disabled={props.disabled}
      android_ripple={{ color: "rgba(255,255,255,0.22)" }}
      style={[btn.filled, { backgroundColor: bg, opacity: props.disabled ? 0.5 : 1 }]}
    >
      <Text style={[btn.filledText, { color: fg }]}>{props.label}</Text>
    </Pressable>
  );
}

export function TonalButton(props: { theme: Theme; label: string; onPress: () => void; icon?: keyof typeof MaterialIcons.glyphMap }) {
  return (
    <Pressable
      onPress={props.onPress}
      android_ripple={ripple(props.theme)}
      style={[btn.tonal, { backgroundColor: props.theme.surfaceVariant }]}
    >
      {props.icon ? <MaterialIcons name={props.icon} size={18} color={props.theme.text} /> : null}
      <Text style={[btn.tonalText, { color: props.theme.text }]}>{props.label}</Text>
    </Pressable>
  );
}

export function StatusChip(props: { theme: Theme; label: string; live?: boolean }) {
  return (
    <View
      style={[
        chip.wrap,
        { backgroundColor: props.live ? props.theme.mic : props.theme.accentContainer },
      ]}
    >
      <View style={[chip.dot, { backgroundColor: props.live ? "#FFFFFF" : props.theme.accent }]} />
      <Text style={[chip.text, { color: props.live ? "#FFFFFF" : props.theme.onAccentContainer }]} numberOfLines={1}>
        {props.label}
      </Text>
    </View>
  );
}

export function CheckBox(props: { theme: Theme; checked: boolean }) {
  return (
    <View
      style={[
        box.wrap,
        {
          borderColor: props.checked ? props.theme.accent : props.theme.muted,
          backgroundColor: props.checked ? props.theme.accent : "transparent",
        },
      ]}
    >
      {props.checked ? <MaterialIcons name="check" size={16} color={props.theme.accentText} /> : null}
    </View>
  );
}

export function Slider(props: {
  theme: Theme;
  value: number;
  min: number;
  max: number;
  onChange: (value: number) => void;
}) {
  const width = useRef(1);
  const latest = useRef(props);
  latest.current = props;
  const setFromX = (x: number) => {
    const current = latest.current;
    const ratio = Math.max(0, Math.min(1, x / width.current));
    const next = Math.round(current.min + ratio * (current.max - current.min));
    current.onChange(next);
  };
  const pan = useRef(
    PanResponder.create({
      onStartShouldSetPanResponder: () => true,
      onMoveShouldSetPanResponder: () => true,
      onPanResponderGrant: (event) => setFromX(event.nativeEvent.locationX),
      onPanResponderMove: (event) => setFromX(event.nativeEvent.locationX),
    }),
  ).current;
  const ratio = (props.value - props.min) / (props.max - props.min);
  return (
    <View
      style={slider.hit}
      onLayout={(event) => {
        width.current = event.nativeEvent.layout.width;
      }}
      {...pan.panHandlers}
    >
      <View style={[slider.track, { backgroundColor: props.theme.surfaceVariant }]}>
        <View style={[slider.fill, { width: `${Math.round(ratio * 100)}%`, backgroundColor: props.theme.accent }]} />
      </View>
      <View
        style={[
          slider.thumb,
          {
            left: `${Math.round(ratio * 100)}%`,
            backgroundColor: props.theme.accent,
            borderColor: props.theme.surface,
          },
        ]}
      />
    </View>
  );
}

const bar = StyleSheet.create({
  wrap: {
    minHeight: 64,
    paddingHorizontal: 8,
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
  },
  iconBtn: { width: 48, height: 48, alignItems: "center", justifyContent: "center", borderRadius: 24 },
  logo: { width: 36, height: 36, borderRadius: 10, marginLeft: 8 },
  titles: { flex: 1, paddingRight: 12 },
  title: { fontSize: 22, fontWeight: "600", letterSpacing: 0.1 },
  subtitle: { fontSize: 13, marginTop: 1 },
});

const nav = StyleSheet.create({
  wrap: {
    flexDirection: "row",
    borderTopWidth: StyleSheet.hairlineWidth,
    paddingTop: 8,
    paddingBottom: 10,
  },
  item: { flex: 1, alignItems: "center", gap: 4, paddingVertical: 4 },
  indicator: {
    minWidth: 64,
    height: 32,
    borderRadius: 16,
    alignItems: "center",
    justifyContent: "center",
  },
  label: { fontSize: 12 },
});

const card = StyleSheet.create({
  wrap: {
    borderRadius: 20,
    borderWidth: StyleSheet.hairlineWidth,
    overflow: "visible",
    elevation: 1,
    shadowOpacity: 0.06,
    shadowRadius: 8,
    shadowOffset: { width: 0, height: 2 },
  },
});

const btn = StyleSheet.create({
  filled: {
    minHeight: 48,
    borderRadius: 24,
    alignItems: "center",
    justifyContent: "center",
    paddingHorizontal: 20,
  },
  filledText: { fontSize: 15, fontWeight: "700" },
  tonal: {
    minHeight: 44,
    borderRadius: 22,
    paddingHorizontal: 16,
    flexDirection: "row",
    alignItems: "center",
    justifyContent: "center",
    gap: 8,
  },
  tonalText: { fontSize: 14, fontWeight: "600" },
});

const chip = StyleSheet.create({
  wrap: {
    alignSelf: "flex-start",
    flexDirection: "row",
    alignItems: "center",
    gap: 8,
    borderRadius: 16,
    paddingHorizontal: 12,
    paddingVertical: 6,
    maxWidth: "100%",
  },
  dot: { width: 8, height: 8, borderRadius: 4 },
  text: { fontSize: 13, fontWeight: "600", flexShrink: 1 },
});

const box = StyleSheet.create({
  wrap: {
    width: 22,
    height: 22,
    borderRadius: 4,
    borderWidth: 2,
    alignItems: "center",
    justifyContent: "center",
  },
});

const slider = StyleSheet.create({
  hit: { height: 36, justifyContent: "center" },
  track: { height: 4, borderRadius: 2, overflow: "hidden" },
  fill: { height: 4 },
  thumb: {
    position: "absolute",
    width: 20,
    height: 20,
    borderRadius: 10,
    marginLeft: -10,
    borderWidth: 2,
    elevation: 2,
  },
});
