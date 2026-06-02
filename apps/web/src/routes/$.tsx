import { api } from "@velx-us/backend/convex/_generated/api";
import { createFileRoute, Link, useRouterState } from "@tanstack/react-router";
import { useQuery } from "convex/react";
import { useEffect, useMemo, useState } from "react";

import Loader from "@/components/loader";

const RESERVED_FOLDERS = new Set(["api", "admin", "user", "dashboard", "favicon.ico"]);
const SEGMENT_PATTERN = /^[a-z0-9-]+$/;

function normalizeSegment(value: string): string | null {
  try {
    const decoded = decodeURIComponent(value).toLowerCase().trim();
    return decoded || null;
  } catch {
    return null;
  }
}

export const Route = createFileRoute("/$")({
  component: ShortLinkRoute,
});

function ShortLinkRoute() {
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  const routeState = useMemo(() => {
    const rawSegments = pathname.split("/").filter(Boolean);
    const normalized = rawSegments.map((segment) => normalizeSegment(segment));

    if (normalized.some((segment) => !segment)) {
      return { folders: [], slug: "", valid: false };
    }

    const segments = normalized as string[];
    if (segments.length < 2) {
      return { folders: [], slug: "", valid: false };
    }

    const slug = segments.at(-1);
    const folders = segments.slice(0, -1);
    const firstFolder = folders[0];

    if (
      !slug ||
      !firstFolder ||
      RESERVED_FOLDERS.has(firstFolder) ||
      !folders.every((folder) => SEGMENT_PATTERN.test(folder)) ||
      !SEGMENT_PATTERN.test(slug)
    ) {
      return { folders: [], slug: "", valid: false };
    }

    return { folders, slug, valid: true };
  }, [pathname]);

  const result = useQuery(api.links.resolve, {
    folders: routeState.valid ? routeState.folders : [],
    slug: routeState.valid ? routeState.slug : "",
  });

  useEffect(() => {
    if (result?.destinationUrl) {
      window.location.replace(result.destinationUrl);
    }
  }, [result]);

  // Prevent a brief 'Not found' flash when navigating. When the pathname
  // changes we show a loader for a short grace period while the query
  // revalidates. This avoids rendering the Not Found UI briefly when
  // a stale `null` result is returned before the fresh query resolves.
  const [showLoader, setShowLoader] = useState(true);
  useEffect(() => {
    setShowLoader(true);
    const t = setTimeout(() => setShowLoader(false), 250);
    return () => clearTimeout(t);
  }, [pathname]);

  // Show the loader while the route is being validated or the query is pending.
  // Also honor the transient showLoader flag so we don't flash Not Found.
  if (showLoader || result === undefined) {
    return (
      <main className="mx-auto w-full max-w-4xl px-6 py-12">
        <section className="rounded-[28px] border border-white/10 bg-[#0d1526]/90 p-8 shadow-[0_20px_60px_rgba(5,10,20,0.55)]">
          <Loader />
        </section>
      </main>
    );
  }

  return (
    <main className="mx-auto w-full max-w-4xl px-6 py-12">
      <section className="relative overflow-hidden rounded-[28px] border border-white/10 bg-linear-to-br from-[#0f172a] via-[#101c33] to-[#0b1220] p-8 shadow-[0_25px_80px_rgba(5,10,20,0.6)]">
        <div className="pointer-events-none absolute -top-24 right-0 h-56 w-56 rounded-full bg-[#ff4655]/20 blur-3xl" />
        <div className="pointer-events-none absolute -bottom-24 left-0 h-56 w-56 rounded-full bg-[#22d3ee]/20 blur-3xl" />
        <h1 className="relative z-10 text-2xl font-semibold text-slate-100">Not found</h1>
        <p className="relative z-10 mt-2 text-sm text-slate-300">
          We couldn&apos;t resolve that short link.
        </p>
        <div className="mt-6">
          <Link
            className="inline-flex items-center justify-center rounded-full bg-[#ff4655] px-5 py-2 text-sm font-semibold uppercase tracking-wide text-white shadow-[0_12px_30px_rgba(255,70,85,0.35)] transition hover:-translate-y-0.5"
            to="/"
          >
            Back home
          </Link>
        </div>
      </section>
    </main>
  );
}
