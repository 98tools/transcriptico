export type EngineEvent = {
  type:
    | "status"
    | "download"
    | "ready"
    | "level"
    | "partial"
    | "commit"
    | "language"
    | "replaceAll"
    | "finished"
    | "cancelled"
    | "error";
  text?: string;
  label?: string;
  got?: number;
  total?: number | null;
  value?: number;
  code?: string;
  name?: string;
};

export type FocusEvent = {
  key: string;
  ours: boolean;
};

export type PermissionState = {
  microphone: boolean;
  overlay: boolean;
  accessibility: boolean;
  keyboard: boolean;
};

export type DictateEvent = {
  action: "toggle" | "cancel" | "copy" | "any" | "settings" | "history" | "lang";
  code?: string;
};

export type SharedAudioEvent = {
  ready: boolean;
};

export type TranscripticoModuleEvents = {
  onEngine: (event: EngineEvent) => void;
  onFocus: (event: FocusEvent) => void;
  onDictate: (event: DictateEvent) => void;
  onSharedAudio: (event: SharedAudioEvent) => void;
};
