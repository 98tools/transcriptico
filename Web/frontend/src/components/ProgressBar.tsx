export function ProgressBar({ value }: { value: number | null }) {
  const width = value == null ? 35 : Math.max(4, Math.min(100, Math.round(value * 100)))
  return (
    <div className="h-1.5 overflow-hidden rounded-full bg-zinc-200 dark:bg-zinc-800">
      <div
        className={`h-full rounded-full bg-teal-500 ${value == null ? 'animate-pulse' : ''}`}
        style={{ width: `${width}%` }}
      />
    </div>
  )
}
