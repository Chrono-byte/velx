import { api } from "@velx-us/backend/convex/_generated/api";
import { useMutation, useQuery } from "convex/react";
import { useState } from "react";

import { Button } from "@/components/ui/button";

export function UserImagesPanel() {
  const [uploadToken, setUploadToken] = useState<string | null>(null);
  const [uploadTokenExpiresAt, setUploadTokenExpiresAt] = useState<number | null>(null);
  const [tokenError, setTokenError] = useState<string | null>(null);
  const [isRollingToken, setIsRollingToken] = useState(false);
  const [imageActionId, setImageActionId] = useState<string>("");
  const [imageMessage, setImageMessage] = useState<string>("");
  const [imageError, setImageError] = useState<string>("");

  const rollUploadToken = useMutation((api as any).imageUploadTokens.roll);
  const deleteUpload = useMutation((api as any).imageUploads.deleteMine);
  const recentImages = useQuery((api as any).imageUploads.listMineRecent, { limit: 12 });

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
    <div className="grid gap-6">
      <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
            Upload auth token
          </p>
          <Button
            variant="outline"
            size="sm"
            className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border border-[var(--app-soft-border)] bg-background/60 px-3 py-1 text-xs text-foreground hover:bg-background/80"
            onClick={handleRollToken}
            type="button"
            disabled={isRollingToken}
          >
            {isRollingToken ? "Rolling..." : "Roll token"}
          </Button>
        </div>

        {uploadToken ? (
          <>
            <p className="break-all font-mono text-xs text-foreground/90">{uploadToken}</p>
            <div className="mt-3 flex flex-wrap items-center gap-3">
              <Button
                variant="outline"
                size="sm"
                className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border border-[var(--app-soft-border)] bg-background/60 px-3 py-1 text-xs text-foreground hover:bg-background/80"
                onClick={handleCopyToken}
                type="button"
              >
                Copy
              </Button>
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

      <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
            Your images
          </p>
          <span className="text-xs text-muted-foreground">Latest 12</span>
        </div>
        {recentImages === undefined ? (
          <p className="text-sm text-muted-foreground">Loading uploads...</p>
        ) : recentImages.length === 0 ? (
          <p className="text-sm text-muted-foreground">No uploads yet.</p>
        ) : (
          <div className="grid gap-3 sm:grid-cols-3 lg:grid-cols-4">
            {recentImages.map((image: { id: string; storageId: string; createdAt: number }) => (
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
                    alt="Uploaded media preview"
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
                  <Button
                    variant="destructive"
                    size="sm"
                    className="text-[11px] font-semibold tracking-[0.08em] text-rose-300 hover:text-rose-200 disabled:opacity-60"
                    disabled={imageActionId === image.id}
                    onClick={() => handleDeleteImage(image.id)}
                    type="button"
                  >
                    {imageActionId === image.id ? "Deleting..." : "Delete"}
                  </Button>
                </div>
              </article>
            ))}
          </div>
        )}
        {imageMessage ? <p className="mt-3 text-xs text-emerald-300">{imageMessage}</p> : null}
        {imageError ? <p className="mt-3 text-xs text-rose-300">{imageError}</p> : null}
      </div>
    </div>
  );
}
