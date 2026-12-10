// HOBEL on the 11-row pixel grid: 2-pixel stems, notched corners, fitted one clear pixel apart,
// plus the canonical 2B Holzhobel + heart-shaving vector paths for the mark and favicons.

export type Grid = readonly string[]
const grid = (s: string): Grid => s.trim().split("\n").map(row => row.trim())

const GLYPHS: Record<string, Grid> = {
  H: grid(`
##...##
##...##
##...##
##...##
#######
#######
##...##
##...##
##...##
##...##
##...##`),
  O: grid(`
.#####.
#######
##...##
##...##
##...##
##...##
##...##
##...##
##...##
#######
.#####.`),
  B: grid(`
######.
#######
##...##
##...##
######.
######.
##...##
##...##
##...##
#######
######.`),
  E: grid(`
######
######
##....
##....
#####.
#####.
##....
##....
##....
######
######`),
  L: grid(`
##....
##....
##....
##....
##....
##....
##....
##....
##....
######
######`),
}

export const CAP = 11

/** 16x16 pixel miniature of the split Holzhobel + heart shaving + bottom rail for tiny pixel renders. */
export const ICON16: Grid = grid(`
................
......##.##.....
.....#######....
.....#######....
...##.#####..###
..###..###..####
..##....#..####.
.###......####..
.####....#####..
.#####..######..
.####..#######..
................
.##############.
.##############.
................
................`)

/** Canonical 2B Holzhobel + fine single-stroke heart-shaving vector paths (128x128 viewBox). */
export const HOBEL_MARK = {
  left: "M 13.0 84.50 C 13.5 58.00, 21.8 31.50, 38.2 31.50 C 39.8 31.50, 40.3 33.30, 39.0 34.40 C 30.6 41.30, 30.2 51.50, 39.8 56.59 L 50.93 58.49 C 52.73 58.79, 53.23 60.59, 52.03 61.89 L 29.06 83.60 C 28.36 84.20, 27.56 84.50, 26.76 84.50 Z",
  right: "M 42.75 84.50 L 79.46 45.82 Q 81.61 31.50, 85.41 31.50 L 113.0 31.50 C 115.0 31.50, 115.6 34.10, 113.8 35.40 C 104.0 42.70, 98.5 49.00, 99.8 54.30 C 100.8 58.30, 107.2 61.00, 108.8 68.30 C 110.0 78.30, 108.2 82.30, 105.8 83.90 C 105.0 84.50, 104.0 84.50, 102.8 84.50 Z",
  heart: "M 34.76 84.50 L 79.55 37.08 A 10.00 10.00 0 0 0 64.50 23.95 A 10.00 10.00 0 0 0 49.45 37.08 L 58.33 46.46 A 2.80 2.80 0 0 0 62.39 46.46 L 65.97 42.69 A 4.00 4.00 0 1 0 59.31 41.48",
  railX: 33.8,
  railW: 81.2,
} as const

/** A pixel rectangle: x, y, width, height. */
export type Rect = readonly [number, number, number, number]
export interface Glyph { char: string; x: number; rows: Grid }

const ink = (rows: Grid) => rows.flatMap((row, y) => [...row].flatMap((c, x) => (c === "#" ? [[x, y] as const] : [])))

function fit(prev: Grid, at: number, next: Grid) {
  const a = ink(prev).map(([x, y]) => [x + at, y] as const), b = ink(next)
  let x = at + 1
  while (a.some(([ax, ay]) => b.some(([bx, by]) => Math.abs(bx + x - ax) <= 1 && Math.abs(by - ay) <= 1))) x++
  return x
}

export const WORDMARK = (() => {
  const glyphs: Glyph[] = []
  for (const char of "HOBEL") {
    const rows = GLYPHS[char]!
    const last = glyphs[glyphs.length - 1]
    glyphs.push({ char, x: last ? fit(last.rows, last.x, rows) : 0, rows })
  }
  const last = glyphs[glyphs.length - 1]!
  return { glyphs, width: last.x + last.rows[0]!.length, height: CAP }
})()

export function runs(rows: Grid, dx = 0, dy = 0): Rect[] {
  const out: Rect[] = []
  rows.forEach((row, y) => {
    for (let x = 0; x < row.length; x++) {
      if (row[x] !== "#") continue
      let end = x
      while (row[end] === "#") end++
      out.push([dx + x, dy + y, end - x, 1])
      x = end
    }
  })
  return out
}

/** H's carve order: left stem top to bottom, crossbar left to right, right stem top to bottom. */
export function carveOrder(rows: Grid): [number, number, number][] {
  const path = [[[1, .5], [1, 10.5]], [[1.5, 4.5], [5.5, 4.5]], [[5.5, .5], [5.5, 10.5]]] as const
  const lens = path.map(([a, b]) => Math.hypot(b[0] - a[0], b[1] - a[1]))
  const total = lens.reduce((s, l) => s + l, 0)
  return ink(rows).map(([x, y]) => {
    const c = [x + .5, y + .5] as const
    let best = Infinity, arc = 0, acc = 0
    path.forEach(([a, b], i) => {
      const dx = b[0] - a[0], dy = b[1] - a[1]
      const p = Math.max(0, Math.min(1, ((c[0] - a[0]) * dx + (c[1] - a[1]) * dy) / (dx * dx + dy * dy)))
      const d = Math.hypot(a[0] + dx * p - c[0], a[1] + dy * p - c[1])
      if (d < best - 1e-6) { best = d; arc = acc + p * lens[i]! }
      acc += lens[i]!
    })
    return [x, y, arc / total]
  })
}

export function oklch(l: number, c: number, hDeg: number): [number, number, number] {
  const h = (hDeg * Math.PI) / 180, a = c * Math.cos(h), b = c * Math.sin(h)
  const l_ = (l + .3963377774 * a + .2158037573 * b) ** 3
  const m_ = (l - .1055613458 * a - .0638541728 * b) ** 3
  const s_ = (l - .0894841775 * a - 1.291485548 * b) ** 3
  const lin = [
    4.0767416621 * l_ - 3.3077115913 * m_ + .2309699292 * s_,
    -1.2684380046 * l_ + 2.6097574011 * m_ - .3413193965 * s_,
    -.0041960863 * l_ - .7034186147 * m_ + 1.707614701 * s_,
  ]
  const gamma = (x: number) => { x = Math.min(1, Math.max(0, x)); return x <= .0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - .055 }
  return [gamma(lin[0]!), gamma(lin[1]!), gamma(lin[2]!)]
}

/** Hobel's Swiss red ink (`#ff2a2a`, `--ink` in tokens.css / site.css). */
export const INK: [number, number, number] = [.63, .25, 29]
export const HOT: [number, number, number] = [.94, .06, 29]
