export type Theme = {
  dark: boolean;
  bg: string;
  bgElev: string;
  text: string;
  muted: string;
  accent: string;
  accentText: string;
  danger: string;
  border: string;
  mic: string;
};

export function themeFor(dark: boolean): Theme {
  if (dark) {
    return {
      dark: true,
      bg: "#202020",
      bgElev: "#2d2d2d",
      text: "#f3f3f3",
      muted: "#b4b4b4",
      accent: "#60cdff",
      accentText: "#00283c",
      danger: "#ff99a4",
      border: "#464646",
      mic: "#ff5a5f",
    };
  }
  return {
    dark: false,
    bg: "#f9f9f9",
    bgElev: "#ffffff",
    text: "#1a1a1a",
    muted: "#5a5a5a",
    accent: "#005fb8",
    accentText: "#ffffff",
    danger: "#c42b1c",
    border: "#dcdcdc",
    mic: "#c42b1c",
  };
}

export function isRtl(text: string): boolean {
  return /[\u0590-\u08FF\uFB1D-\uFDFF\uFE70-\uFEFC]/.test(text);
}
