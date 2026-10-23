import { Panel } from "@/components/layout/surface";
import { LinkEditorFields } from "@/components/link-editor-fields";
import { useLinkManager } from "@/components/use-link-manager";
import { api } from "@velx-us/backend/convex/_generated/api";
import { useMutation, useQuery } from "convex/react";
import { Button } from "@/components/ui/button";

export function UserLinksPanel() {
  const myLinks = useQuery(api.links.listMine);
  const upsertMine = useMutation(api.links.upsertMine);
  const setEnabledMine = useMutation(api.links.setEnabledMine);
  const removeMine = useMutation(api.links.removeMine);

  const {
    form,
    setForm,
    saving,
    editingId,
    actionId,
    message,
    error,
    onSubmit,
    onEdit,
    onCancelEdit,
    onToggleEnabled,
    onDelete,
  } = useLinkManager({
    save: ({ folders, slug, destinationUrl, enabled }) =>
      upsertMine({ folders, slug, destinationUrl, enabled, statusCode: 307 }),
    setEnabled: setEnabledMine,
    remove: removeMine,
    savedMessage: (form) => `Saved /${form.folderPath}/${form.slug}`,
  });

  return (
    <div className="grid gap-6">
      <Panel className="p-4">
        <p className="text-xs font-semibold text-muted-foreground">Create or update link</p>
        <form className="mt-4 grid gap-4 sm:grid-cols-2" onSubmit={onSubmit}>
          <LinkEditorFields form={form} onChange={setForm} />
          <div className="mt-1 flex flex-wrap items-center gap-2 sm:col-span-2">
            <Button type="submit" disabled={saving}>
              {saving ? "Saving..." : editingId ? "Update link" : "Create link"}
            </Button>
            {editingId ? (
              <Button variant="outline" type="button" onClick={onCancelEdit}>
                Cancel
              </Button>
            ) : null}
          </div>
        </form>
        {message ? <p className="mt-3 text-xs text-emerald-300">{message}</p> : null}
        {error ? <p className="mt-3 text-xs text-rose-300">{error}</p> : null}
      </Panel>

      <Panel className="p-4">
        <div className="mb-3 flex items-center justify-between gap-3">
          <p className="text-xs font-semibold text-muted-foreground">Your links</p>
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
            {myLinks.map((link) => (
              <article
                key={link.id}
                className="rounded-xl border border-(--app-soft-border) bg-background/45 p-3"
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
                    type="button"
                    onClick={() => onEdit(link)}
                    disabled={actionId === link.id || saving}
                  >
                    Edit
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    type="button"
                    onClick={() => onToggleEnabled(link)}
                    disabled={actionId === link.id || saving}
                  >
                    {link.enabled ? "Disable" : "Enable"}
                  </Button>
                  <Button
                    variant="destructive"
                    size="sm"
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
      </Panel>
    </div>
  );
}
