import { api } from "@velx-us/backend/convex/_generated/api";
import { createFileRoute } from "@tanstack/react-router";
import { Authenticated, AuthLoading, Unauthenticated, useMutation, useQuery } from "convex/react";
import { useState } from "react";

import SignInForm from "@/components/sign-in-form";
import SignUpForm from "@/components/sign-up-form";
import { AtmosCard, PageShell } from "@/components/layout/surface";

export const Route = createFileRoute("/dashboard")({
  component: RouteComponent,
});

function RouteComponent() {
  const [showSignIn, setShowSignIn] = useState(false);
  const [uploadToken, setUploadToken] = useState<string | null>(null);
  const [uploadTokenExpiresAt, setUploadTokenExpiresAt] = useState<number | null>(null);
  const [tokenError, setTokenError] = useState<string | null>(null);
  const [isRollingToken, setIsRollingToken] = useState(false);
  const [imageActionId, setImageActionId] = useState<string>("");
  const [imageMessage, setImageMessage] = useState<string>("");
  const [imageError, setImageError] = useState<string>("");
  const myLinks = useQuery(api.links.listMine);
  const rollUploadToken = useMutation((api as any).imageUploadTokens.roll);
  const deleteUpload = useMutation((api as any).imageUploads.deleteMine);
  const recentImages = useQuery((api as any).imageUploads.listMineRecent, { limit: 3 });

  const toImageUrl = (storageId: string) => `/upload/image?id=${encodeURIComponent(storageId)}`;

  const handleRollToken = async () => {
    setIsRollingToken(true);
    setTokenError(null);
    try {
      const result = await rollUploadToken({});
      setUploadToken(result.token);
      setUploadTokenExpiresAt(result.expiresAt);
    } catch {
      setTokenError("Could not roll upload token");
    } finally {
      setIsRollingToken(false);
    }
  };

  const handleCopyToken = async () => {
    if (!uploadToken) {
      return;
    }
    try {
      await navigator.clipboard.writeText(uploadToken);
    } catch {
      setTokenError("Failed to copy token to clipboard");
    }
  };

  const handleDeleteImage = async (id: string) => {
    const confirmed = window.confirm("Delete this upload?");
    if (!confirmed) {
      return;
    }
    setImageActionId(id);
    setImageMessage("");
    setImageError("");
    try {
      await deleteUpload({ id });
      setImageMessage("Image deleted");
    } catch (error) {
      setImageError(error instanceof Error ? error.message : "Failed to delete image");
    } finally {
      setImageActionId("");
    }
  };

  return (
    <>
      <Authenticated>
        <PageShell>
          <AtmosCard
            className="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out p-8"
            contentClassName="animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100"
          >
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div>
                <p className="text-xs font-semibold tracking-[0.14em] text-[var(--app-highlight-cyan)] sm:tracking-[0.2em]">
                  Dashboard
                </p>
                <h1 className="[font-family:var(--font-display)] mt-3 text-4xl text-foreground sm:text-5xl">
                  Account
                </h1>
                <p className="mt-3 text-sm text-muted-foreground">
                  Manage your upload token and recent images.
                </p>
              </div>
            </div>
            <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] mt-6 rounded-2xl p-4">
              <div className="mb-3 flex items-center justify-between gap-3">
                <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
                  Upload auth token
                </p>
                <button
                  className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border border-[var(--app-soft-border)] bg-background/60 px-3 py-1 text-xs text-foreground hover:bg-background/80"
                  onClick={handleRollToken}
                  type="button"
                  disabled={isRollingToken}
                >
                  {isRollingToken ? "Rolling..." : "Roll token"}
                </button>
              </div>

              {uploadToken ? (
                <>
                  <p className="break-all font-mono text-xs text-foreground/90">{uploadToken}</p>
                  <div className="mt-3 flex flex-wrap items-center gap-3">
                    <button
                      className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border border-[var(--app-soft-border)] bg-background/60 px-3 py-1 text-xs text-foreground hover:bg-background/80"
                      onClick={handleCopyToken}
                      type="button"
                    >
                      Copy
                    </button>
                    {uploadTokenExpiresAt ? (
                      <span className="text-xs text-muted-foreground">
                        Expires {new Date(uploadTokenExpiresAt).toLocaleString()}
                      </span>
                    ) : null}
                  </div>
                </>
              ) : (
                <p className="text-sm text-muted-foreground">
                  Generate a JWT for `Authorization: Bearer &lt;token&gt;` on `/upload/image`.
                </p>
              )}

              {tokenError ? <p className="mt-2 text-xs text-red-300">{tokenError}</p> : null}
            </div>

            <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] mt-6 rounded-2xl p-4">
              <div className="mb-3 flex items-center justify-between gap-3">
                <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
                  Recent uploads
                </p>
                <span className="text-xs text-muted-foreground">Latest 3</span>
              </div>

              {recentImages === undefined ? (
                <p className="text-sm text-muted-foreground">Loading uploads...</p>
              ) : recentImages.length === 0 ? (
                <p className="text-sm text-muted-foreground">No uploads yet.</p>
              ) : (
                <div className="grid gap-3 sm:grid-cols-3">
                  {recentImages.map(
                    (image: { id: string; storageId: string; createdAt: number }) => (
                      <article
                        key={image.id}
                        className="border border-[var(--app-soft-border)] bg-background/45"
                      >
                        <a
                          className="block"
                          href={toImageUrl(image.storageId)}
                          rel="noreferrer"
                          target="_blank"
                        >
                          <img
                            alt="Recent upload preview"
                            className="aspect-square w-full object-cover transition-transform duration-300 hover:scale-[1.02]"
                            src={toImageUrl(image.storageId)}
                          />
                        </a>
                        <div className="border-t border-[var(--app-soft-border)] px-2 py-1 text-[11px] text-muted-foreground">
                          {new Date(image.createdAt).toLocaleString()}
                        </div>
                        <div className="flex items-center justify-between border-t border-[var(--app-soft-border)] px-2 py-2">
                          <a
                            className="text-[11px] font-semibold tracking-[0.08em] text-cyan-300 hover:text-cyan-200"
                            href={toImageUrl(image.storageId)}
                            rel="noreferrer"
                            target="_blank"
                          >
                            Open
                          </a>
                          <button
                            className="text-[11px] font-semibold tracking-[0.08em] text-rose-300 hover:text-rose-200 disabled:opacity-60"
                            disabled={imageActionId === image.id}
                            onClick={() => handleDeleteImage(image.id)}
                            type="button"
                          >
                            {imageActionId === image.id ? "Deleting..." : "Delete"}
                          </button>
                        </div>
                      </article>
                    ),
                  )}
                </div>
              )}
              {imageMessage ? (
                <p className="mt-3 text-xs text-emerald-300">{imageMessage}</p>
              ) : null}
              {imageError ? <p className="mt-3 text-xs text-rose-300">{imageError}</p> : null}
            </div>

            <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] mt-6 rounded-2xl p-4">
              <div className="mb-3 flex items-center justify-between gap-3">
                <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
                  Your links
                </p>
                <span className="text-xs text-muted-foreground">{myLinks?.length ?? 0}</span>
              </div>

              {myLinks === undefined ? (
                <p className="text-sm text-muted-foreground">Loading links...</p>
              ) : myLinks.length === 0 ? (
                <p className="text-sm text-muted-foreground">
                  No links yet. Create one in the admin panel.
                </p>
              ) : (
                <div className="grid gap-3">
                  {myLinks.map((link) => (
                    <article
                      key={link.id}
                      className="border border-[var(--app-soft-border)] bg-background/45 p-3"
                    >
                      <p className="font-mono text-sm text-primary">
                        /{link.folderPath}/{link.slug}
                      </p>
                      <p className="mt-1 break-all text-sm text-foreground/85">
                        {link.destinationUrl}
                      </p>
                      <p className="mt-1 text-xs text-muted-foreground">
                        {link.statusCode} | {link.enabled ? "enabled" : "disabled"} | updated{" "}
                        {new Date(link.updatedAt).toLocaleString()}
                      </p>
                    </article>
                  ))}
                </div>
              )}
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
                Welcome to dashboard
              </h1>
              <p className="mt-2 text-sm text-muted-foreground">
                Sign in to access your account workspace.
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
