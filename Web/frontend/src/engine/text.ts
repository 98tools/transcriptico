export type AsrWord = {
  text: string
  start?: number
  end?: number
  join?: boolean
}

export function joinWords(words: AsrWord[]): string {
  let out = ''
  for (const w of words) {
    if (w.text === '\n' || w.text === '\n\n') {
      out += w.text
      continue
    }
    if (out && !w.join && !out.endsWith('\n') && !out.endsWith(' ')) out += ' '
    out += w.text
  }
  return out
}

export function appendText(dst: string, piece: string): string {
  if (!piece) return dst
  if (!dst || piece.startsWith('\n') || dst.endsWith('\n') || dst.endsWith(' ')) return dst + piece
  return `${dst} ${piece}`
}

export type SessionEvent =
  | { type: 'commit'; words: AsrWord[] }
  | { type: 'replace'; words: AsrWord[] }
  | { type: 'partial'; open: AsrWord[]; tail: AsrWord[] }
  | { type: 'language'; lang: string }
  | { type: 'eou'; at: number; p: number }
