import { Link, createFileRoute, useNavigate } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated, useQuery } from "convex/react";
import { LogOut } from "lucide-react";
import { useEffect, useState } from "react";
import { toast } from "sonner";
import z from "zod";

import { api } from "@velx-us/backend/convex/_generated/api";

import { AtmosCard, PageShell } from "@/components/layout/surface";
import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { authClient } from "@/lib/auth-client";

export const Route = createFileRoute("/user/settings")({
  component: UserSettingsRoute,
});

const profileSchema = z.object({
  name: z.string().trim().min(2, "Name must be at least 2 characters"),
});

const emailSchema = z.object({
  email: z.email("Invalid email address"),
});

const passwordSchema = z
  .object({
    currentPassword: z.string().min(8, "Current password must be at least 8 characters"),
    newPassword: z.string().min(8, "New password must be at least 8 characters"),
    confirmPassword: z.string().min(8, "Confirm password must be at least 8 characters"),
  })
  .refine((value) => value.newPassword === value.confirmPassword, {
    message: "Passwords do not match",
    path: ["confirmPassword"],
  });

function UserSettingsRoute() {
  const [showSignIn, setShowSignIn] = useState(false);

  return (
    <>
      <Authenticated>
        <UserSettingsAuthed />
      </Authenticated>

      <Unauthenticated>
        <PageShell>
          <AtmosCard className="p-8">
            <div>
              <h1 className="font-display text-3xl text-foreground">
                Account settings
              </h1>
              <p className="mt-2 text-sm text-muted-foreground">
                Sign in to manage your account.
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
          <AtmosCard subtle className="p-8">
            <p className="text-sm text-muted-foreground">Loading...</p>
          </AtmosCard>
        </PageShell>
      </AuthLoading>
    </>
  );
}

function UserSettingsAuthed() {
  const navigate = useNavigate();
  const user = useQuery(api.auth.getCurrentUser);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [isUpdatingProfile, setIsUpdatingProfile] = useState(false);
  const [isUpdatingEmail, setIsUpdatingEmail] = useState(false);
  const [isUpdatingPassword, setIsUpdatingPassword] = useState(false);

  useEffect(() => {
    if (!user) {
      return;
    }

    setName(user.name);
    setEmail(user.email);
  }, [user]);

  async function updateProfile() {
    const parsed = profileSchema.safeParse({ name });
    if (!parsed.success) {
      toast.error(parsed.error.issues[0]?.message ?? "Invalid profile details");
      return;
    }

    setIsUpdatingProfile(true);
    try {
      await authClient.updateUser(
        { name: parsed.data.name },
        {
          onSuccess: () => {
            toast.success("Profile updated");
          },
          onError: (error) => {
            toast.error(error.error.message || error.error.statusText);
          },
        },
      );
    } finally {
      setIsUpdatingProfile(false);
    }
  }

  async function updateEmail() {
    const parsed = emailSchema.safeParse({ email });
    if (!parsed.success) {
      toast.error(parsed.error.issues[0]?.message ?? "Invalid email address");
      return;
    }

    setIsUpdatingEmail(true);
    try {
      await authClient.changeEmail(
        { newEmail: parsed.data.email },
        {
          onSuccess: () => {
            toast.success("Email updated");
          },
          onError: (error) => {
            toast.error(error.error.message || error.error.statusText);
          },
        },
      );
    } finally {
      setIsUpdatingEmail(false);
    }
  }

  async function updatePassword() {
    const parsed = passwordSchema.safeParse({
      currentPassword,
      newPassword,
      confirmPassword,
    });
    if (!parsed.success) {
      toast.error(parsed.error.issues[0]?.message ?? "Invalid password details");
      return;
    }

    setIsUpdatingPassword(true);
    try {
      await authClient.changePassword(
        {
          currentPassword: parsed.data.currentPassword,
          newPassword: parsed.data.newPassword,
          revokeOtherSessions: true,
        },
        {
          onSuccess: () => {
            setCurrentPassword("");
            setNewPassword("");
            setConfirmPassword("");
            toast.success("Password updated");
          },
          onError: (error) => {
            toast.error(error.error.message || error.error.statusText);
          },
        },
      );
    } finally {
      setIsUpdatingPassword(false);
    }
  }

  return (
    <PageShell>
      <AtmosCard className="p-8">
        <h1 className="font-display text-4xl text-foreground sm:text-5xl">
          Account settings
        </h1>
        <p className="mt-3 text-sm text-muted-foreground">
          Profile details and account actions.
        </p>

        <div className="mt-4 flex flex-wrap gap-2">
          <Link
            className="border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
            to="/user"
          >
            Overview
          </Link>
          <Link
            className="border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
            to="/user/links"
          >
            Links
          </Link>
          <Link
            className="border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-foreground hover:border-primary hover:text-primary"
            to="/user/images"
          >
            Images
          </Link>
          <Link
            className="border border-(--app-soft-border) bg-(--app-pill-bg) px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-primary"
            to="/user/settings"
          >
            Settings
          </Link>
        </div>

        <div className="mt-8 grid gap-4">
          <section className="border border-(--app-soft-border) bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
            <h2 className="text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
              Profile
            </h2>
            <form
              className="mt-4 grid gap-4 sm:grid-cols-[1fr_auto] sm:items-end"
              onSubmit={(event) => {
                event.preventDefault();
                void updateProfile();
              }}
            >
              <div className="min-w-0 space-y-2">
                <Label
                  className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
                  htmlFor="account-name"
                >
                  Name
                </Label>
                <Input
                  className="border-(--app-soft-border) bg-background/70 text-foreground"
                  disabled={!user || isUpdatingProfile}
                  id="account-name"
                  value={name}
                  onChange={(event) => setName(event.target.value)}
                />
              </div>
              <Button
                className="border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
                disabled={!user || isUpdatingProfile || name.trim() === user.name}
                type="submit"
              >
                {isUpdatingProfile ? "Saving..." : "Save"}
              </Button>
            </form>
          </section>

          <section className="border border-(--app-soft-border) bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
            <h2 className="text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
              Email
            </h2>
            <form
              className="mt-4 grid gap-4 sm:grid-cols-[1fr_auto] sm:items-end"
              onSubmit={(event) => {
                event.preventDefault();
                void updateEmail();
              }}
            >
              <div className="min-w-0 space-y-2">
                <Label
                  className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
                  htmlFor="account-email"
                >
                  Email
                </Label>
                <Input
                  className="border-(--app-soft-border) bg-background/70 text-foreground"
                  disabled={!user || isUpdatingEmail}
                  id="account-email"
                  type="email"
                  value={email}
                  onChange={(event) => setEmail(event.target.value)}
                />
              </div>
              <Button
                className="border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
                disabled={!user || isUpdatingEmail || email.trim() === user.email}
                type="submit"
              >
                {isUpdatingEmail ? "Saving..." : "Save"}
              </Button>
            </form>
          </section>

          <section className="border border-(--app-soft-border) bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
            <h2 className="text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
              Password
            </h2>
            <form
              className="mt-4 grid gap-4"
              onSubmit={(event) => {
                event.preventDefault();
                void updatePassword();
              }}
            >
              <div className="grid gap-4 sm:grid-cols-3">
                <div className="space-y-2">
                  <Label
                    className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
                    htmlFor="current-password"
                  >
                    Current
                  </Label>
                  <Input
                    className="border-(--app-soft-border) bg-background/70 text-foreground"
                    disabled={isUpdatingPassword}
                    id="current-password"
                    type="password"
                    value={currentPassword}
                    onChange={(event) => setCurrentPassword(event.target.value)}
                  />
                </div>
                <div className="space-y-2">
                  <Label
                    className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
                    htmlFor="new-password"
                  >
                    New
                  </Label>
                  <Input
                    className="border-(--app-soft-border) bg-background/70 text-foreground"
                    disabled={isUpdatingPassword}
                    id="new-password"
                    type="password"
                    value={newPassword}
                    onChange={(event) => setNewPassword(event.target.value)}
                  />
                </div>
                <div className="space-y-2">
                  <Label
                    className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
                    htmlFor="confirm-password"
                  >
                    Confirm
                  </Label>
                  <Input
                    className="border-(--app-soft-border) bg-background/70 text-foreground"
                    disabled={isUpdatingPassword}
                    id="confirm-password"
                    type="password"
                    value={confirmPassword}
                    onChange={(event) => setConfirmPassword(event.target.value)}
                  />
                </div>
              </div>
              <div>
                <Button
                  className="border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
                  disabled={isUpdatingPassword}
                  type="submit"
                >
                  {isUpdatingPassword ? "Saving..." : "Change Password"}
                </Button>
              </div>
            </form>
          </section>

          <section className="border border-(--app-soft-border) bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] p-5">
            <h2 className="text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
              Session
            </h2>
            <p className="mt-2 text-sm text-muted-foreground">
              End this browser session and return to the user access page.
            </p>
            <Button
              className="mt-4 border-destructive/40 bg-destructive/10 text-destructive hover:bg-destructive/20"
              variant="outline"
              onClick={() => {
                authClient.signOut({
                  fetchOptions: {
                    onSuccess: () => {
                      navigate({ to: "/user" });
                    },
                  },
                });
              }}
            >
              <LogOut />
              Sign Out
            </Button>
          </section>
        </div>
      </AtmosCard>
    </PageShell>
  );
}
