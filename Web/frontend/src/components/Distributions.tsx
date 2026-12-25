import { DISTRIBUTIONS, RELEASES_URL } from '../lib/distributions'
import { PlatformIcon } from './PlatformIcon'

export function Distributions() {
  return (
    <div className="mt-8">
      <p className="m-0 text-[13px] text-[#6b6b66] dark:text-[#a3a39d]">Also available for</p>
      <div className="mt-2 flex flex-wrap gap-x-4 gap-y-2">
        {DISTRIBUTIONS.map((item) => (
          <a
            key={item.id}
            href={RELEASES_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1.5 text-[13px] text-[#2f6fde] dark:text-[#6b9cf0]"
          >
            <PlatformIcon platform={item.platform} />
            {item.label}
          </a>
        ))}
      </div>
    </div>
  )
}
