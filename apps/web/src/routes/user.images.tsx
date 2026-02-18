import { Link, createFileRoute } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated } from "convex/react";
import { useState } from "react";

import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";
import { UserImagesPanel } from "@/components/user-images-panel";

export const Route = createFileRoute("/user/images")({
  component: UserImagesRoute,
});

function UserImagesRoute() {
  const [showSignIn, setShowSignIn] = useState(false);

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
              Images
            </h1>
            <p className="mt-3 text-sm text-muted-foreground">
              Token issuance and uploaded media management.
            </p>
            <div className="mt-4 flex flex-wrap gap-2">
              <Link
                className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
                to="/user"
              >
                Overview
              </Link>
              <Link
                className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
                to="/user/links"
              >
                Links
              </Link>
              <Link
                className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border-primary/60 text-primary"
                to="/user/images"
              >
                Images
              </Link>
            </div>
            <div className="mt-6">
              <UserImagesPanel />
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
                User images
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
