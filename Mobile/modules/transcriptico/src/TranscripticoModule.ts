import { NativeModule, requireNativeModule } from "expo";
import type { PermissionState, TranscripticoModuleEvents } from "./Transcriptico.types";

declare class TranscripticoModule extends NativeModule<TranscripticoModuleEvents> {
  setModelsDir(path: string): Promise<void>;
  setPreferred(languages: string[]): Promise<void>;
  prepare(): Promise<void>;
  start(
    preferred: string[],
    autoStop: boolean,
    silenceSeconds: number,
    followFocus: boolean,
  ): Promise<void>;
  stop(): Promise<void>;
  cancel(): Promise<void>;
  setLanguage(code: string): Promise<void>;
  detectAny(): Promise<void>;
  newFocus(): Promise<void>;
  startMic(): Promise<void>;
  stopMic(): Promise<void>;
  insertText(text: string): Promise<boolean>;
  deleteInserted(text: string): Promise<boolean>;
  hasTarget(): Promise<boolean>;
  restoreTarget(): Promise<void>;
  rememberTarget(): Promise<void>;
  requestMicrophone(): Promise<boolean>;
  permissionState(): Promise<PermissionState>;
  openOverlaySettings(): Promise<void>;
  openAccessibilitySettings(): Promise<void>;
  openKeyboardSettings(): Promise<void>;
  setOverlayVisible(visible: boolean): Promise<void>;
  setOverlayTranscript(text: string, status: string): Promise<void>;
  setOverlayState(json: string): Promise<void>;
  setStartOnBoot(enabled: boolean): Promise<void>;
  copyText(text: string): Promise<void>;
  pickAudio(): Promise<{ path: string; name: string } | null>;
  takeSharedAudio(): Promise<{
    path: string;
    name: string;
    count?: string;
    paths?: string;
    names?: string;
  } | null>;
  captureSharedAudio?(path: string): Promise<{ path: string; name: string } | null>;
  transcribeFile(path: string, language: string): Promise<string>;
}

export default requireNativeModule<TranscripticoModule>("Transcriptico");
