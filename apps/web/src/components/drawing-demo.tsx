import { PenLine, Trash2, Undo2 } from "lucide-react";
import { useRef, useState } from "react";
import type { PointerEvent } from "react";
import { Panel } from "@/components/layout/surface";
import { Button } from "@/components/ui/button";

const colors = ["#dfff00", "#57dfca", "#ff829e"];
type Stroke = { color: string; points: string };

export default function DrawingDemo() {
  const [color, setColor] = useState("#dfff00");
  const [strokes, setStrokes] = useState<Stroke[]>([]);
  const activePointer = useRef<number | null>(null);

  function point(event: PointerEvent<SVGSVGElement>) {
    const bounds = event.currentTarget.getBoundingClientRect();
    return `${((event.clientX - bounds.left) / bounds.width) * 800},${((event.clientY - bounds.top) / bounds.height) * 460}`;
  }

  return (
    <Panel aria-label="Drawing demo" className="mt-16 p-0 shadow-2xl sm:mt-20">
      <div className="border-b border-white/10 px-5 py-3 text-xs text-white/45">Drag to draw</div>
      <div className="relative aspect-[800/460]">
        <div
          className="pointer-events-none absolute inset-0 grid grid-cols-[1fr_1.4fr] gap-7 p-[7%] opacity-80"
          aria-hidden="true"
        >
          <div className="pt-6">
            <div className="mb-5 h-2 w-16 bg-white/20" />
            <div className="h-5 w-4/5 rounded-sm bg-white/20 sm:h-8" />
            <div className="mt-3 h-5 w-3/5 rounded-sm bg-white/20 sm:h-8" />
            <div className="mt-6 h-2 w-4/5 bg-white/10" />
            <div className="mt-3 h-2 w-3/5 bg-white/10" />
          </div>
          <div className="relative flex items-end justify-around gap-3 rounded-lg border border-white/10 bg-white/[0.02] px-6 pb-8 pt-10">
            {[35, 52, 42, 72, 62, 90].map((height, index) => (
              <div
                key={index}
                className="w-full rounded-t-sm bg-white/15"
                style={{ height: `${height}%` }}
              />
            ))}
          </div>
        </div>
        <svg
          viewBox="0 0 800 460"
          className="absolute inset-0 size-full touch-none cursor-crosshair"
          aria-label="Drawing demo. Drag to draw marks; use Undo or Clear demo to remove them."
          role="img"
          onPointerDown={(event) => {
            if (activePointer.current !== null || event.button !== 0) return;
            event.currentTarget.setPointerCapture(event.pointerId);
            activePointer.current = event.pointerId;
            const startPoint = point(event);
            setStrokes((previous) => [...previous, { color, points: startPoint }]);
          }}
          onPointerMove={(event) => {
            if (activePointer.current !== event.pointerId) return;
            const nextPoint = point(event);
            setStrokes((previous) =>
              previous.map((stroke, index) =>
                index === previous.length - 1
                  ? { ...stroke, points: `${stroke.points} ${nextPoint}` }
                  : stroke,
              ),
            );
          }}
          onPointerUp={() => {
            activePointer.current = null;
          }}
          onPointerCancel={() => {
            activePointer.current = null;
          }}
          onLostPointerCapture={() => {
            activePointer.current = null;
          }}
        >
          <g fill="none" strokeLinecap="round" strokeLinejoin="round">
            <path d="M 71 228 Q 167 241 307 225" stroke="#dfff00" strokeWidth="7" />
            <path
              d="M 615 109 C 670 77 745 106 736 158 C 730 197 672 199 642 178 C 611 157 622 124 651 109"
              stroke="#57dfca"
              strokeWidth="4"
            />
            <path
              d="M 426 300 Q 474 248 539 238 M 519 232 L 544 237 L 533 258"
              stroke="#ff829e"
              strokeWidth="4"
            />
            {strokes.map((stroke, index) => (
              <polyline key={index} points={stroke.points} stroke={stroke.color} strokeWidth="4" />
            ))}
          </g>
        </svg>
        <div className="absolute inset-x-0 bottom-5 flex justify-center px-3">
          <div
            className="flex items-center gap-1 rounded-xl border border-white/15 bg-popover p-2 shadow-xl"
            role="toolbar"
            aria-label="Drawing demo tools"
          >
            <span className="mr-1 rounded-lg bg-primary p-2 text-black" title="Pen">
              <PenLine size={18} />
            </span>
            {colors.map((value, index) => (
              <Button
                variant="ghost"
                size="icon-sm"
                key={value}
                type="button"
                aria-label={`${["Lime", "Teal", "Pink"][index]} ink`}
                aria-pressed={color === value}
                onClick={() => setColor(value)}
                className="grid size-9 place-items-center rounded-lg outline-offset-2 hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-primary"
              >
                <span
                  className={`size-4 rounded-full ${color === value ? "ring-2 ring-white ring-offset-3 ring-offset-[#222525]" : ""}`}
                  style={{ backgroundColor: value }}
                />
              </Button>
            ))}
            <span className="mx-1 h-6 w-px bg-white/15" />
            <Button
              variant="ghost"
              size="icon-sm"
              type="button"
              aria-label="Undo demo stroke"
              disabled={!strokes.length}
              onClick={() => setStrokes((previous) => previous.slice(0, -1))}
              className="rounded-lg p-2 text-white/75 hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-30"
            >
              <Undo2 size={18} />
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              type="button"
              aria-label="Clear demo"
              disabled={!strokes.length}
              onClick={() => setStrokes([])}
              className="rounded-lg p-2 text-white/75 hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-30"
            >
              <Trash2 size={18} />
            </Button>
          </div>
        </div>
      </div>
    </Panel>
  );
}
