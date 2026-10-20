import { createFileRoute, Link } from "@tanstack/react-router";
import {
  ArrowDown,
  ArrowRight,
  ArrowUpRight,
  Camera,
  Highlighter,
  MousePointer2,
  PenLine,
  Trash2,
  Undo2,
} from "lucide-react";
import { useRef, useState } from "react";
import type { PointerEvent } from "react";

export const Route = createFileRoute("/")({ component: HomeComponent });

const sourceUrl = "https://forgejo.disilla.org/chrono/drawbeam";
const guideUrl = `${sourceUrl}/src/branch/main/docs/guide.md`;
const colors = ["#dfff00", "#57dfca", "#ff829e"];
type Stroke = { color: string; points: string };

function DrawingDemo() {
  const [color, setColor] = useState("#dfff00");
  const [strokes, setStrokes] = useState<Stroke[]>([]);
  const activePointer = useRef<number | null>(null);

  function point(event: PointerEvent<SVGSVGElement>) {
    const bounds = event.currentTarget.getBoundingClientRect();
    return `${((event.clientX - bounds.left) / bounds.width) * 800},${((event.clientY - bounds.top) / bounds.height) * 460}`;
  }

  return (
    <div className="relative mt-16 overflow-hidden rounded-2xl border border-white/15 bg-[#111313] shadow-2xl sm:mt-20">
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
            className="flex items-center gap-1 rounded-xl border border-white/15 bg-[#222525] p-2 shadow-xl"
            role="toolbar"
            aria-label="Drawing demo tools"
          >
            <span className="mr-1 rounded-lg bg-primary p-2 text-black" title="Pen">
              <PenLine size={18} />
            </span>
            {colors.map((value, index) => (
              <button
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
              </button>
            ))}
            <span className="mx-1 h-6 w-px bg-white/15" />
            <button
              type="button"
              aria-label="Undo demo stroke"
              disabled={!strokes.length}
              onClick={() => setStrokes((previous) => previous.slice(0, -1))}
              className="rounded-lg p-2 text-white/75 hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-30"
            >
              <Undo2 size={18} />
            </button>
            <button
              type="button"
              aria-label="Clear demo"
              disabled={!strokes.length}
              onClick={() => setStrokes([])}
              className="rounded-lg p-2 text-white/75 hover:bg-white/10 focus-visible:outline-2 focus-visible:outline-primary disabled:opacity-30"
            >
              <Trash2 size={18} />
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

function HomeComponent() {
  return (
    <main className="min-w-0 bg-[#0b0d0d] text-[#f3f4ef]">
      <header className="mx-auto flex max-w-6xl items-center justify-between gap-4 px-6 py-6 sm:px-10">
        <a
          href="#"
          className="flex items-center gap-2.5 text-2xl font-semibold tracking-tight"
          aria-label="Velx home"
        >
          <PenLine className="text-primary" size={25} />
          Velx<span className="text-primary">.</span>
        </a>
        <nav
          aria-label="Main navigation"
          className="flex items-center gap-5 text-sm text-white/65 sm:gap-8"
        >
          <a href="#features" className="hidden hover:text-white sm:block">
            Features
          </a>
          <a href={guideUrl} className="hover:text-white">
            Guide
          </a>
          <a
            href="#get-started"
            className="rounded-full border border-white/20 px-4 py-2 text-white transition hover:border-primary hover:text-primary"
          >
            Get Velx <ArrowDown className="ml-1 inline" size={14} />
          </a>
        </nav>
      </header>

      <section className="mx-auto max-w-6xl px-6 pb-20 pt-16 sm:px-10 sm:pt-24">
        <h1 className="max-w-4xl text-[clamp(3.3rem,8vw,6.5rem)] font-semibold leading-[1.02] tracking-[-0.065em]">
          Draw on
          <br />
          <span className="text-primary">your screen.</span>
        </h1>
        <div className="mt-8 flex flex-col justify-between gap-8 sm:flex-row sm:items-end">
          <p className="max-w-md text-lg leading-relaxed text-white/60">
            Pens, highlighters, and shapes over any app. For Linux and Windows.
          </p>
          <a
            href="#get-started"
            className="inline-flex w-fit shrink-0 items-center gap-8 rounded-full bg-primary px-6 py-4 font-semibold text-black transition hover:bg-[#edff8a]"
          >
            Get started <ArrowRight size={20} />
          </a>
        </div>
        <DrawingDemo />
      </section>

      <section id="features" className="scroll-mt-8 border-y border-white/10">
        <div className="mx-auto grid max-w-6xl gap-10 px-6 py-16 sm:px-10 md:grid-cols-3 md:gap-12">
          {[
            {
              icon: Highlighter,
              title: "Draw and highlight",
              text: "Add freehand marks, arrows, shapes, and text. Choose your color and stroke size.",
            },
            {
              icon: MousePointer2,
              title: "Switch to Pointer",
              text: "Use the apps underneath without clearing your marks. Hide, undo, or clear marks from the toolbar.",
            },
            {
              icon: Camera,
              title: "Capture your marks",
              text: "Save a marked region as a PNG. Use a whiteboard background or set marks to fade.",
            },
          ].map(({ icon: Icon, title, text }) => (
            <article key={title}>
              <Icon size={25} className="mb-6 text-primary" strokeWidth={1.5} />
              <h2 className="text-xl font-medium tracking-tight">{title}</h2>
              <p className="mt-3 text-sm leading-7 text-white/55">{text}</p>
            </article>
          ))}
        </div>
      </section>

      <section
        id="get-started"
        className="mx-auto grid max-w-6xl scroll-mt-8 gap-10 px-6 py-20 sm:px-10 sm:py-24 md:grid-cols-[1fr_1fr] md:gap-20"
      >
        <div>
          <h2 className="text-4xl font-medium tracking-tight sm:text-5xl">Get Velx</h2>
          <p className="mt-5 max-w-sm leading-7 text-white/55">
            Build from source using the setup guide for your platform.
          </p>
          <a
            href={sourceUrl}
            className="mt-7 inline-flex items-center gap-2 text-sm text-primary hover:underline"
          >
            Browse the source <ArrowUpRight size={16} />
          </a>
        </div>
        <div className="divide-y divide-white/10 border-y border-white/10">
          <a
            href={`${guideUrl}#setup`}
            className="group flex items-center justify-between gap-6 py-7"
          >
            <div>
              <h3 className="text-xl font-medium">Linux</h3>
              <p className="mt-2 text-sm leading-6 text-white/50">
                GNOME 50 + companion extension for native Wayland,
                <br className="hidden lg:block" /> or X11 / XWayland. Vulkan required.
              </p>
            </div>
            <ArrowUpRight
              className="shrink-0 text-white/50 transition group-hover:text-primary"
              size={22}
            />
          </a>
          <a
            href={`${guideUrl}#requirements`}
            className="group flex items-center justify-between gap-6 py-7"
          >
            <div>
              <h3 className="text-xl font-medium">Windows</h3>
              <p className="mt-2 text-sm leading-6 text-white/50">
                Windows 10 or 11 with Direct3D 12.
                <br />
                Build with Rust and the MSVC toolchain.
              </p>
            </div>
            <ArrowUpRight
              className="shrink-0 text-white/50 transition group-hover:text-primary"
              size={22}
            />
          </a>
          <p className="py-5 text-xs leading-6 text-white/40">
            Native KDE, Sway, and Hyprland support is not implemented. See the guide for XWayland
            setup and platform requirements.
          </p>
        </div>
      </section>
      <footer className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-6 border-t border-white/10 px-6 py-7 text-sm sm:px-10">
        <span className="font-medium">Velx</span>
        <div className="flex gap-6 text-white/50">
          <a href={guideUrl} className="hover:text-white">
            Guide
          </a>
          <a href={sourceUrl} className="hover:text-white">
            Source
          </a>
          <Link to="/user" className="hover:text-white">
            Account
          </Link>
        </div>
      </footer>
    </main>
  );
}
