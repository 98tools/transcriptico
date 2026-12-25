import { DISTRIBUTIONS, RELEASES_URL } from '../lib/distributions'

export function Distributions() {
  return (
    <p className="mt-8 text-[13px] text-[#6b6b66] dark:text-[#a3a39d]">
      Also available for{' '}
      {DISTRIBUTIONS.map((item, index) => (
        <span key={item.id}>
          {index > 0 ? (index === DISTRIBUTIONS.length - 1 ? ', and ' : ', ') : null}
          <a
            href={RELEASES_URL}
            target="_blank"
            rel="noopener noreferrer"
            className="text-[#2f6fde] dark:text-[#6b9cf0]"
          >
            {item.label}
          </a>
        </span>
      ))}
      .
    </p>
  )
}
