import { Link, createFileRoute } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated } from "convex/react";
import { useState } from "react";

import { UserLinksPanel } from "@/components/user-links-panel";
import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";

export const Route = createFileRoute("/user/links")({
  component: UserLinksRoute,
});

function UserLinksRoute() {
  const [showSignIn, setShowSignIn] = useState(false);

  return (
    <>
      <Authenticated>
        <PageShell>
          <AtmosCard className="p-8">
            <h1 className="font-semibold tracking-tight text-4xl text-foreground sm:text-5xl">
              Links
            </h1>
            <div className="mt-4 flex flex-wrap gap-2">
              <Link
                className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
                to="/user"
              >
                Overview
              </Link>
              <Link
                className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-primary"
                to="/user/links"
              >
                Links
              </Link>
              <Link
                className="rounded-full border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold text-foreground hover:border-primary hover:text-primary"
                to="/user/images"
              >
                Images
              </Link>
            </div>
            <div className="mt-6">
              <UserLinksPanel />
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
