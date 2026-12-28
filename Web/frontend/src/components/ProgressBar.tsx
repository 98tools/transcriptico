export function ProgressBar({ value }: { value: number | null }) {
  const width = value == null ? 35 : Math.max(4, Math.min(100, Math.round(value * 100)))
  return (
    <div className="h-1.5 overflow-hidden rounded-full bg-[var(--tc-surface-2)]">
      <div
        className={`h-full rounded-full bg-[var(--tc-accent)] ${value == null ? 'animate-pulse' : ''}`}
        style={{ width: `${width}%` }}
      />
    </div>
  )
}
