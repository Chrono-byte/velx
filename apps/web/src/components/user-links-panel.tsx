import { api } from "@velx-us/backend/convex/_generated/api";
import type { Id } from "@velx-us/backend/convex/_generated/dataModel";
import { useMutation, useQuery } from "convex/react";
import type { FormEvent } from "react";
import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";

type FormState = {
  folderPath: string;
  slug: string;
  destinationUrl: string;
  enabled: boolean;
};

type LinkRow = {
  id: Id<"links">;
  folderPath: string;
  slug: string;
  destinationUrl: string;
  enabled: boolean;
  updatedAt: number;
};

const initialForm: FormState = {
  folderPath: "go",
  slug: "",
  destinationUrl: "",
  enabled: true,
};

function normalizeFoldersInput(value: string): string[] {
  return value
    .split("/")
    .map((segment) => segment.trim())
    .filter(Boolean);
}

export function UserLinksPanel() {
  const myLinks = useQuery(api.links.listMine);
  const upsertMine = useMutation(api.links.upsertMine);
  const setEnabledMine = useMutation(api.links.setEnabledMine);
  const removeMine = useMutation(api.links.removeMine);

  const [form, setForm] = useState<FormState>(initialForm);
  const [saving, setSaving] = useState(false);
  const [editingId, setEditingId] = useState<string>("");
  const [actionId, setActionId] = useState<string>("");
  const [message, setMessage] = useState<string>("");
  const [error, setError] = useState<string>("");

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaving(true);
    setMessage("");
    setError("");

    try {
      const folders = normalizeFoldersInput(form.folderPath);
      await upsertMine({
        folders,
        slug: form.slug,
        destinationUrl: form.destinationUrl,
        statusCode: 307,
        enabled: form.enabled,
      });
      setMessage(`Saved /${form.folderPath}/${form.slug}`);
      setForm((current) => ({ ...current, slug: "", destinationUrl: "" }));
      setEditingId("");
    } catch (submitError) {
      setError(submitError instanceof Error ? submitError.message : "Save failed");
    } finally {
      setSaving(false);
    }
  }

  function onEdit(link: LinkRow) {
    setForm({
      folderPath: link.folderPath,
      slug: link.slug,
      destinationUrl: link.destinationUrl,
      enabled: link.enabled,
    });
    setEditingId(link.id);
    setMessage("");
    setError("");
  }

  function onCancelEdit() {
    setForm(initialForm);
    setEditingId("");
    setMessage("");
    setError("");
  }

  async function onToggleEnabled(link: LinkRow) {
    setActionId(link.id);
    setMessage("");
    setError("");
    try {
      await setEnabledMine({ id: link.id, enabled: !link.enabled });
    } catch (toggleError) {
      setError(toggleError instanceof Error ? toggleError.message : "Update failed");
    } finally {
      setActionId("");
    }
  }

  async function onDelete(link: LinkRow) {
    const confirmed = window.confirm(`Delete /${link.folderPath}/${link.slug}?`);
    if (!confirmed) {
      return;
    }
    setActionId(link.id);
    setMessage("");
    setError("");
    try {
      await removeMine({ id: link.id });
      if (editingId === link.id) {
        onCancelEdit();
      }
    } catch (deleteError) {
      setError(deleteError instanceof Error ? deleteError.message : "Delete failed");
    } finally {
      setActionId("");
    }
  }

  return (
    <div className="grid gap-6">
      <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
        <p className="text-xs font-semibold tracking-[0.12em] text-muted-foreground sm:tracking-[0.18em]">
          Create or update link
        </p>
        <form className="mt-4 grid gap-4 sm:grid-cols-2" onSubmit={onSubmit}>
          <Label className="grid gap-1 text-sm">
            <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
              Folders
            </span>
            <Input
              className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground"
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
              className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground"
              value={form.slug}
              onChange={(event) => setForm((current) => ({ ...current, slug: event.target.value }))}
              placeholder="my-link"
              required
            />
          </Label>
          <Label className="grid gap-1 text-sm sm:col-span-2">
            <span className="text-xs font-semibold tracking-[0.08em] text-muted-foreground sm:tracking-[0.14em]">
              Destination URL
            </span>
            <Input
              className="h-11 rounded-xl border border-[var(--app-soft-border)] bg-background/70 px-3 text-sm text-foreground"
              value={form.destinationUrl}
              onChange={(event) =>
                setForm((current) => ({ ...current, destinationUrl: event.target.value }))
              }
              placeholder="https://example.com"
              required
            />
          </Label>
          <Label className="flex items-center gap-2 text-sm text-muted-foreground">
            <Checkbox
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
              {saving ? "Saving..." : editingId ? "Update link" : "Create link"}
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
        {message ? <p className="mt-3 text-xs text-emerald-300">{message}</p> : null}
        {error ? <p className="mt-3 text-xs text-rose-300">{error}</p> : null}
      </div>

      <div className="relative overflow-hidden border border-[var(--app-soft-border)] bg-[linear-gradient(155deg,var(--app-surface-subtle-start),var(--app-surface-subtle-end))] rounded-2xl p-4">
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
            No links yet. Create your first link above.
          </p>
        ) : (
          <div className="grid gap-3">
            {myLinks.map((link: LinkRow) => (
              <article
                key={link.id}
                className="border border-[var(--app-soft-border)] bg-background/45 p-3"
              >
                <p className="font-mono text-sm text-primary">
                  /{link.folderPath}/{link.slug}
                </p>
                <p className="mt-1 break-all text-sm text-foreground/85">{link.destinationUrl}</p>
                <p className="mt-1 text-xs text-muted-foreground">
                  {link.enabled ? "enabled" : "disabled"} | updated{" "}
                  {new Date(link.updatedAt).toLocaleString()}
                </p>
                <div className="mt-3 flex flex-wrap gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
                    type="button"
                    onClick={() => onEdit(link)}
                    disabled={actionId === link.id || saving}
                  >
                    Edit
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    className="inline-flex items-center justify-center border border-[var(--app-soft-border)] bg-background/35 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-foreground transition hover:border-primary hover:text-primary"
                    type="button"
                    onClick={() => onToggleEnabled(link)}
                    disabled={actionId === link.id || saving}
                  >
                    {link.enabled ? "Disable" : "Enable"}
                  </Button>
                  <Button
                    variant="destructive"
                    size="sm"
                    className="inline-flex items-center justify-center border border-rose-300/30 bg-rose-500/20 px-3 py-1.5 text-xs font-semibold uppercase tracking-[0.11em] text-rose-300 transition hover:border-rose-300/60"
                    type="button"
                    onClick={() => onDelete(link)}
                    disabled={actionId === link.id || saving}
                  >
                    Delete
                  </Button>
                </div>
              </article>
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
