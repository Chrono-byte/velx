import { api } from "@velx-us/backend/convex/_generated/api";
import type { Id } from "@velx-us/backend/convex/_generated/dataModel";
import { useMutation, useQuery } from "convex/react";
import type { FormEvent } from "react";
import { useMemo, useState } from "react";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";

type LinkRow = {
  id: Id<"links">;
  folders: string[];
  folderPath: string;
  slug: string;
  destinationUrl: string;
  enabled: boolean;
  statusCode: 307 | 308;
  expiresAt?: number;
  updatedAt: number;
};

type FormState = {
  folderPath: string;
  slug: string;
  destinationUrl: string;
  statusCode: 307 | 308;
  enabled: boolean;
};

const initialForm: FormState = {
  folderPath: "go",
  slug: "",
  destinationUrl: "",
  statusCode: 307,
  enabled: true,
};

function normalizeFoldersInput(value: string): string[] {
  return value
    .split("/")
    .map((segment) => segment.trim())
    .filter(Boolean);
}

export function AdminPanel({ section = "all" }: { section?: "all" | "links" | "images" }) {
  const links = useQuery(api.links.list);
  const upsert = useMutation(api.links.upsert);
  const setEnabled = useMutation(api.links.setEnabled);
  const remove = useMutation(api.links.remove);
  const rollSignupCode = useMutation(api.signupCodes.roll);
  const recentUploads = useQuery((api as any).imageUploads.listAllRecent, { limit: 30 });
  const deleteAnyUpload = useMutation((api as any).imageUploads.deleteAny);

  const [form, setForm] = useState<FormState>(initialForm);
  const [saving, setSaving] = useState(false);
  const [actionId, setActionId] = useState<string>("");
  const [message, setMessage] = useState<string>("");
  const [error, setError] = useState<string>("");
  const [editingId, setEditingId] = useState<string>("");
  const [latestSignupCode, setLatestSignupCode] = useState<string>("");
  const [generatingCode, setGeneratingCode] = useState(false);
  const [uploadActionId, setUploadActionId] = useState<string>("");
  const [uploadMessage, setUploadMessage] = useState<string>("");
  const [uploadError, setUploadError] = useState<string>("");

  const toImageUrl = (storageId: string) => `/upload/image?id=${encodeURIComponent(storageId)}`;

  const sortedItems = useMemo(() => {
    if (!links) {
      return [];
    }
    return [...links].sort((a, b) => b.updatedAt - a.updatedAt);
  }, [links]);

  const totalCount = sortedItems.length;
  const loading = links === undefined;

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaving(true);
    setError("");
    setMessage("");

    try {
      const folders = normalizeFoldersInput(form.folderPath);
      await upsert({
        folders,
        slug: form.slug,
        destinationUrl: form.destinationUrl,
        statusCode: form.statusCode,
        enabled: form.enabled,
      });
      setMessage(`Saved ${form.folderPath}/${form.slug}`);
      setForm((current) => ({ ...current, slug: "", destinationUrl: "" }));
      setEditingId("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Save failed");
    } finally {
      setSaving(false);
    }
  }

  function onEdit(item: LinkRow) {
    setForm({
      folderPath: item.folderPath,
      slug: item.slug,
      destinationUrl: item.destinationUrl,
      statusCode: item.statusCode,
      enabled: item.enabled,
    });
    setEditingId(item.id);
    setMessage("");
    setError("");
  }

  function onCancelEdit() {
    setForm(initialForm);
    setEditingId("");
    setMessage("");
    setError("");
  }

  async function onToggleEnabled(item: LinkRow) {
    setActionId(item.id);
    setError("");
    setMessage("");

    try {
      await setEnabled({ id: item.id, enabled: !item.enabled });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Update failed");
    } finally {
      setActionId("");
    }
  }

  async function onDelete(item: LinkRow) {
    const confirmed = window.confirm(`Delete /${item.folderPath}/${item.slug}?`);
    if (!confirmed) {
      return;
    }

    setActionId(item.id);
    setError("");
    setMessage("");

    try {
      await remove({ id: item.id });
      if (editingId === item.id) {
        onCancelEdit();
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Delete failed");
    } finally {
      setActionId("");
    }
  }

  async function onRollSignupCode() {
    setGeneratingCode(true);
    setError("");
    setMessage("");

    try {
      const result = await rollSignupCode({});
      setLatestSignupCode(result.code);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to roll signup code");
    } finally {
      setGeneratingCode(false);
    }
  }

  async function onDeleteUpload(upload: { id: string; userId: string; storageId: string }) {
    const confirmed = window.confirm(`Delete image ${upload.storageId} for ${upload.userId}?`);
    if (!confirmed) {
      return;
    }
    setUploadActionId(upload.id);
    setUploadError("");
    setUploadMessage("");
    try {
      await deleteAnyUpload({ id: upload.id });
      setUploadMessage("Upload deleted");
    } catch (err) {
      setUploadError(err instanceof Error ? err.message : "Delete failed");
    } finally {
      setUploadActionId("");
    }
  }

  const showLinks = section === "all" || section === "links";
  const showImages = section === "all" || section === "images";

  return (
    <div className="grid gap-6 lg:grid-cols-[minmax(0,420px)_minmax(0,1fr)] lg:items-start">
      {showLinks ? (
        <section className="relative overflow-hidden border border-[var(--app-border)] bg-[linear-gradient(145deg,var(--app-surface-start),var(--app-surface-end))] animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-100 p-6 lg:sticky lg:top-6">
          <div className="flex items-start justify-between gap-3">
            <div>
              <h2 className="[font-family:var(--font-display)] text-2xl text-foreground">
                Create or update link
              </h2>
              <p className="mt-1 text-sm text-muted-foreground">
                Publish a short path and control behavior.
              </p>
            </div>
            <span className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] border-cyan-300/25 bg-cyan-400/10 text-[11px] tracking-[0.1em] text-cyan-300 sm:tracking-[0.16em]">
              Editor
            </span>
          </div>

          <div className="mt-4 border border-[var(--app-soft-border)] bg-background/45 p-3">
            <p className="text-xs font-semibold uppercase tracking-[0.12em] text-muted-foreground">
              Signup code
            </p>
            <p className="mt-2 text-sm text-muted-foreground">
              Generate a one-time signup code for new users.
            </p>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button
                className="inline-flex items-center justify-center border border-primary bg-primary px-4 py-2 text-xs font-semibold uppercase tracking-[0.11em] text-primary-foreground transition hover:bg-primary/90 disabled:opacity-60"
                type="button"
                onClick={onRollSignupCode}
                disabled={generatingCode}
              >
                {generatingCode ? "Rolling..." : "Roll new code"}
              </Button>
              {latestSignupCode ? (
                <code className="border border-[var(--app-soft-border)] bg-background px-3 py-2 text-sm text-primary">
                  {latestSignupCode}
                </code>
              ) : null}
            </div>
          </div>

          <form className="mt-6 grid gap-4 sm:grid-cols-2" onSubmit={onSubmit}>
            <Label className="grid gap-1 text-sm">
              <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Folders
              </span>
              <Input
                className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground shadow-sm transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cyan-400/50"
                value={form.folderPath}
                onChange={(event) =>
                  setForm((current) => ({ ...current, folderPath: event.target.value }))
                }
                placeholder="go/team"
                required
              />
            </Label>
            <Label className="grid gap-1 text-sm">
              <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Slug
              </span>
              <Input
                className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground shadow-sm transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cyan-400/50"
                value={form.slug}
                onChange={(event) =>
                  setForm((current) => ({ ...current, slug: event.target.value }))
                }
                placeholder="bap"
                required
              />
            </Label>
            <Label className="grid gap-1 text-sm sm:col-span-2">
              <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Destination URL
              </span>
              <Input
                className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground shadow-sm transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cyan-400/50"
                value={form.destinationUrl}
                onChange={(event) =>
                  setForm((current) => ({ ...current, destinationUrl: event.target.value }))
                }
                placeholder="https://example.com"
                required
              />
            </Label>

            <Label className="grid gap-1 text-sm">
              <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Status
              </span>
              <Select
                className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground shadow-sm transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-cyan-400/50"
                value={String(form.statusCode)}
                onChange={(event) =>
                  setForm((current) => ({
                    ...current,
                    statusCode: event.target.value === "308" ? 308 : 307,
                  }))
                }
              >
                <option value="307">307 Temporary</option>
                <option value="308">308 Permanent</option>
              </Select>
            </Label>

            <Label className="flex items-center gap-2 text-sm text-muted-foreground">
              <Checkbox
                className="h-4 w-4 rounded border-[var(--app-soft-border)] bg-background text-emerald-400 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
                checked={form.enabled}
                onCheckedChange={(checked) =>
                  setForm((current) => ({ ...current, enabled: checked }))
                }
              />
              <span className="text-xs font-semibold tracking-[0.08em] sm:tracking-[0.14em]">
                Enabled
              </span>
            </Label>

            <div className="mt-1 flex flex-wrap items-center gap-2 sm:col-span-2">
              <Button
                className="inline-flex items-center justify-center border border-primary bg-primary px-5 py-2 text-sm font-semibold uppercase tracking-[0.11em] text-primary-foreground transition hover:bg-primary/90 disabled:opacity-60"
                type="submit"
                disabled={saving}
              >
                {saving ? "Saving..." : editingId ? "Update link" : "Save link"}
              </Button>
              {editingId ? (
                <Button
                  variant="outline"
                  className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-4 py-2 text-sm font-semibold uppercase tracking-[0.1em] text-foreground transition hover:border-primary hover:text-primary"
                  type="button"
                  onClick={onCancelEdit}
                >
                  Cancel
                </Button>
              ) : null}
            </div>
          </form>

          {message ? (
            <p className="mt-4 border border-emerald-300/25 bg-emerald-400/10 px-3 py-2 text-sm text-emerald-300">
              {message}
            </p>
          ) : null}
          {error ? (
            <p className="mt-4 border border-rose-300/25 bg-rose-400/10 px-3 py-2 text-sm text-rose-300">
              {error}
            </p>
          ) : null}
        </section>
      ) : null}

      <section className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] animate-in fade-in slide-in-from-bottom-3 duration-500 ease-out delay-200 p-6">
        {showLinks ? (
          <>
            <div className="mb-4 grid gap-3 sm:grid-cols-3">
              <div className="border border-cyan-300/15 bg-cyan-400/10 p-4">
                <p className="text-xs font-semibold tracking-[0.08em] text-cyan-300 sm:tracking-[0.14em]">
                  Total links
                </p>
                <p className="[font-family:var(--font-display)] mt-2 text-3xl text-foreground">
                  {totalCount}
                </p>
              </div>
              <div className="border border-emerald-300/15 bg-emerald-400/10 p-4">
                <p className="text-xs font-semibold tracking-[0.08em] text-emerald-300 sm:tracking-[0.14em]">
                  Enabled
                </p>
                <p className="[font-family:var(--font-display)] mt-2 text-3xl text-foreground">
                  {sortedItems.filter((item) => item.enabled).length}
                </p>
              </div>
              <div className="border border-amber-300/15 bg-amber-400/10 p-4">
                <p className="text-xs font-semibold tracking-[0.08em] text-amber-300 sm:tracking-[0.14em]">
                  Disabled
                </p>
                <p className="[font-family:var(--font-display)] mt-2 text-3xl text-foreground">
                  {sortedItems.filter((item) => !item.enabled).length}
                </p>
              </div>
            </div>

            <div className="mb-4 flex items-center justify-between gap-3">
              <h2 className="[font-family:var(--font-display)] text-2xl text-foreground">
                Existing links
              </h2>
              <span className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-xs tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Last updated first
              </span>
            </div>
            {loading ? <p className="text-sm text-muted-foreground">Loading...</p> : null}
            {!loading && sortedItems.length === 0 ? (
              <p className="text-sm text-muted-foreground">No links yet. Add one above.</p>
            ) : null}
            {!loading && sortedItems.length > 0 ? (
              <div className="grid gap-3">
                {sortedItems.map((item) => (
                  <article
                    key={item.id}
                    className="border border-[var(--app-soft-border)] bg-background/45 p-4 transition hover:border-primary/60"
                  >
                    <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
                      <div className="min-w-0 flex-1">
                        <p className="font-mono text-sm font-semibold text-cyan-300">
                          /{item.folderPath}/{item.slug}
                        </p>
                        <p className="mt-2 break-all text-sm text-foreground/85">
                          {item.destinationUrl}
                        </p>
                        <p className="mt-2 text-xs text-muted-foreground">
                          {item.statusCode} | {item.enabled ? "enabled" : "disabled"} | updated{" "}
                          {new Date(item.updatedAt).toLocaleString()}
                        </p>
                      </div>
                      <div className="flex shrink-0 flex-wrap items-center gap-2">
                        <Button
                          variant="outline"
                          size="sm"
                          className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
                          type="button"
                          onClick={() => onEdit(item)}
                          disabled={actionId === item.id || saving}
                        >
                          Edit
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
                          type="button"
                          onClick={() => onToggleEnabled(item)}
                          disabled={actionId === item.id || saving}
                        >
                          {item.enabled ? "Disable" : "Enable"}
                        </Button>
                        <Button
                          variant="destructive"
                          size="sm"
                          className="inline-flex items-center justify-center border border-rose-300/30 bg-rose-500/20 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-rose-300 transition hover:border-rose-300/60"
                          type="button"
                          onClick={() => onDelete(item)}
                          disabled={actionId === item.id || saving}
                        >
                          Delete
                        </Button>
                      </div>
                    </div>
                  </article>
                ))}
              </div>
            ) : null}
          </>
        ) : null}

        {showImages ? (
          <div className="mt-8 border-t border-[var(--app-soft-border)] pt-6">
            <div className="mb-4 flex items-center justify-between gap-3">
              <h2 className="[font-family:var(--font-display)] text-2xl text-foreground">
                Recent uploads
              </h2>
              <span className="border border-[var(--app-soft-border)] bg-[var(--app-pill-bg)] px-3 py-1 text-xs font-semibold uppercase tracking-[0.11em] text-xs tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
                Last 30
              </span>
            </div>
            {recentUploads === undefined ? (
              <p className="text-sm text-muted-foreground">Loading uploads...</p>
            ) : recentUploads.length === 0 ? (
              <p className="text-sm text-muted-foreground">No uploads found.</p>
            ) : (
              <div className="grid gap-3">
                {recentUploads.map(
                  (upload: {
                    id: string;
                    userId: string;
                    storageId: string;
                    createdAt: number;
                  }) => (
                    <article
                      key={upload.id}
                      className="border border-[var(--app-soft-border)] bg-background/45 p-4 transition hover:border-primary/60"
                    >
                      <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
                        <div className="min-w-0 flex-1">
                          <p className="font-mono text-xs text-cyan-300">{upload.storageId}</p>
                          <p className="mt-2 text-xs text-muted-foreground">
                            owner: {upload.userId}
                          </p>
                          <p className="mt-1 text-xs text-muted-foreground">
                            uploaded {new Date(upload.createdAt).toLocaleString()}
                          </p>
                        </div>
                        <div className="flex shrink-0 flex-wrap items-center gap-2">
                          <a
                            className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
                            href={toImageUrl(upload.storageId)}
                            rel="noreferrer"
                            target="_blank"
                          >
                            Open
                          </a>
                          <Button
                            variant="destructive"
                            size="sm"
                            className="inline-flex items-center justify-center border border-rose-300/30 bg-rose-500/20 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-rose-300 transition hover:border-rose-300/60 disabled:opacity-60"
                            type="button"
                            onClick={() => onDeleteUpload(upload)}
                            disabled={uploadActionId === upload.id}
                          >
                            {uploadActionId === upload.id ? "Deleting..." : "Delete"}
                          </Button>
                        </div>
                      </div>
                    </article>
                  ),
                )}
              </div>
            )}
            {uploadMessage ? (
              <p className="mt-4 border border-emerald-300/25 bg-emerald-400/10 px-3 py-2 text-sm text-emerald-300">
                {uploadMessage}
              </p>
            ) : null}
            {uploadError ? (
              <p className="mt-4 border border-rose-300/25 bg-rose-400/10 px-3 py-2 text-sm text-rose-300">
                {uploadError}
              </p>
            ) : null}
          </div>
        ) : null}
      </section>
    </div>
  );
}
