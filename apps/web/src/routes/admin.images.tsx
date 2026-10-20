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
        <PageShell maxWidthClassName="max-w-lg">
          <AtmosCard className="p-8">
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
          <AtmosCard subtle className="p-8">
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
        <AtmosCard subtle className="p-8">
          <h1 className="font-semibold tracking-tight text-3xl text-foreground">Admin access</h1>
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
        <AtmosCard subtle className="p-8">
          <p className="text-sm text-muted-foreground">Loading...</p>
        </AtmosCard>
      </PageShell>
    );
  }

  return (
    <PageShell maxWidthClassName="max-w-7xl">
      <AtmosCard className="mb-6 p-6 sm:p-8">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <h1 className="font-semibold tracking-tight text-3xl text-foreground">Images</h1>
          <div className="flex flex-wrap gap-2">
            <Link
              className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
              to="/admin"
            >
              Overview
            </Link>
            <Link
              className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
              to="/admin/links"
            >
              Links
            </Link>
            <Link
              className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-primary"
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
