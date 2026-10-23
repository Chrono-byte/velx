import { Panel } from "@/components/layout/surface";
import { LinkEditorFields } from "@/components/link-editor-fields";
import { useLinkManager } from "@/components/use-link-manager";
import { api } from "@velx-us/backend/convex/_generated/api";
import type { Id } from "@velx-us/backend/convex/_generated/dataModel";
import { useMutation, useQuery } from "convex/react";
import { useMemo, useState } from "react";

import { Button } from "@/components/ui/button";

type UploadRow = {
  id: Id<"imageUploads">;
  userId: string;
  storageId: Id<"_storage">;
  createdAt: number;
};

export function AdminPanel({ section = "all" }: { section?: "all" | "links" | "images" }) {
  const links = useQuery(api.links.list);
  const upsert = useMutation(api.links.upsert);
  const setEnabled = useMutation(api.links.setEnabled);
  const assignUnownedToMe = useMutation(api.links.assignUnownedToMe);
  const remove = useMutation(api.links.remove);
  const rollSignupCode = useMutation(api.signupCodes.roll);
  const recentUploads = useQuery(api.imageUploads.listAllRecent, { limit: 30 });
  const deleteAnyUpload = useMutation(api.imageUploads.deleteAny);

  const {
    form,
    setForm,
    saving,
    actionId,
    message,
    setMessage,
    error,
    setError,
    editingId,
    onSubmit,
    onEdit,
    onCancelEdit,
    onToggleEnabled,
    onDelete,
  } = useLinkManager({
    save: upsert,
    setEnabled,
    remove,
    savedMessage: (form) => `Saved ${form.folderPath}/${form.slug}`,
  });
  const [latestSignupCode, setLatestSignupCode] = useState<string>("");
  const [generatingCode, setGeneratingCode] = useState(false);
  const [assigningUnowned, setAssigningUnowned] = useState(false);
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

  async function onAssignUnownedToMe() {
    const confirmed = window.confirm("Assign every unowned link to your account?");
    if (!confirmed) {
      return;
    }

    setAssigningUnowned(true);
    setError("");
    setMessage("");

    try {
      const result = await assignUnownedToMe({});
      setMessage(
        `Assigned ${result.assigned} unowned link${result.assigned === 1 ? "" : "s"} to you`,
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : "Unable to assign links");
    } finally {
      setAssigningUnowned(false);
    }
  }

  async function onDeleteUpload(upload: UploadRow) {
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
        <Panel className="p-6 lg:sticky lg:top-6">
          <div>
            <h2 className="font-semibold tracking-tight text-2xl text-foreground">
              Create or update link
            </h2>
          </div>

          <div className="rounded-xl mt-4 border border-(--app-soft-border) bg-background/45 p-3">
            <p className="text-xs font-semibold text-muted-foreground">Signup code</p>
            <p className="mt-2 text-sm text-muted-foreground">
              Generate a one-time signup code for new users.
            </p>
            <div className="mt-3 flex flex-wrap items-center gap-2">
              <Button type="button" onClick={onRollSignupCode} disabled={generatingCode}>
                {generatingCode ? "Rolling..." : "Roll new code"}
              </Button>
              {latestSignupCode ? (
                <code className="border border-(--app-soft-border) bg-background px-3 py-2 text-sm text-primary">
                  {latestSignupCode}
                </code>
              ) : null}
            </div>
          </div>

          <div className="rounded-xl mt-4 border border-(--app-soft-border) bg-background/45 p-3">
            <p className="text-xs font-semibold text-muted-foreground">Link ownership</p>
            <p className="mt-2 text-sm text-muted-foreground">
              Attach every unowned link to your current user account.
            </p>
            <Button
              className="mt-3"
              type="button"
              onClick={onAssignUnownedToMe}
              disabled={assigningUnowned}
            >
              {assigningUnowned ? "Assigning..." : "Assign unowned links to me"}
            </Button>
          </div>

          <form className="mt-6 grid gap-4 sm:grid-cols-2" onSubmit={onSubmit}>
            <LinkEditorFields
              form={form}
              onChange={setForm}
              includeStatusCode
              inputClassName="h-11 rounded-xl border border-(--app-soft-border) bg-background/70 px-3 text-sm text-foreground shadow-sm transition focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary/50"
              checkboxClassName="h-4 w-4 rounded border-(--app-soft-border) bg-background text-primary focus-visible:ring-2 focus-visible:ring-primary/40"
            />
            <div className="mt-1 flex flex-wrap items-center gap-2 sm:col-span-2">
              <Button type="submit" disabled={saving}>
                {saving ? "Saving..." : editingId ? "Update link" : "Save link"}
              </Button>
              {editingId ? (
                <Button variant="outline" type="button" onClick={onCancelEdit}>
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
        </Panel>
      ) : null}

      <Panel className="p-6">
        {showLinks ? (
          <>
            <div className="mb-4 grid gap-3 sm:grid-cols-3">
              <div className="rounded-xl border border-border bg-background/40 p-4">
                <p className="text-xs font-semibold text-primary">Total links</p>
                <p className="font-semibold tracking-tight mt-2 text-3xl text-foreground">
                  {totalCount}
                </p>
              </div>
              <div className="rounded-xl border border-border bg-background/40 p-4">
                <p className="text-xs font-medium text-muted-foreground">Enabled</p>
                <p className="font-semibold tracking-tight mt-2 text-3xl text-foreground">
                  {sortedItems.filter((item) => item.enabled).length}
                </p>
              </div>
              <div className="rounded-xl border border-border bg-background/40 p-4">
                <p className="text-xs font-medium text-muted-foreground">Disabled</p>
                <p className="font-semibold tracking-tight mt-2 text-3xl text-foreground">
                  {sortedItems.filter((item) => !item.enabled).length}
                </p>
              </div>
            </div>

            <div className="mb-4">
              <h2 className="font-semibold tracking-tight text-2xl text-foreground">
                Existing links
              </h2>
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
                    className="rounded-xl border border-(--app-soft-border) bg-background/45 p-4 transition hover:border-primary/60"
                  >
                    <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
                      <div className="min-w-0 flex-1">
                        <p className="font-mono text-sm font-semibold text-primary">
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
                          type="button"
                          onClick={() => onEdit(item)}
                          disabled={actionId === item.id || saving}
                        >
                          Edit
                        </Button>
                        <Button
                          variant="outline"
                          size="sm"
                          type="button"
                          onClick={() => onToggleEnabled(item)}
                          disabled={actionId === item.id || saving}
                        >
                          {item.enabled ? "Disable" : "Enable"}
                        </Button>
                        <Button
                          variant="destructive"
                          size="sm"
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
          <div className="mt-8 border-t border-(--app-soft-border) pt-6">
            <div className="mb-4">
              <h2 className="font-semibold tracking-tight text-2xl text-foreground">
                Recent uploads
              </h2>
            </div>
            {recentUploads === undefined ? (
              <p className="text-sm text-muted-foreground">Loading uploads...</p>
            ) : recentUploads.length === 0 ? (
              <p className="text-sm text-muted-foreground">No uploads found.</p>
            ) : (
              <div className="grid gap-3">
                {recentUploads.map((upload: UploadRow) => (
                  <article
                    key={upload.id}
                    className="rounded-xl border border-(--app-soft-border) bg-background/45 p-4 transition hover:border-primary/60"
                  >
                    <div className="flex flex-col gap-4 xl:flex-row xl:items-start xl:justify-between">
                      <div className="min-w-0 flex-1">
                        <p className="font-mono text-xs text-primary">{upload.storageId}</p>
                        <p className="mt-2 text-xs text-muted-foreground">owner: {upload.userId}</p>
                        <p className="mt-1 text-xs text-muted-foreground">
                          uploaded {new Date(upload.createdAt).toLocaleString()}
                        </p>
                      </div>
                      <div className="flex shrink-0 flex-wrap items-center gap-2">
                        <a
                          className="rounded-full inline-flex items-center justify-center border border-(--app-soft-border) bg-background/35 px-3 py-1.5 text-xs font-semibold text-foreground transition hover:border-primary hover:text-primary"
                          href={toImageUrl(upload.storageId)}
                          rel="noreferrer"
                          target="_blank"
                        >
                          Open
                        </a>
                        <Button
                          variant="destructive"
                          size="sm"
                          type="button"
                          onClick={() => onDeleteUpload(upload)}
                          disabled={uploadActionId === upload.id}
                        >
                          {uploadActionId === upload.id ? "Deleting..." : "Delete"}
                        </Button>
                      </div>
                    </div>
                  </article>
                ))}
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
      </Panel>
    </div>
  );
}
