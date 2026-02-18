import { Link, createFileRoute } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated, useQuery } from "convex/react";
import { useState } from "react";

import { api } from "@velx-us/backend/convex/_generated/api";
import { AdminPanel } from "@/components/admin-panel";
import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";

export const Route = createFileRoute("/admin/images")({
  component: AdminImagesRoute,
});

function AdminImagesRoute() {
  const [showSignIn, setShowSignIn] = useState(false);

  return (
    <>
      <Authenticated>
        <AdminImagesAuthed />
      </Authenticated>
      <Unauthenticated>
        <PageShell>
          <AtmosCard
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
            contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
          >
            <div>
              <h1 className="[font-family:var(--font-display)] text-3xl text-foreground">
                Admin images
              </h1>
              <p className="mt-2 text-sm text-muted-foreground">Sign in to manage uploads.</p>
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

function AdminImagesAuthed() {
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
              Images panel
            </h1>
          </div>
          <div className="flex flex-wrap gap-2">
            <Link
              className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
              to="/admin"
            >
              Overview
            </Link>
            <Link
              className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
              to="/admin/links"
            >
              Links
            </Link>
            <Link
              className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border-primary/60 text-primary"
              to="/admin/images"
            >
              Images
            </Link>
          </div>
        </div>
      </AtmosCard>
      <AdminPanel section="images" />
    </PageShell>
  );
}
