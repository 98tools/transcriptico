import { Directory, File, Paths } from "expo-file-system";

export function appDir(): Directory {
  const dir = new Directory(Paths.document, "transcriptico");
  if (!dir.exists) {
    dir.create({ intermediates: true, idempotent: true });
  }
  return dir;
}

export function modelsDir(): Directory {
  const dir = new Directory(appDir(), "models");
  if (!dir.exists) {
    dir.create({ intermediates: true, idempotent: true });
  }
  return dir;
}

export function fileIn(dir: Directory, name: string): File {
  return new File(dir, name);
}

export function fsPath(uri: string): string {
  const stripped = uri.startsWith("file://") ? uri.slice("file://".length) : uri;
  try {
    return decodeURIComponent(stripped);
  } catch {
    return stripped;
  }
}

export async function readJson<T>(file: File, fallback: T): Promise<T> {
  if (!file.exists) return fallback;
  try {
    return JSON.parse(await file.text()) as T;
  } catch {
    return fallback;
  }
}

export async function writeJson(file: File, value: unknown): Promise<void> {
  if (!file.exists) {
    file.create({ intermediates: true, overwrite: true });
  }
  await file.write(JSON.stringify(value, null, 2));
}
