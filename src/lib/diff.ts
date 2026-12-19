import type { DiffLine } from './types'

/** Line diff (LCS). Used for permission previews and by the browser mock. */
export function lineDiff(a: string, b: string): DiffLine[] {
  const A = a.split('\n'), B = b.split('\n'), n = A.length, m = B.length
  const dp = Array.from({ length: n + 1 }, () => new Uint16Array(m + 1))
  for (let i = n - 1; i >= 0; i--)
    for (let j = m - 1; j >= 0; j--)
      dp[i][j] = A[i] === B[j] ? dp[i + 1][j + 1] + 1 : Math.max(dp[i + 1][j], dp[i][j + 1])
  const out: DiffLine[] = []
  let i = 0, j = 0
  while (i < n && j < m) {
    if (A[i] === B[j]) { out.push({ kind: ' ', old: i + 1, new: j + 1, text: A[i] }); i++; j++ }
    else if (dp[i + 1][j] >= dp[i][j + 1]) { out.push({ kind: '-', old: i + 1, new: null, text: A[i] }); i++ }
    else { out.push({ kind: '+', old: null, new: j + 1, text: B[j] }); j++ }
  }
  while (i < n) { out.push({ kind: '-', old: i + 1, new: null, text: A[i] }); i++ }
  while (j < m) { out.push({ kind: '+', old: null, new: j + 1, text: B[j] }); j++ }
  return out
}

export const stats = (d: DiffLine[]) => ({
  added: d.filter(l => l.kind === '+').length,
  deleted: d.filter(l => l.kind === '-').length,
})

export function ago(ms: number): string {
  const s = (Date.now() - ms) / 1000
  if (s < 60) return 'now'
  if (s < 3600) return `${Math.floor(s / 60)} min ago`
  if (s < 86400) return `${Math.floor(s / 3600)} h ago`
  if (s < 86400 * 30) return `${Math.floor(s / 86400)} d ago`
  if (s < 86400 * 365) return `${Math.floor(s / 86400 / 30)} mo ago`
  return `${Math.floor(s / 86400 / 365)} y ago`
}
