import { api } from "@velx-us/backend/convex/_generated/api";
import { createFileRoute } from "@tanstack/react-router";
import { useQuery } from "convex/react";

export const Route = createFileRoute("/")({
  component: HomeComponent,
});

function HomeComponent() {
  const healthCheck = useQuery(api.healthCheck.get);
  const statusLabel =
    healthCheck === undefined ? "Checking..." : healthCheck === "OK" ? "Connected" : "Error";
  const statusColor = healthCheck === "OK" ? "text-emerald-300" : "text-primary";

  return (
    <main className="min-h-screen">
      <div className="mx-auto grid min-h-screen w-full max-w-6xl grid-rows-[1fr_auto] px-6 pb-6 pt-8">
        <section className="grid items-center gap-12 lg:grid-cols-[minmax(0,1fr)_minmax(0,480px)]">
          <div className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out">
            <p className={`text-xs font-semibold uppercase tracking-[0.14em] ${statusColor}`}>
              {statusLabel}
            </p>
            <h1 className="[font-family:var(--font-display)] mt-6 text-[clamp(4rem,14vw,8rem)] leading-[0.86] text-foreground">
              stuff
              <br />
              made
              <br />
              short
            </h1>
            <p className="mt-5 max-w-md text-[1.8rem] text-muted-foreground">silly, short, links</p>
            <div className="mt-8 flex flex-wrap gap-4 text-sm">
              <a className="text-primary underline decoration-primary/70 underline-offset-4">
                why?
              </a>
              <a className="text-primary underline decoration-primary/70 underline-offset-4">
                cause i could
              </a>
            </div>
          </div>

          {/*
          <div className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100 grid gap-4">
            <div className="border border-[var(--app-border)] bg-background/80">
              <div className="border-b border-primary bg-primary px-4 py-3 text-xs font-semibold uppercase tracking-[0.14em] text-primary-foreground">
                1 - manage links
              </div>
              <div className="p-4">
                <Link
                  className="font-mono text-base text-primary underline decoration-primary/70 underline-offset-4"
                  to="/admin"
                >
                  /admin -&gt; create and edit links
                </Link>
              </div>
            </div>

            <div className="border border-[var(--app-border)] bg-background/80">
              <div className="border-b border-primary bg-primary px-4 py-3 text-xs font-semibold uppercase tracking-[0.14em] text-primary-foreground">
                2 - auth dashboard
              </div>
              <div className="p-4">
                <Link
                  className="font-mono text-base text-primary underline decoration-primary/70 underline-offset-4"
                  to="/dashboard"
                >
                  /dashboard -&gt; sign in and view account
                </Link>
              </div>
            </div>
          </div>
          */}
        </section>

        <footer className="mt-14 flex flex-wrap items-center justify-between gap-5 border-t border-[var(--app-soft-border)] pt-4 text-sm">
          <p className="text-muted-foreground">free &amp; oss</p>
          <div className="flex flex-wrap items-center gap-5">
            {/*<a className="text-muted-foreground hover:text-foreground" href="/docs">
              Docs
            </a>*/}
            {/*<a className="text-muted-foreground hover:text-foreground" href="/privacy">
              Privacy
            </a>
            <a className="text-muted-foreground hover:text-foreground" href="/terms">
              Terms
            </a>*/}
            <a
              className="text-muted-foreground hover:text-foreground"
              href="https://forgejo.disilla.org/chrono"
              rel="noreferrer"
              target="_blank"
            >
              forgejo
            </a>
            <span className="border border-primary bg-primary px-2 py-0.5 text-[10px] font-semibold uppercase tracking-[0.12em] text-primary-foreground">
              coming soon
            </span>
          </div>
        </footer>
      </div>
    </main>
  );
}
