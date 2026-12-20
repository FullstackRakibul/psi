// Commit graph layout: a pure function from commits (topological order,
// children first) to one row of lane lines per commit. No DOM, no Vue, so it can
// be tested with plain `node`.
//
// Each column waits for one commit id. A commit takes the column that waits
// for it (or a free one), every other column waiting for it joins it with a
// curve in the top half, its first parent takes its column in the bottom half,
// and each further parent (a merge) curves out to a column of its own.

export interface LaneCommit { id: string; parents: string[] }

/** y positions inside a row: top edge, middle (the dot), bottom edge. */
export type Y = 0 | 1 | 2

/** One line in a row: from (column, y) to (column, y), in lane colour `color`. */
export type Seg = [fromCol: number, fromY: Y, toCol: number, toY: Y, color: number]

export interface LaneRow {
  /** Column of the commit's dot. */
  col: number
  /** Colour index of the commit's lane. */
  color: number
  /** Columns this row draws in (dot and lines). */
  width: number
  segs: Seg[]
}

export function lanes(commits: readonly LaneCommit[]): LaneRow[] {
  const waits: (string | null)[] = [] // commit id each column waits for
  const colour: number[] = [] // colour index per column
  let nextColour = 0
  const take = (id: string): number => {
    let k = waits.indexOf(null)
    if (k < 0) k = waits.length
    waits[k] = id
    colour[k] = nextColour++
    return k
  }
  const rows: LaneRow[] = new Array(commits.length)

  for (let r = 0; r < commits.length; r++) {
    const c = commits[r]
    const segs: Seg[] = []
    let col = waits.indexOf(c.id)
    const hasChild = col >= 0
    if (!hasChild) col = take(c.id)
    const color = colour[col]

    // Top half: lines coming down from the row above.
    for (let i = 0; i < waits.length; i++) {
      const w = waits[i]
      if (w === null) continue
      if (i === col) { if (hasChild) segs.push([i, 0, i, 1, colour[i]]) }
      else if (w === c.id) { segs.push([i, 0, col, 1, colour[i]]); waits[i] = null } // a branch point: this column ends here
      else segs.push([i, 0, i, 2, colour[i]]) // passes straight through
    }

    // Bottom half: lines going down to the parents.
    const [first, ...rest] = c.parents
    if (first === undefined) waits[col] = null
    else { waits[col] = first; segs.push([col, 1, col, 2, color]) }
    for (const p of rest) {
      let k = waits.indexOf(p)
      if (k < 0) k = take(p)
      segs.push([col, 1, k, 2, colour[k]])
    }
    while (waits.length && waits[waits.length - 1] === null) waits.pop()

    let width = col + 1
    for (const s of segs) width = Math.max(width, s[0] + 1, s[2] + 1)
    rows[r] = { col, color, width, segs }
  }
  return rows
}

/** SVG path for one segment. Straight when it stays in its column, else an S curve. */
export function segPath(s: Seg, x: (col: number) => number, y: (pos: Y) => number): string {
  const [c1, y1, c2, y2] = s
  const ax = x(c1), ay = y(y1), bx = x(c2), by = y(y2)
  if (c1 === c2) return `M${ax} ${ay}V${by}`
  const m = (ay + by) / 2
  return `M${ax} ${ay}C${ax} ${m} ${bx} ${m} ${bx} ${by}`
}
