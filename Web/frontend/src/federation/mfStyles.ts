import { useLayoutEffect } from 'react'

declare global {
  interface Window {
    __transcripticoMfCssSeen?: Record<string, boolean>
    __transcripticoMfCssUrls?: string[]
  }
}

const ROOT_ATTR = 'data-transcriptico-mf-root'
const CSS_ATTR = 'data-transcriptico-mf'

export function transcripticoMfRootProps() {
  return { [ROOT_ATTR]: '' } as const
}

function rememberCssUrls(links: NodeListOf<Element>): void {
  const urls = Array.from(links)
    .map((link) => (link as HTMLLinkElement).href)
    .filter(Boolean)

  if (urls.length > 0) {
    window.__transcripticoMfCssUrls = urls
  }
}

function appendCssLinksToHead(): void {
  document.querySelectorAll(`link[${CSS_ATTR}]`).forEach((link) => {
    document.head.appendChild(link)
  })
}

function restoreCssLinksFromCache(): void {
  const cachedUrls = window.__transcripticoMfCssUrls ?? []
  if (cachedUrls.length === 0) return

  for (const href of cachedUrls) {
    const existing = Array.from(document.querySelectorAll(`link[${CSS_ATTR}]`)).some(
      (link) => (link as HTMLLinkElement).href === href,
    )
    if (existing) continue

    const link = document.createElement('link')
    link.rel = 'stylesheet'
    link.href = href
    link.setAttribute(CSS_ATTR, '')
    document.head.appendChild(link)
  }
}

function ensureMfStylesPresent(): void {
  const taggedLinks = document.querySelectorAll(`link[${CSS_ATTR}]`)
  if (taggedLinks.length > 0) {
    rememberCssUrls(taggedLinks)
    appendCssLinksToHead()
    return
  }

  restoreCssLinksFromCache()
}

function scheduleCssCleanup(): void {
  queueMicrotask(() => {
    requestAnimationFrame(() => {
      if (document.querySelector(`[${ROOT_ATTR}]`)) return

      const links = document.querySelectorAll(`link[${CSS_ATTR}]`)
      rememberCssUrls(links)
      links.forEach((el) => el.remove())
      delete window.__transcripticoMfCssSeen
    })
  })
}

export function useMfStylesLifecycle(): void {
  useLayoutEffect(() => {
    ensureMfStylesPresent()

    return scheduleCssCleanup
  }, [])
}
