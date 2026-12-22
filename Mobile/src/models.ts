import { Directory, File } from "expo-file-system";
import { gunzipSync } from "fflate";
import {
  HF_BASE,
  LANGUAGES,
  PACKS,
  SHARED_FILES,
  packsForLangs,
  unpackedName,
} from "./languages";
import { modelsDir } from "./storage";

export type DownloadProgress = {
  label: string;
  got: number;
  total: number | null;
};

export function packReady(pack: string): boolean {
  return new File(modelsDir(), `${pack}.tzf`).exists;
}

export function sharedReady(): boolean {
  const dir = modelsDir();
  return (
    new File(dir, "tinylid.bin").exists &&
    new File(dir, "silero_vad.onnx").exists &&
    new File(dir, "tinypar.tpar").exists
  );
}

export function missingShared(): string[] {
  const dir = modelsDir();
  return SHARED_FILES.filter((name) => !new File(dir, unpackedName(name)).exists);
}

export function downloadedLanguages(): string[] {
  return LANGUAGES.filter((lang) => packReady(lang.pack)).map((lang) => lang.code);
}

export function needsSetup(preferred: string[]): boolean {
  if (!sharedReady()) return true;
  const langs = preferred.length ? preferred : ["en"];
  return packsForLangs(langs).some((pack) => !packReady(pack));
}

async function gunzipFile(gz: File, dest: File): Promise<void> {
  const packed = await gz.bytes();
  const unpacked = gunzipSync(packed);
  if (!dest.exists) dest.create({ intermediates: true, overwrite: true });
  await dest.write(unpacked);
}

export async function downloadAndUnpack(
  gzName: string,
  onProgress: (progress: DownloadProgress) => void,
): Promise<void> {
  const dir = modelsDir();
  const dest = new File(dir, unpackedName(gzName));
  if (dest.exists) return;
  const partGz = new File(dir, `${gzName}.part`);
  const partOut = new File(dir, `${unpackedName(gzName)}.part`);
  if (partGz.exists) partGz.delete();
  const task = File.createDownloadTask(`${HF_BASE}/${gzName}`, partGz, {
    headers: { "User-Agent": "transcriptico/0.1" },
    onProgress: ({ bytesWritten, totalBytes }) => {
      onProgress({
        label: gzName,
        got: bytesWritten,
        total: totalBytes > 0 ? totalBytes : null,
      });
    },
  });
  const downloaded = await task.downloadAsync();
  if (!downloaded) {
    throw new Error(`download ${gzName}: cancelled`);
  }
  await gunzipFile(partGz, partOut);
  if (partGz.exists) partGz.delete();
  if (dest.exists) dest.delete();
  await partOut.move(dest);
}

export async function ensureModels(
  preferred: string[],
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  for (const file of missingShared()) {
    onStatus(`Downloading ${file}…`);
    await downloadAndUnpack(file, onProgress);
  }
  const langs = preferred.length ? preferred : ["en"];
  let packs = packsForLangs(langs);
  if (packs.length === 0) packs = ["en-ru-uk"];
  for (const pack of packs) {
    if (!packReady(pack)) {
      onStatus(`Downloading ${pack}.tzf.gz…`);
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress);
    }
  }
}

export async function downloadPacks(
  packs: string[],
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  for (const file of missingShared()) {
    onStatus(`Downloading ${file}…`);
    await downloadAndUnpack(file, onProgress);
  }
  if (packs.length === 0) {
    throw new Error("Check at least one language to download");
  }
  for (const pack of packs) {
    if (!packReady(pack)) {
      onStatus(`Downloading ${pack}.tzf.gz…`);
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress);
    }
  }
}

export async function downloadAll(
  onProgress: (progress: DownloadProgress) => void,
  onStatus: (status: string) => void,
): Promise<void> {
  const dir: Directory = modelsDir();
  for (const file of SHARED_FILES) {
    if (!new File(dir, unpackedName(file)).exists) {
      onStatus(`Downloading ${file}…`);
      await downloadAndUnpack(file, onProgress);
    }
  }
  for (const pack of PACKS) {
    if (!packReady(pack)) {
      onStatus(`Downloading ${pack}.tzf.gz…`);
      await downloadAndUnpack(`${pack}.tzf.gz`, onProgress);
    }
  }
  onStatus("All language packs downloaded");
}
