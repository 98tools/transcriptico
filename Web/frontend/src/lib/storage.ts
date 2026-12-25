const DB_NAME = 'transcriptico'
const DB_VERSION = 1
const MODEL_STORE = 'models'
const KV_STORE = 'kv'

function openDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    const req = indexedDB.open(DB_NAME, DB_VERSION)
    req.onupgradeneeded = () => {
      const db = req.result
      if (!db.objectStoreNames.contains(MODEL_STORE)) db.createObjectStore(MODEL_STORE)
      if (!db.objectStoreNames.contains(KV_STORE)) db.createObjectStore(KV_STORE)
    }
    req.onsuccess = () => resolve(req.result)
    req.onerror = () => reject(req.error ?? new Error('Could not open transcriptico storage'))
  })
}

function txDone(tx: IDBTransaction): Promise<void> {
  return new Promise((resolve, reject) => {
    tx.oncomplete = () => resolve()
    tx.onerror = () => reject(tx.error ?? new Error('Storage transaction failed'))
    tx.onabort = () => reject(tx.error ?? new Error('Storage transaction aborted'))
  })
}

export async function idbGet<T>(store: string, key: string): Promise<T | undefined> {
  const db = await openDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(store, 'readonly')
    const req = tx.objectStore(store).get(key)
    req.onsuccess = () => resolve(req.result as T | undefined)
    req.onerror = () => reject(req.error ?? new Error('Storage read failed'))
  })
}

export async function idbSet(store: string, key: string, value: unknown): Promise<void> {
  const db = await openDb()
  const tx = db.transaction(store, 'readwrite')
  tx.objectStore(store).put(value, key)
  await txDone(tx)
}

export async function idbDelete(store: string, key: string): Promise<void> {
  const db = await openDb()
  const tx = db.transaction(store, 'readwrite')
  tx.objectStore(store).delete(key)
  await txDone(tx)
}

export async function idbHas(store: string, key: string): Promise<boolean> {
  const value = await idbGet(store, key)
  return value !== undefined
}

export async function readModel(name: string): Promise<ArrayBuffer | undefined> {
  return idbGet<ArrayBuffer>(MODEL_STORE, name)
}

export async function writeModel(name: string, bytes: ArrayBuffer): Promise<void> {
  await idbSet(MODEL_STORE, name, bytes)
}

export async function deleteModel(name: string): Promise<void> {
  await idbDelete(MODEL_STORE, name)
}

export async function deleteAllModels(): Promise<void> {
  const names = await listModelNames()
  for (const name of names) await idbDelete(MODEL_STORE, name)
}

export async function hasModel(name: string): Promise<boolean> {
  return idbHas(MODEL_STORE, name)
}

export async function listModelNames(): Promise<string[]> {
  const db = await openDb()
  return new Promise((resolve, reject) => {
    const tx = db.transaction(MODEL_STORE, 'readonly')
    const req = tx.objectStore(MODEL_STORE).getAllKeys()
    req.onsuccess = () => resolve((req.result as IDBValidKey[]).map(String).sort())
    req.onerror = () => reject(req.error ?? new Error('Storage list failed'))
  })
}

export async function modelByteLength(name: string): Promise<number | null> {
  const bytes = await readModel(name)
  return bytes ? bytes.byteLength : null
}

export async function readJson<T>(key: string, fallback: T): Promise<T> {
  const value = await idbGet<T>(KV_STORE, key)
  return value === undefined ? fallback : value
}

export async function writeJson(key: string, value: unknown): Promise<void> {
  await idbSet(KV_STORE, key, value)
}
