import { Link, Outlet, createFileRoute, useRouterState } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated } from "convex/react";
import { useState } from "react";

import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";

export const Route = createFileRoute("/user")({
  component: UserRoute,
});

function UserRoute() {
  const [showSignIn, setShowSignIn] = useState(false);
  const pathname = useRouterState({ select: (state) => state.location.pathname });

  if (pathname !== "/user") {
    return <Outlet />;
  }

  return (
    <>
      <Authenticated>
        <PageShell>
          <AtmosCard className="p-8">
            <h1 className="font-semibold tracking-tight text-4xl text-foreground sm:text-5xl">
              Workspace
            </h1>

            <div className="mt-8 grid gap-4 sm:grid-cols-2">
              <article className="relative overflow-hidden border border-(--app-soft-border) bg-card rounded-2xl p-4">
                <p className="text-xs font-semibold text-muted-foreground">Links</p>
                <Link
                  className="rounded-full mt-4 inline-flex border border-(--app-soft-border) bg-background/40 px-3 py-1.5 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
                  to="/user/links"
                >
                  Manage links
                </Link>
              </article>

              <article className="relative overflow-hidden border border-(--app-soft-border) bg-card rounded-2xl p-4">
                <p className="text-xs font-semibold text-muted-foreground">Images</p>
                <p className="mt-2 text-sm text-muted-foreground">
                  Manage uploads and upload tokens.
                </p>
                <Link
                  className="rounded-full mt-4 inline-flex border border-(--app-soft-border) bg-background/40 px-3 py-1.5 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
                  to="/user/images"
                >
                  Manage images
                </Link>
              </article>
            </div>
          </AtmosCard>
        </PageShell>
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
