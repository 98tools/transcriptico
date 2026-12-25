import type { Plugin } from 'vite'

const SEEN_PATCH = 'var seen = (window.__transcripticoMfCssSeen ??= {})'
const APPEND_HOOK = 'document.head.appendChild(element);'
const TAGGED_APPEND =
  'element.setAttribute("data-transcriptico-mf","");document.head.appendChild(element);'

export function federationCssLifecycle(): Plugin {
  return {
    name: 'federation-css-lifecycle',
    apply: 'build',
    generateBundle(_options, bundle) {
      let patchedRemoteEntry = false

      for (const item of Object.values(bundle)) {
        if (item.type !== 'chunk' || !item.fileName.includes('remoteEntry.js')) continue

        patchedRemoteEntry = true
        let code = item.code

        const seenPatched = /\b(?:var|const) seen = \{\}/.test(code)
        if (!seenPatched) {
          throw new Error(
            '[federation-css-lifecycle] Could not find federation CSS seen cache in remoteEntry.js. ' +
              'The @originjs/vite-plugin-federation output format may have changed.',
          )
        }

        code = code.replace(/\b(?:var|const) seen = \{\}/, SEEN_PATCH)
        if (!code.includes('__transcripticoMfCssSeen')) {
          throw new Error('[federation-css-lifecycle] Failed to patch federation CSS seen cache.')
        }

        if (!code.includes(APPEND_HOOK)) {
          throw new Error(
            '[federation-css-lifecycle] Expected federation CSS append hook in remoteEntry.js.',
          )
        }

        code = code.replace(APPEND_HOOK, TAGGED_APPEND)
        if (!code.includes('data-transcriptico-mf')) {
          throw new Error('[federation-css-lifecycle] Failed to tag federation CSS links.')
        }

        item.code = code
      }

      if (!patchedRemoteEntry) {
        throw new Error('[federation-css-lifecycle] remoteEntry.js was not emitted in the build output.')
      }
    },
  }
}
