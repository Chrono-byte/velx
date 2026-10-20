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

function AdminAuthed() {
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
        <div>
          <h1 className="font-semibold tracking-tight text-3xl text-foreground">Admin</h1>
        </div>
      </AtmosCard>

      <div className="grid gap-4 sm:grid-cols-2">
        <article className="rounded-xl relative overflow-hidden border border-(--app-soft-border) bg-card p-5">
          <p className="text-xs font-semibold text-muted-foreground">Links</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Create and maintain redirect paths for all users.
          </p>
          <Link
            className="rounded-full mt-4 inline-flex border border-(--app-soft-border) bg-background/40 px-3 py-1.5 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
            to="/admin/links"
          >
            Manage links
          </Link>
        </article>
        <article className="rounded-xl relative overflow-hidden border border-(--app-soft-border) bg-card p-5">
          <p className="text-xs font-semibold text-muted-foreground">Images</p>
          <p className="mt-2 text-sm text-muted-foreground">
            Review and delete uploaded media across users.
          </p>
          <Link
            className="rounded-full mt-4 inline-flex border border-(--app-soft-border) bg-background/40 px-3 py-1.5 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
            to="/admin/images"
          >
            Manage images
          </Link>
        </article>
      </div>
    </PageShell>
  );
}
