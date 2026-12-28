import { ArrowLeftRight, Cloud, Laptop } from 'lucide-react'
import type { EngineMode } from '../lib/app-config'
import { engineCreditHint } from '../lib/billing'

export const ENGINE_OPTIONS = [
  { engine: 'cloud', label: 'Cloud', Icon: Cloud },
  { engine: 'hybrid', label: 'Hybrid', Icon: ArrowLeftRight },
  { engine: 'local', label: 'Local', Icon: Laptop },
] as const satisfies ReadonlyArray<{ engine: EngineMode; label: string; Icon: typeof Cloud }>

export function engineHint(engine: EngineMode): string {
  if (engine === 'cloud') {
    return `Audio is sent to cloud recognition. ${engineCreditHint('cloud')}`
  }
  if (engine === 'hybrid') {
    return `Dictation starts in the cloud, then switches to this browser once models are ready. ${engineCreditHint('hybrid')}`
  }
  return `Recognition stays in this browser. Audio does not leave the device. ${engineCreditHint('local')}`
}

export function EngineToggle({
  value,
  onChange,
  disabled = false,
}: {
  value: EngineMode
  onChange: (engine: EngineMode) => void
  disabled?: boolean
}) {
  return (
    <div
      role="group"
      aria-label="Recognition mode"
      className="inline-flex overflow-hidden rounded-xl border border-[var(--tc-border)] bg-[var(--tc-surface)]"
    >
      {ENGINE_OPTIONS.map(({ engine, label, Icon }) => {
        const active = value === engine
        return (
          <button
            key={engine}
            type="button"
            disabled={disabled}
            aria-pressed={active}
            onClick={() => onChange(engine)}
            className={`inline-flex items-center gap-1.5 px-3 py-2 text-sm font-medium disabled:opacity-50 ${
              active
                ? 'bg-[var(--tc-accent)] text-white dark:text-[#003258]'
                : 'text-[var(--tc-text)] hover:bg-[var(--tc-surface-2)]'
            }`}
          >
            <Icon className="h-4 w-4" aria-hidden="true" />
            {label}
          </button>
        )
      })}
    </div>
  )
}
