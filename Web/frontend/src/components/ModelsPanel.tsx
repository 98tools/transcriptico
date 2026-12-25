import { useEffect, useMemo, useState } from 'react'
import { Trash2 } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import {
  deleteAllStoredModels,
  deleteStoredModel,
  getModelDownload,
  listStoredModels,
  modelLabel,
  neededModelFiles,
  subscribeModelDownload,
  subscribeModelsChanged,
  type ModelDownloadState,
  type StoredModel,
} from '../lib/models'
import { unpackedName } from '../lib/languages'
import { ProgressBar } from './ProgressBar'

function formatMb(bytes: number): string {
  return `${(bytes / 1e6).toFixed(1)} MB`
}

function downloadName(file: string | null): string | null {
  return file ? unpackedName(file) : null
}

export function ModelsPanel() {
  const { config, view, controller } = useAppState()
  const [stored, setStored] = useState<StoredModel[]>([])
  const [download, setDownload] = useState<ModelDownloadState>(getModelDownload)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState('')

  useEffect(() => subscribeModelDownload(setDownload), [])

  useEffect(() => {
    let alive = true
    const refresh = () => {
      void listStoredModels().then((next) => {
        if (alive) setStored(next)
      })
    }
    refresh()
    const unsubscribe = subscribeModelsChanged(refresh)
    return () => {
      alive = false
      unsubscribe()
    }
  }, [view?.ready, view?.mode, download.file, download.active])

  const storedMap = useMemo(() => {
    const next: Record<string, number> = {}
    for (const item of stored) next[item.name] = item.bytes
    return next
  }, [stored])

  const needed = neededModelFiles(config.preferred_languages)
  const extra = stored.filter((item) => !needed.includes(item.name))
  const current = downloadName(download.file)
  const downloading = !!current
  const missingNeeded = needed.some((name) => storedMap[name] == null)
  const locked = busy || downloading || !!view?.dictating

  async function removeOne(name: string) {
    if (locked) return
    setBusy(true)
    setError('')
    try {
      await deleteStoredModel(name)
      await controller?.afterModelsChanged()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  async function removeAll() {
    if (locked || stored.length === 0) return
    if (!window.confirm('Delete every speech model stored in this browser?')) return
    setBusy(true)
    setError('')
    try {
      await deleteAllStoredModels()
      await controller?.afterModelsChanged()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  async function downloadMissing() {
    if (busy || downloading) return
    setBusy(true)
    setError('')
    try {
      await controller?.boot()
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err))
    } finally {
      setBusy(false)
    }
  }

  function deleteButton(name: string) {
    return (
      <button
        type="button"
        disabled={locked}
        onClick={() => void removeOne(name)}
        aria-label={`Delete ${modelLabel(name)}`}
        title="Delete"
        className="inline-flex h-7 w-7 items-center justify-center rounded-md text-[#c23b2b] hover:bg-[#c23b2b]/10 disabled:opacity-50 dark:text-[#f07167] dark:hover:bg-[#f07167]/10"
      >
        <Trash2 className="h-4 w-4" aria-hidden="true" />
      </button>
    )
  }

  return (
    <section className="mt-4 rounded-[10px] border border-[#e4e3df] bg-white px-4 py-3 dark:border-[#2e2e2b] dark:bg-[#1e1e1c]">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <p className="m-0 text-[13px] font-medium">Models on this device</p>
        <div className="flex flex-wrap items-center gap-2">
          <p className="m-0 text-[12px] text-[#6b6b66] dark:text-[#a3a39d]">
            {downloading ? `Downloading ${modelLabel(current)}` : `${stored.length} file${stored.length === 1 ? '' : 's'} stored`}
          </p>
          {missingNeeded && !downloading && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void downloadMissing()}
              className="rounded-md border border-[#2f6fde] px-2 py-0.5 text-[12px] text-[#2f6fde] disabled:opacity-50 dark:border-[#6b9cf0] dark:text-[#6b9cf0]"
            >
              Download missing
            </button>
          )}
          {stored.length > 0 && (
            <button
              type="button"
              disabled={locked}
              onClick={() => void removeAll()}
              className="rounded-md border border-[#e4e3df] px-2 py-0.5 text-[12px] text-[#6b6b66] disabled:opacity-50 dark:border-[#2e2e2b] dark:text-[#a3a39d]"
            >
              Delete all
            </button>
          )}
        </div>
      </div>

      <ul className="mt-2 grid gap-2 p-0">
        {needed.map((name) => {
          const bytes = storedMap[name]
          const isCurrent = current === name
          const ready = bytes != null
          return (
            <li key={name} className="list-none">
              <div className="flex flex-wrap items-center justify-between gap-2 text-[13px]">
                <span>
                  {modelLabel(name)}
                  <span className="ml-2 text-[12px] text-[#6b6b66] dark:text-[#a3a39d]">{name}</span>
                </span>
                <span className="flex items-center gap-2">
                  <span className={ready ? 'text-[#1d6f9c] dark:text-[#6b9cf0]' : 'text-[#6b6b66] dark:text-[#a3a39d]'}>
                    {isCurrent
                      ? `${formatMb(download.got)}${download.total ? ` / ${formatMb(download.total)}` : ''}`
                      : ready
                        ? `On device · ${formatMb(bytes)}`
                        : 'Not on device'}
                  </span>
                  {ready && !isCurrent ? deleteButton(name) : null}
                </span>
              </div>
              {isCurrent && (
                <div className="mt-1">
                  <ProgressBar value={download.total ? download.got / download.total : null} />
                </div>
              )}
            </li>
          )
        })}
      </ul>

      {extra.length > 0 && (
        <div className="mt-3 border-t border-[#e4e3df] pt-2 dark:border-[#2e2e2b]">
          <p className="m-0 text-[12px] text-[#6b6b66] dark:text-[#a3a39d]">Also stored</p>
          <ul className="mt-1 grid gap-1 p-0">
            {extra.map((item) => (
              <li key={item.name} className="flex flex-wrap items-center justify-between gap-2 text-[13px] list-none">
                <span>
                  {modelLabel(item.name)}
                  <span className="ml-2 text-[12px] text-[#6b6b66] dark:text-[#a3a39d]">{item.name}</span>
                </span>
                <span className="flex items-center gap-2">
                  <span className="text-[#1d6f9c] dark:text-[#6b9cf0]">On device · {formatMb(item.bytes)}</span>
                  {deleteButton(item.name)}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {error ? <p className="mt-2 mb-0 text-[12px] text-[#c23b2b]">{error}</p> : null}
    </section>
  )
}
