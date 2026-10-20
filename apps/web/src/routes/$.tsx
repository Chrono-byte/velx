import { api } from "@velx-us/backend/convex/_generated/api";
import { createFileRoute, Link, useRouterState } from "@tanstack/react-router";
import { useQuery } from "convex/react";
import { useEffect, useMemo, useState } from "react";

import Loader from "@/components/loader";
import { AtmosCard, PageShell } from "@/components/layout/surface";
import { buttonVariants } from "@/components/ui/button";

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
      <PageShell maxWidthClassName="max-w-4xl">
        <AtmosCard className="p-8">
          <Loader />
        </AtmosCard>
      </PageShell>
    );
  }

  return (
    <PageShell maxWidthClassName="max-w-4xl">
      <AtmosCard className="p-8">
        <h1 className="text-3xl font-semibold tracking-tight text-foreground">Not found</h1>
        <p className="mt-3 text-sm text-muted-foreground">
          We couldn&apos;t resolve that short link.
        </p>
        <div className="mt-6">
          <Link className={buttonVariants()} to="/">
            Back home
          </Link>
        </div>
      </AtmosCard>
    </PageShell>
  );
}
