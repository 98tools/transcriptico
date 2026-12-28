import { useEffect, useMemo, useState } from 'react'
import { Trash } from 'lucide-react'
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
  const locked = busy || downloading || !!view?.dictating || !!view?.finishing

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
        className="inline-flex h-7 w-7 items-center justify-center rounded-md text-[var(--tc-danger)] hover:bg-[var(--tc-danger)]/10 disabled:opacity-50"
      >
        <Trash className="h-4 w-4" aria-hidden="true" />
      </button>
    )
  }

  return (
    <section className="mt-4 rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] px-4 py-3 shadow-sm">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <p className="m-0 text-[13px] font-medium">Models on this device</p>
        <div className="flex flex-wrap items-center gap-2">
          <p className="m-0 text-[12px] text-[var(--tc-muted)]">
            {downloading ? `Downloading ${modelLabel(current)}` : `${stored.length} file${stored.length === 1 ? '' : 's'} stored`}
          </p>
          {missingNeeded && !downloading && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void downloadMissing()}
              className="rounded-md border border-[var(--tc-accent)] px-2 py-0.5 text-[12px] text-[var(--tc-accent)] disabled:opacity-50"
            >
              Download missing
            </button>
          )}
          {stored.length > 0 && (
            <button
              type="button"
              disabled={locked}
              onClick={() => void removeAll()}
              className="rounded-md border border-[var(--tc-border)] px-2 py-0.5 text-[12px] text-[var(--tc-muted)] disabled:opacity-50"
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
                  <span className="ml-2 text-[12px] text-[var(--tc-muted)]">{name}</span>
                </span>
                <span className="flex items-center gap-2">
                  <span className={ready ? 'text-[var(--tc-ok)]' : 'text-[var(--tc-muted)]'}>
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
        <div className="mt-3 border-t border-[var(--tc-border)] pt-2">
          <p className="m-0 text-[12px] text-[var(--tc-muted)]">Also stored</p>
          <ul className="mt-1 grid gap-1 p-0">
            {extra.map((item) => (
              <li key={item.name} className="flex flex-wrap items-center justify-between gap-2 text-[13px] list-none">
                <span>
                  {modelLabel(item.name)}
                  <span className="ml-2 text-[12px] text-[var(--tc-muted)]">{item.name}</span>
                </span>
                <span className="flex items-center gap-2">
                  <span className="text-[var(--tc-ok)]">On device · {formatMb(item.bytes)}</span>
                  {deleteButton(item.name)}
                </span>
              </li>
            ))}
          </ul>
        </div>
      )}

      {error ? <p className="mt-2 mb-0 text-[12px] text-[var(--tc-danger)]">{error}</p> : null}
    </section>
  )
}
