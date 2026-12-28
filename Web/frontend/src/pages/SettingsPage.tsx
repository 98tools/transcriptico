import { useEffect, useMemo, useState } from 'react'
import { Search } from 'lucide-react'
import { useAppState } from '../app/useAppState'
import { normalizeConfig, preferredLabel, saveConfig, type EngineMode } from '../lib/app-config'
import { LANGUAGES, packsForLangs } from '../lib/languages'
import { downloadPacks, packReady, storedPacks } from '../lib/models'
import { EngineToggle, engineHint } from '../components/EngineToggle'

export function SettingsPage() {
  const { config, setConfig, controller } = useAppState()
  const [checked, setChecked] = useState<Record<string, boolean>>(() => {
    const initial: Record<string, boolean> = {}
    for (const lang of LANGUAGES) initial[lang.code] = config.preferred_languages.includes(lang.code)
    return initial
  })
  const [autoStop, setAutoStop] = useState(config.auto_stop)
  const [silence, setSilence] = useState(config.silence_seconds)
  const [saveHistoryFlag, setSaveHistoryFlag] = useState(config.save_history)
  const [engine, setEngine] = useState(config.engine)
  const [status, setStatus] = useState('Only packs for the languages you use are downloaded.')
  const [readyMap, setReadyMap] = useState<Record<string, boolean>>({})
  const [stored, setStored] = useState<string[]>([])
  const [query, setQuery] = useState('')
  const [seenConfig, setSeenConfig] = useState(config)

  if (seenConfig !== config) {
    const next: Record<string, boolean> = {}
    for (const lang of LANGUAGES) next[lang.code] = config.preferred_languages.includes(lang.code)
    setSeenConfig(config)
    setChecked(next)
    setAutoStop(config.auto_stop)
    setSilence(config.silence_seconds)
    setSaveHistoryFlag(config.save_history)
    setEngine(config.engine)
  }

  useEffect(() => {
    void (async () => {
      const next: Record<string, boolean> = {}
      for (const lang of LANGUAGES) next[lang.pack] = await packReady(lang.pack)
      setReadyMap(next)
      setStored(await storedPacks())
    })()
  }, [status])

  const selectedCodes = LANGUAGES.filter((lang) => checked[lang.code]).map((lang) => lang.code)
  const selectedPacks = packsForLangs(selectedCodes)

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase()
    const selected = LANGUAGES.filter((lang) => config.preferred_languages.includes(lang.code))
    const rest = LANGUAGES.filter((lang) => !config.preferred_languages.includes(lang.code))
    const match = (lang: (typeof LANGUAGES)[number]) =>
      !q || lang.name.toLowerCase().includes(q) || lang.code.includes(q) || lang.pack.includes(q)
    return { selected: selected.filter(match), rest: rest.filter(match) }
  }, [config.preferred_languages, query])

  async function save(
    nextChecked = checked,
    nextAuto = autoStop,
    nextSilence = silence,
    nextHistory = saveHistoryFlag,
    nextEngine = engine,
  ) {
    const codes = LANGUAGES.filter((lang) => nextChecked[lang.code]).map((lang) => lang.code)
    if (codes.length === 0) {
      setStatus('Choose at least one language.')
      return
    }
    const next = normalizeConfig({
      ...config,
      preferred_languages: codes,
      auto_stop: nextAuto,
      silence_seconds: nextSilence,
      save_history: nextHistory,
      engine: nextEngine,
    })
    setConfig(next)
    void saveConfig(next)
    if (next.engine === 'cloud') {
      setStatus('Using cloud recognition. Browser models are not needed.')
      await controller?.boot()
      return
    }
    const missing = []
    for (const pack of packsForLangs(next.preferred_languages)) {
      if (!(await packReady(pack))) missing.push(pack)
    }
    if (missing.length === 0) {
      setStatus(`Ready for ${preferredLabel(next)}.`)
      await controller?.boot()
    } else {
      setStatus(`Downloading ${missing.join(', ')}…`)
      try {
        await downloadPacks(
          packsForLangs(next.preferred_languages),
          (progress) => setStatus(`Downloading ${progress.label} ${(progress.got / 1e6).toFixed(1)} MB`),
          setStatus,
        )
        await controller?.boot()
        setStatus(`Ready for ${preferredLabel(next)}.`)
      } catch (err) {
        setStatus(err instanceof Error ? err.message : String(err))
      }
    }
  }

  function chooseEngine(mode: EngineMode) {
    setEngine(mode)
    void save(checked, autoStop, silence, saveHistoryFlag, mode)
  }

  function row(lang: (typeof LANGUAGES)[number]) {
    return (
      <label key={lang.code} className="flex items-center gap-3 rounded-xl px-3 py-2 hover:bg-[var(--tc-surface-2)]">
        <input
          type="checkbox"
          checked={!!checked[lang.code]}
          onChange={(event) => {
            const next = { ...checked, [lang.code]: event.target.checked }
            setChecked(next)
          }}
          className="h-4 w-4 accent-[var(--tc-accent)]"
        />
        <span className="min-w-0 flex-1">
          <span className="block">{lang.name}</span>
          <span className="text-xs text-[var(--tc-muted)]">{lang.code}</span>
        </span>
        {engine !== 'cloud' && (
          <span className={`text-xs ${readyMap[lang.pack] ? 'text-[var(--tc-ok)]' : 'text-[var(--tc-muted)]'}`}>
            {readyMap[lang.pack] ? 'On device' : 'Not downloaded'}
          </span>
        )}
      </label>
    )
  }

  return (
    <div className="grid gap-4">
      <div>
        <h1 className="m-0 text-xl font-semibold">Settings</h1>
        <p className="mt-1 mb-0 text-sm text-[var(--tc-muted)]">
          Choose whether recognition runs in this browser, in the cloud, or hybrid.
        </p>
      </div>

      <section className="grid gap-3 rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-4">
        <p className="m-0 font-medium">Recognition</p>
        <EngineToggle value={engine} onChange={chooseEngine} />
        <p className="m-0 text-sm text-[var(--tc-muted)]">{engineHint(engine)}</p>
      </section>

      <section className="rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-4">
        <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
          <p className="m-0 font-medium">Languages</p>
          <p className="m-0 text-sm text-[var(--tc-muted)]">
            {selectedCodes.length} selected · {selectedPacks.length} pack{selectedPacks.length === 1 ? '' : 's'}
          </p>
        </div>
        <label className="relative mb-3 block">
          <Search className="pointer-events-none absolute top-2.5 left-3 h-4 w-4 text-[var(--tc-muted)]" />
          <input
            value={query}
            onChange={(event) => setQuery(event.target.value)}
            placeholder="Search languages"
            className="w-full rounded-xl border border-[var(--tc-border)] bg-[var(--tc-bg)] py-2 pr-3 pl-9 text-sm outline-none"
          />
        </label>
        <div className="max-h-72 overflow-auto rounded-xl border border-[var(--tc-border)]">
          {visible.selected.map(row)}
          {visible.selected.length > 0 && visible.rest.length > 0 && <div className="border-t border-[var(--tc-border)]" />}
          {visible.rest.map(row)}
        </div>
      </section>

      <section className="grid gap-4 rounded-2xl border border-[var(--tc-border)] bg-[var(--tc-surface)] p-4">
        <label className="flex items-center justify-between gap-3">
          <span>Stop automatically after silence</span>
          <input
            type="checkbox"
            checked={autoStop}
            onChange={(event) => {
              setAutoStop(event.target.checked)
              void save(checked, event.target.checked, silence, saveHistoryFlag)
            }}
            className="h-4 w-4 accent-[var(--tc-accent)]"
          />
        </label>
        <label className="grid gap-1 text-sm">
          <span>Silence wait: {silence} seconds</span>
          <input
            type="range"
            min={1}
            max={60}
            value={silence}
            disabled={!autoStop}
            onChange={(event) => setSilence(Number(event.target.value))}
            onMouseUp={() => void save(checked, autoStop, silence, saveHistoryFlag)}
            onTouchEnd={() => void save(checked, autoStop, silence, saveHistoryFlag)}
          />
        </label>
        <label className="flex items-center justify-between gap-3">
          <span>Save history</span>
          <input
            type="checkbox"
            checked={saveHistoryFlag}
            onChange={(event) => {
              setSaveHistoryFlag(event.target.checked)
              void save(checked, autoStop, silence, event.target.checked)
            }}
            className="h-4 w-4 accent-[var(--tc-accent)]"
          />
        </label>
      </section>

      {engine !== 'cloud' && (
        <p className="m-0 text-sm text-[var(--tc-muted)]">Stored packs: {stored.length ? stored.join(', ') : 'none yet'}.</p>
      )}

      <div className="flex flex-wrap gap-2">
        <button
          type="button"
          className="rounded-xl bg-[var(--tc-accent)] px-4 py-2 text-sm font-semibold text-white dark:text-[#003258]"
          onClick={() => void save()}
        >
          Save languages
        </button>
      </div>
      <p className="m-0 text-sm text-[var(--tc-muted)]">{status}</p>
    </div>
  )
}
