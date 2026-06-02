import type { Id } from "@velx-us/backend/convex/_generated/dataModel";

import { createFileRoute } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated, useMutation, useQuery } from "convex/react";
import { ImageUp, KeyRound, Mail, UserCircle, X } from "lucide-react";
import type { ReactNode } from "react";

import { useEffect, useState } from "react";
import { toast } from "sonner";
import z from "zod";

import { api } from "@velx-us/backend/convex/_generated/api";

import { AtmosCard, PageShell, Panel } from "@/components/layout/surface";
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
              <h1 className="font-display text-3xl text-foreground">Account settings</h1>
              <p className="mt-2 text-sm text-muted-foreground">Sign in to manage your account.</p>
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

function SettingsSectionHeader({
  description,
  icon,
  title,
}: {
  description: string;
  icon: ReactNode;
  title: string;
}) {
  return (
    <div>
      <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
        <span className="flex size-8 items-center justify-center border border-primary/35 bg-primary/10 text-primary">
          {icon}
        </span>
        {title}
      </div>
      <p className="mt-3 text-sm text-muted-foreground">{description}</p>
    </div>
  );
}

function Field({ children, id, label }: { children: ReactNode; id: string; label: string }) {
  return (
    <div className="min-w-0 space-y-2">
      <Label
        className="text-xs font-semibold uppercase tracking-[0.1em] text-muted-foreground"
        htmlFor={id}
      >
        {label}
      </Label>
      {children}
    </div>
  );
}

function SaveButton({ disabled, saving }: { disabled: boolean; saving: boolean }) {
  return (
    <Button
      className="border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
      disabled={disabled}
      type="submit"
    >
      {saving ? "Saving..." : "Save"}
    </Button>
  );
}

function ProfileAvatar({ imageUrl, label }: { imageUrl?: string; label: string }) {
  return (
    <div className="relative size-16 overflow-hidden rounded-full bg-primary/10 shadow-[0_0_40px_oklch(0.94_0.22_108/18%)] after:pointer-events-none after:absolute after:inset-0 after:rounded-full after:border after:border-primary/50">
      {imageUrl ? (
        <img alt="Profile" className="size-full object-cover" src={imageUrl} />
      ) : (
        <div className="flex size-full items-center justify-center font-display text-2xl text-primary">
          {label.slice(0, 1).toUpperCase()}
        </div>
      )}
    </div>
  );
}

function UserSettingsAuthed() {
  const user = useQuery(api.auth.getCurrentUser);
  const generateProfileImageUploadUrl = useMutation(api.userProfiles.generateProfileImageUploadUrl);
  const setProfileImage = useMutation(api.userProfiles.setMineProfileImage);
  const removeProfileImage = useMutation(api.userProfiles.removeMineProfileImage);
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [isUpdatingProfile, setIsUpdatingProfile] = useState(false);
  const [isUpdatingProfileImage, setIsUpdatingProfileImage] = useState(false);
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

  async function uploadProfileImage(file: File | null) {
    if (!file) {
      return;
    }

    if (!file.type.startsWith("image/")) {
      toast.error("Choose an image file");
      return;
    }

    const maxBytes = 5 * 1024 * 1024;
    if (file.size > maxBytes) {
      toast.error("Profile image must be 5MB or smaller");
      return;
    }

    setIsUpdatingProfileImage(true);
    try {
      const uploadUrl = await generateProfileImageUploadUrl({});
      const uploadResponse = await fetch(uploadUrl, {
        method: "POST",
        headers: { "Content-Type": file.type },
        body: file,
      });

      if (!uploadResponse.ok) {
        throw new Error("Upload failed");
      }

      const { storageId } = (await uploadResponse.json()) as { storageId: Id<"_storage"> };
      await setProfileImage({ storageId });
      toast.success("Profile image updated");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : "Could not update profile image");
    } finally {
      setIsUpdatingProfileImage(false);
    }
  }

  async function deleteProfileImage() {
    setIsUpdatingProfileImage(true);
    try {
      await removeProfileImage({});
      toast.success("Profile image removed");
    } catch (error) {
      toast.error(error instanceof Error ? error.message : "Could not remove profile image");
    } finally {
      setIsUpdatingProfileImage(false);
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
    <PageShell maxWidthClassName="max-w-7xl">
      <div className="mb-8">
        <h1 className="font-display text-4xl text-foreground sm:text-5xl">Account settings</h1>
        <p className="mt-3 max-w-2xl text-sm text-muted-foreground">
          Update your public identity, sign-in email, and password.
        </p>
      </div>

      <div className="grid gap-5">
        <AtmosCard className="p-5">
          <div className="flex items-start gap-4">
            <ProfileAvatar
              imageUrl={user?.profileImageUrl}
              label={user?.name || user?.email || "?"}
            />
            <div className="min-w-0">
              <p className="truncate font-semibold text-foreground">{user?.name ?? "Loading..."}</p>
              <p className="mt-1 truncate text-xs text-muted-foreground">
                {user?.email ?? "Loading..."}
              </p>
            </div>
          </div>
        </AtmosCard>

        <div className="grid gap-5">
          <Panel className="p-0">
            <section className="grid gap-5 p-5 sm:grid-cols-[13rem_1fr] sm:p-6">
              <SettingsSectionHeader
                icon={<UserCircle className="size-4" />}
                title="Profile"
                description="The display name and image shown in account menus."
              />
              <div className="grid gap-5">
                <div className="flex flex-wrap items-center gap-4 border border-(--app-soft-border) bg-background/35 p-3">
                  <ProfileAvatar
                    imageUrl={user?.profileImageUrl}
                    label={user?.name || user?.email || "?"}
                  />
                  <div className="min-w-0 flex-1">
                    <p className="text-sm font-medium text-foreground">Profile image</p>
                    <p className="mt-1 text-xs text-muted-foreground">
                      Upload a square image for the cleanest crop. Max 5MB.
                    </p>
                    <div className="mt-3 flex flex-wrap gap-2">
                      <Label
                        className="inline-flex h-8 cursor-pointer items-center justify-center gap-1.5 border border-primary bg-primary px-2.5 text-xs font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
                        htmlFor="profile-image"
                      >
                        <ImageUp className="size-4" />
                        {isUpdatingProfileImage ? "Uploading..." : "Upload"}
                      </Label>
                      <Input
                        accept="image/*"
                        className="sr-only"
                        disabled={!user || isUpdatingProfileImage}
                        id="profile-image"
                        type="file"
                        onChange={(event) => {
                          void uploadProfileImage(event.target.files?.[0] ?? null);
                          event.target.value = "";
                        }}
                      />
                      {user?.profileImageUrl ? (
                        <Button
                          className="border-destructive/40 bg-destructive/10 font-semibold uppercase tracking-[0.11em] text-destructive hover:bg-destructive/20"
                          disabled={isUpdatingProfileImage}
                          type="button"
                          variant="outline"
                          onClick={() => void deleteProfileImage()}
                        >
                          <X />
                          Remove
                        </Button>
                      ) : null}
                    </div>
                  </div>
                </div>

                <form
                  className="grid gap-4 sm:grid-cols-[1fr_auto] sm:items-end"
                  onSubmit={(event) => {
                    event.preventDefault();
                    void updateProfile();
                  }}
                >
                  <Field id="account-name" label="Name">
                    <Input
                      className="border-(--app-soft-border) bg-background/70 text-foreground"
                      disabled={!user || isUpdatingProfile}
                      id="account-name"
                      value={name}
                      onChange={(event) => setName(event.target.value)}
                    />
                  </Field>
                  <SaveButton
                    disabled={!user || isUpdatingProfile || name.trim() === user.name}
                    saving={isUpdatingProfile}
                  />
                </form>
              </div>
            </section>
          </Panel>

          <Panel className="p-0">
            <section className="grid gap-5 p-5 sm:grid-cols-[13rem_1fr] sm:p-6">
              <SettingsSectionHeader
                icon={<Mail className="size-4" />}
                title="Email"
                description="Used for sign in and account communication."
              />
              <form
                className="grid gap-4 sm:grid-cols-[1fr_auto] sm:items-end"
                onSubmit={(event) => {
                  event.preventDefault();
                  void updateEmail();
                }}
              >
                <Field id="account-email" label="Email">
                  <Input
                    className="border-(--app-soft-border) bg-background/70 text-foreground"
                    disabled={!user || isUpdatingEmail}
                    id="account-email"
                    type="email"
                    value={email}
                    onChange={(event) => setEmail(event.target.value)}
                  />
                </Field>
                <SaveButton
                  disabled={!user || isUpdatingEmail || email.trim() === user.email}
                  saving={isUpdatingEmail}
                />
              </form>
            </section>
          </Panel>

          <Panel className="p-0">
            <section className="grid gap-5 p-5 sm:grid-cols-[13rem_1fr] sm:p-6">
              <SettingsSectionHeader
                icon={<KeyRound className="size-4" />}
                title="Password"
                description="Changing your password revokes other sessions."
              />
              <form
                className="grid gap-4"
                onSubmit={(event) => {
                  event.preventDefault();
                  void updatePassword();
                }}
              >
                <div className="grid gap-4 md:grid-cols-3">
                  <Field id="current-password" label="Current">
                    <Input
                      className="border-(--app-soft-border) bg-background/70 text-foreground"
                      disabled={isUpdatingPassword}
                      id="current-password"
                      type="password"
                      value={currentPassword}
                      onChange={(event) => setCurrentPassword(event.target.value)}
                    />
                  </Field>
                  <Field id="new-password" label="New">
                    <Input
                      className="border-(--app-soft-border) bg-background/70 text-foreground"
                      disabled={isUpdatingPassword}
                      id="new-password"
                      type="password"
                      value={newPassword}
                      onChange={(event) => setNewPassword(event.target.value)}
                    />
                  </Field>
                  <Field id="confirm-password" label="Confirm">
                    <Input
                      className="border-(--app-soft-border) bg-background/70 text-foreground"
                      disabled={isUpdatingPassword}
                      id="confirm-password"
                      type="password"
                      value={confirmPassword}
                      onChange={(event) => setConfirmPassword(event.target.value)}
                    />
                  </Field>
                </div>
                <Button
                  className="w-fit border border-primary bg-primary font-semibold uppercase tracking-[0.11em] text-primary-foreground hover:bg-primary/90"
                  disabled={isUpdatingPassword}
                  type="submit"
                >
                  {isUpdatingPassword ? "Saving..." : "Change Password"}
                </Button>
              </form>
            </section>
          </Panel>
        </div>
      </div>
    </PageShell>
  );
}
