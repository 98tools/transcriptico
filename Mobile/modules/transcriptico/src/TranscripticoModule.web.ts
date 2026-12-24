import { registerWebModule, NativeModule } from "expo";
import type { PermissionState, TranscripticoModuleEvents } from "./Transcriptico.types";

class TranscripticoModule extends NativeModule<TranscripticoModuleEvents> {
  async setModelsDir(_path: string) {}
  async setPreferred(_languages: string[]) {}
  async prepare() {
    throw new Error("transcriptico recognition runs in the Android and iOS apps");
  }
  async start() {}
  async stop() {}
  async cancel() {}
  async setLanguage() {}
  async detectAny() {}
  async newFocus() {}
  async startMic() {
    throw new Error("No microphone found");
  }
  async stopMic() {}
  async insertText() {
    return false;
  }
  async deleteInserted() {
    return false;
  }
  async hasTarget() {
    return false;
  }
  async restoreTarget() {}
  async rememberTarget() {}
  async requestMicrophone() {
    return false;
  }
  async permissionState(): Promise<PermissionState> {
    return { microphone: false, overlay: false, accessibility: false, keyboard: false };
  }
  async openOverlaySettings() {}
  async openAccessibilitySettings() {}
  async openKeyboardSettings() {}
  async setOverlayVisible() {}
  async setOverlayTranscript() {}
  async setOverlayState() {}
  async setStartOnBoot() {}
  async copyText() {}
  async pickAudio() {
    return null;
  }
  async takeSharedAudio() {
    return null;
  }
  async transcribeFile() {
    throw new Error("transcriptico recognition runs in the Android and iOS apps");
  }
}

export default registerWebModule(TranscripticoModule, "Transcriptico");
