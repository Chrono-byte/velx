import { createFileRoute } from "@tanstack/react-router";
import { api } from "@velx-us/backend/convex/_generated/api";
import { useQuery } from "convex/react";

export const Route = createFileRoute("/")({
  component: HomeComponent,
});

function HomeComponent() {
  const healthCheck = useQuery(api.healthCheck.get);
  const statusLabel =
    healthCheck === undefined ? "Checking..." : healthCheck === "OK" ? "Connected" : "Error";
  const statusColor = healthCheck === "OK" ? "text-primary" : "text-muted-foreground";

  return (
    <main className="min-h-screen">
      <div className="mx-auto grid min-h-screen w-full max-w-6xl grid-rows-[1fr_auto] px-6 pb-6 pt-8">
        <section className="grid items-center">
          <div className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out">
            <p className={`text-xs font-semibold uppercase tracking-[0.14em] ${statusColor}`}>
              {statusLabel}
            </p>
            <h1 className="font-display mt-6 max-w-4xl text-[clamp(4rem,14vw,8rem)] leading-[0.86] text-foreground">
              stuff made short
            </h1>
            <p className="mt-5 max-w-md text-2xl text-muted-foreground sm:text-[1.8rem]">
              silly, short, links
            </p>
          </div>
        </section>

        <footer className="mt-14 flex flex-wrap items-center justify-between gap-5 border-t border-(--app-soft-border) pt-4 text-sm">
          <p className="text-muted-foreground">free &amp; oss</p>
          <div className="flex flex-wrap items-center gap-5">
            <a
              className="text-muted-foreground hover:text-foreground"
              href="https://forgejo.disilla.org/chrono/velx-us"
              rel="noreferrer"
              target="_blank"
            >
              forgejo
            </a>
          </div>
        </footer>
      </div>
    </main>
  );
}
