import { api } from "@velx-us/backend/convex/_generated/api";
import { Link, Outlet, createFileRoute, useRouterState } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated, useQuery } from "convex/react";
import { useState } from "react";

import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";

export const Route = createFileRoute("/admin")({
  component: AdminRoute,
});

function AdminRoute() {
  const [showSignIn, setShowSignIn] = useState(false);
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  if (pathname !== "/admin") {
    return <Outlet />;
  }

  return (
    <>
      <Authenticated>
        <AdminAuthed />
      </Authenticated>

      <Unauthenticated>
        <PageShell>
          <AtmosCard
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
            contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
          >
            <div>
              <h1 className="[font-family:var(--font-display)] text-3xl text-foreground">
                Admin access
              </h1>
              <p className="mt-2 text-sm text-muted-foreground">Sign in to manage short links.</p>
            </div>
            {showSignIn ? (
              <SignInForm onSwitchToSignUp={() => setShowSignIn(false)} />
            ) : (
              <SignUpForm onSwitchToSignIn={() => setShowSignIn(true)} />
            )}
          </AtmosCard>
        </PageShell>
      </Unauthenticated>

      <AuthLoading>
        <PageShell>
          <AtmosCard
            subtle
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
          >
            <p className="text-sm text-muted-foreground">Loading...</p>
          </AtmosCard>
        </PageShell>
      </AuthLoading>
    </>
  );
}

function AdminAuthed() {
  const isAdmin = useQuery(api.admins.isAdmin);
  const hasAnyAdmin = useQuery(api.admins.hasAnyAdmin);

  if (isAdmin === false) {
    return (
      <PageShell>
        <AtmosCard
          subtle
          className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
        >
          <h1 className="[font-family:var(--font-display)] text-3xl text-foreground">
            Admin access
          </h1>
          <p className="mt-2 text-sm text-muted-foreground">
            {hasAnyAdmin ? "You do not have admin privileges." : "No admin exists yet."}
          </p>
        </AtmosCard>
      </PageShell>
    );
  }

  if (isAdmin === undefined) {
    return (
      <PageShell>
        <AtmosCard
          subtle
          className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
        >
          <p className="text-sm text-muted-foreground">Loading...</p>
        </AtmosCard>
      </PageShell>
    );
  }

  return (
    <PageShell maxWidthClassName="max-w-7xl">
      <AtmosCard
        className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out mb-6 p-6 sm:p-8"
        contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
      >
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div>
            <p className="text-xs font-semibold tracking-[0.12em] text-[var(--app-highlight-cyan)] sm:tracking-[0.2em]">
              Admin
            </p>
            <h1 className="[font-family:var(--font-display)] mt-2 text-3xl text-foreground">
              Control center
            </h1>
            <p className="mt-2 max-w-xl text-sm text-muted-foreground">
              Overview of admin tools for links and uploads.
            </p>
          </div>
          <div className="flex items-center gap-3">
            <div className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border-emerald-300/30 bg-emerald-400/15 text-emerald-300">
              Active
            </div>
          </div>
        </div>
      </AtmosCard>

      <div className="grid gap-4 sm:grid-cols-2">
        <article className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
          <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground">Links</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Create and maintain redirect paths for all users.
          </p>
          <Link
            className="mt-4 inline-flex border border-[var(--app-soft-border)] bg-background/40 px-3 py-1.5 text-xs font-semibold tracking-[0.08em] text-foreground hover:border-primary hover:text-primary"
            to="/admin/links"
          >
            Open links panel
          </Link>
        </article>
        <article className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
          <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground">Images</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Review and delete uploaded media across users.
          </p>
          <Link
            className="mt-4 inline-flex border border-[var(--app-soft-border)] bg-background/40 px-3 py-1.5 text-xs font-semibold tracking-[0.08em] text-foreground hover:border-primary hover:text-primary"
            to="/admin/images"
          >
            Open images panel
          </Link>
        </article>
      </div>
    </PageShell>
  );
}
