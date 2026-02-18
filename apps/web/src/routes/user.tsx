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
          <AtmosCard
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
            contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
          >
            <p className="text-xs font-semibold tracking-[0.14em] text-[var(--app-highlight-cyan)] sm:tracking-[0.2em]">
              User
            </p>
            <h1 className="[font-family:var(--font-display)] mt-3 text-4xl text-foreground sm:text-5xl">
              Workspace
            </h1>
            <p className="mt-3 text-sm text-muted-foreground">
              Overview of your short links and uploaded media.
            </p>

            <div className="mt-8 grid gap-4 sm:grid-cols-2">
              <article className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
                <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground">
                  Links
                </p>
                <p className="mt-2 text-sm text-muted-foreground">
                  Manage your personal short links.
                </p>
                <Link
                  className="mt-4 inline-flex border border-[var(--app-soft-border)] bg-background/40 px-3 py-1.5 text-xs font-semibold tracking-[0.08em] text-foreground hover:border-primary hover:text-primary"
                  to="/user/links"
                >
                  Open links panel
                </Link>
              </article>

              <article className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
                <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground">
                  Images
                </p>
                <p className="mt-2 text-sm text-muted-foreground">
                  Roll upload JWTs and manage uploaded media.
                </p>
                <Link
                  className="mt-4 inline-flex border border-[var(--app-soft-border)] bg-background/40 px-3 py-1.5 text-xs font-semibold tracking-[0.08em] text-foreground hover:border-primary hover:text-primary"
                  to="/user/images"
                >
                  Open images panel
                </Link>
              </article>
            </div>
          </AtmosCard>
        </PageShell>
      </Authenticated>

      <Unauthenticated>
        <PageShell>
          <AtmosCard
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
            contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
          >
            <div>
              <h1 className="[font-family:var(--font-display)] text-3xl text-foreground">
                User access
              </h1>
              <p className="mt-2 text-sm text-muted-foreground">
                Sign in to access your workspace.
              </p>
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
