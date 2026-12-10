#!/usr/bin/env bun
// `bun scripts/icons.ts`: renders Hobel's 2B Holzhobel + heart-shaving SVGs from ../../assets/brand/ into public/
// via `rsvg-convert`: favicon.svg, favicon.ico (16 & 32), apple-touch-icon.png (180), icon-192.png, icon-512.png, and og.png.
import { execFileSync } from "node:child_process"
import { readFileSync, writeFileSync } from "node:fs"
import { join, resolve } from "node:path"

const root = resolve(import.meta.dirname, "..", "..")
const out = resolve(import.meta.dirname, "..", "public")
const markSvg = join(root, "assets", "brand", "hobel-mark.svg")

function ico(images: { png: Buffer; size: number }[]) {
  const header = 6 + 16 * images.length
  const buf = Buffer.alloc(header + images.reduce((n, i) => n + i.png.length, 0))
  buf.writeUInt16LE(1, 2)
  buf.writeUInt16LE(images.length, 4)
  let offset = header
  images.forEach(({ png, size }, k) => {
    const e = 6 + 16 * k
    buf[e] = size
    buf[e + 1] = size
    buf.writeUInt16LE(1, e + 4)
    buf.writeUInt16LE(32, e + 6)
    buf.writeUInt32LE(png.length, e + 8)
    buf.writeUInt32LE(offset, e + 12)
    png.copy(buf, offset)
    offset += png.length
  })
  return buf
}

writeFileSync(join(out, "favicon.svg"), readFileSync(markSvg))
for (const [name, size] of [["icon-512.png", "512"], ["icon-192.png", "192"], ["apple-touch-icon.png", "180"]] as const) {
  execFileSync("rsvg-convert", ["-w", size, "-h", size, markSvg, "-o", join(out, name)])
}
const p32 = execFileSync("rsvg-convert", ["-w", "32", "-h", "32", markSvg])
const p16 = execFileSync("rsvg-convert", ["-w", "16", "-h", "16", markSvg])
writeFileSync(join(out, "favicon.ico"), ico([{ size: 32, png: p32 }, { size: 16, png: p16 }]))
console.log(`Hobel 2B icons → ${out}`)

