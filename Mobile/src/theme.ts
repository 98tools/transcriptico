export type Theme = {
  dark: boolean;
  bg: string;
  bgElev: string;
  surface: string;
  surfaceVariant: string;
  text: string;
  muted: string;
  accent: string;
  accentText: string;
  accentContainer: string;
  onAccentContainer: string;
  danger: string;
  border: string;
  mic: string;
  ripple: string;
  nav: string;
};

export function themeFor(dark: boolean): Theme {
  if (dark) {
    return {
      dark: true,
      bg: "#0E141F",
      bgElev: "#171E2B",
      surface: "#171E2B",
      surfaceVariant: "#232C3B",
      text: "#E6EAF2",
      muted: "#B4BCCB",
      accent: "#8ECAFF",
      accentText: "#003258",
      accentContainer: "#1B4F7A",
      onAccentContainer: "#D6E8FF",
      danger: "#FFB4AB",
      border: "#3D4656",
      mic: "#FF8A80",
      ripple: "rgba(142,202,255,0.18)",
      nav: "#121925",
    };
  }
  return {
    dark: false,
    bg: "#F4F7FB",
    bgElev: "#FFFFFF",
    surface: "#FFFFFF",
    surfaceVariant: "#E7EEF7",
    text: "#1A1C1E",
    muted: "#4B5563",
    accent: "#1565C0",
    accentText: "#FFFFFF",
    accentContainer: "#D6E8FF",
    onAccentContainer: "#0B3A6E",
    danger: "#BA1A1A",
    border: "#D5DCE6",
    mic: "#C62828",
    ripple: "rgba(21,101,192,0.14)",
    nav: "#FFFFFF",
  };
}

export function isRtl(text: string): boolean {
  return /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFC]/.test(text);
}
