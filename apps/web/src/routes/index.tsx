import { Container, PageHeading } from "@/components/layout/surface";
import { createFileRoute } from "@tanstack/react-router";
import DrawingDemo from "@/components/drawing-demo";
import { buttonVariants } from "@/components/ui/button";
import { site } from "@/lib/site";
import { ArrowRight, ArrowUpRight, Camera, Highlighter, MousePointer2 } from "lucide-react";

export const Route = createFileRoute("/")({ component: HomeComponent });

function HomeComponent() {
  return (
    <main className="min-w-0 bg-background text-foreground">
      <section>
        <Container className="pb-20 pt-16 sm:pt-24">
          <PageHeading className="max-w-4xl text-[clamp(3.3rem,8vw,6.5rem)] leading-[1.02] tracking-[-0.065em] sm:text-[clamp(3.3rem,8vw,6.5rem)]">
            Draw on
            <br />
            <span className="text-primary">your screen.</span>
          </PageHeading>
          <div className="mt-8 flex flex-col justify-between gap-8 sm:flex-row sm:items-end">
            <p className="max-w-md text-lg leading-relaxed text-white/60">
              Pens, highlighters, and shapes over any app. For Linux and Windows.
            </p>
            <a
              href="#get-started"
              className={buttonVariants({ size: "lg", className: "w-fit gap-8" })}
            >
              Get started <ArrowRight size={20} />
            </a>
          </div>
          <DrawingDemo />
        </Container>
      </section>

      <section id="features" className="scroll-mt-8 border-y border-white/10">
        <Container className="grid gap-10 py-16 md:grid-cols-3 md:gap-12">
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
        </Container>
      </section>

      <section id="get-started" className="scroll-mt-8">
        <Container className="grid gap-10 py-20 sm:py-24 md:grid-cols-2 md:gap-20">
          <div>
            <h2 className="text-4xl font-medium tracking-tight sm:text-5xl">Get Velx</h2>
            <p className="mt-5 max-w-sm leading-7 text-white/55">
              Build from source using the setup guide for your platform.
            </p>
          </div>
          <div className="divide-y divide-white/10 border-y border-white/10">
            <a
              href={`${site.guideUrl}#setup`}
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
              href={`${site.guideUrl}#requirements`}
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
        </Container>
      </section>
    </main>
  );
}
