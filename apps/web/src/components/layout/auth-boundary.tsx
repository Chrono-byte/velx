import { api } from "@velx-us/backend/convex/_generated/api";
import { Authenticated, AuthLoading, Unauthenticated, useQuery } from "convex/react";
import { useState } from "react";
import type { ReactNode } from "react";

import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";
import { PageHeading, PageShell, Panel } from "./surface";

export function LoadingPage() {
  return (
    <PageShell>
      <Panel subtle className="p-8">
        <p role="status" className="text-sm text-muted-foreground">
          Loading...
        </p>
      </Panel>
    </PageShell>
  );
}

function AuthForm() {
  const [showSignIn, setShowSignIn] = useState(false);
  return (
    <PageShell maxWidthClassName="max-w-lg">
      <Panel className="p-8">
        {showSignIn ? (
          <SignInForm onSwitchToSignUp={() => setShowSignIn(false)} />
        ) : (
          <SignUpForm onSwitchToSignIn={() => setShowSignIn(true)} />
        )}
      </Panel>
    </PageShell>
  );
}

export function AuthBoundary({ children }: { children: ReactNode }) {
  return (
    <>
      <Authenticated>{children}</Authenticated>
      <Unauthenticated>
        <AuthForm />
      </Unauthenticated>
      <AuthLoading>
        <LoadingPage />
      </AuthLoading>
    </>
  );
}

export function AdminBoundary({ children }: { children: ReactNode }) {
  const isAdmin = useQuery(api.admins.isAdmin);
  const hasAnyAdmin = useQuery(api.admins.hasAnyAdmin);
  if (isAdmin === undefined) return <LoadingPage />;
  if (!isAdmin) {
    return (
      <PageShell>
        <Panel subtle className="p-8">
          <PageHeading>Admin access</PageHeading>
          <p className="mt-2 text-sm text-muted-foreground">
            {hasAnyAdmin ? "You do not have admin privileges." : "No admin exists yet."}
          </p>
        </Panel>
      </PageShell>
    );
  }
  return children;
}
