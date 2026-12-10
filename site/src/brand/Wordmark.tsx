import { useEffect, useRef, type CSSProperties } from "react"
import { attachTriggers, fadeSwap, glint } from "./motion"
import { HOBEL_MARK, WORDMARK, carveOrder, runs } from "./pixels"

const { glyphs, width, height } = WORDMARK
const first = glyphs[0]!
const carve = carveOrder(first.rows)

/** Hobel 2B Holzhobel + heart-shaving icon paired with HOBEL letters. */
export function Wordmark({ periodic = false }: { periodic?: boolean }) {
  const ref = useRef<HTMLSpanElement>(null)

  useEffect(() => {
    const box = ref.current
    if (!box) return
    const print = box.querySelector<SVGGElement>(".wordmark-hobel")!
    const light = glint([...box.querySelectorAll<SVGRectElement>(".wordmark-glint rect")].map(el => ({ el, order: Number(el.dataset.order) })))
    return attachTriggers(box, reduced => (reduced ? fadeSwap(print, lit => print.classList.toggle("is-lit", lit)) : light()), { periodic })
  }, [periodic])

  const markCols = 14
  const totalW = markCols + width

  return (
    <span ref={ref} className="wordmark" style={{ "--cells": totalW, aspectRatio: `${totalW} / ${height}` } as CSSProperties}>
      <svg viewBox={`0 0 ${totalW} ${height}`} aria-hidden="true" focusable="false">
        <svg x="0" y="0" width="11.5" height={height} viewBox="0 0 128 128">
          <g transform="translate(0,2)">
            <path d={HOBEL_MARK.left} fill="#F8FAFC" />
            <path d={HOBEL_MARK.right} fill="#F8FAFC" />
            <path d={HOBEL_MARK.heart} fill="none" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" strokeLinejoin="round" />
          </g>
          <rect x="13" y="96" width="102" height="12" rx="6" fill="#2A3140" />
          <rect x={HOBEL_MARK.railX} y="96" width={HOBEL_MARK.railW} height="12" rx="6" fill="currentColor" />
        </svg>
        <g transform={`translate(${markCols}, 0)`} shapeRendering="crispEdges">
          <g className="wordmark-hobel">
            {runs(first.rows, first.x).map(([x, y, w, h], i) => <rect key={i} x={x} y={y} width={w} height={h} />)}
            <g className="wordmark-glint">
              {carve.map(([x, y, order]) => (
                <rect key={`${x},${y}`} x={first.x + x} y={y} width={1} height={1} fillOpacity={0} data-order={order.toFixed(4)} />
              ))}
            </g>
          </g>
          {glyphs.slice(1).map(g => (
            <g key={g.char}>
              {runs(g.rows, g.x).map(([x, y, w, h], i) => <rect key={i} x={x} y={y} width={w} height={h} />)}
            </g>
          ))}
        </g>
      </svg>
    </span>
  )
}
