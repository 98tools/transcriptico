import { DISTRIBUTIONS, RELEASES_URL } from '../lib/distributions'
import { PlatformIcon } from './PlatformIcon'

export function Distributions() {
  return (
    <div className="mt-10 border-t border-[var(--tc-border)] pt-5">
      <p className="m-0 text-[12px] font-medium uppercase tracking-wide text-[var(--tc-muted)]">Also available for</p>
      <div className="mt-2 flex flex-wrap gap-2">
        {DISTRIBUTIONS.map((item) => (
          <a
            key={item.id}
            href={RELEASES_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 rounded-full border border-[var(--tc-border)] bg-[var(--tc-surface)] px-2.5 py-1 text-[12px] text-[var(--tc-text)] hover:border-[var(--tc-accent)] hover:text-[var(--tc-accent)]"
          >
            <PlatformIcon platform={item.platform} />
            {item.label}
          </a>
        ))}
      </div>
    </div>
  )
}
