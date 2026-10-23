import type { Id } from "@velx-us/backend/convex/_generated/dataModel";
import { useState, type FormEvent } from "react";

import {
  initialLinkForm,
  normalizeFoldersInput,
  type LinkFormState,
} from "@/components/link-editor-fields";

type Link = {
  id: Id<"links">;
  folderPath: string;
  slug: string;
  destinationUrl: string;
  enabled: boolean;
  statusCode?: 307 | 308;
};

export function useLinkManager({
  save,
  setEnabled,
  remove,
  savedMessage,
}: {
  save: (args: {
    folders: string[];
    slug: string;
    destinationUrl: string;
    statusCode: 307 | 308;
    enabled: boolean;
  }) => Promise<unknown>;
  setEnabled: (args: { id: Id<"links">; enabled: boolean }) => Promise<unknown>;
  remove: (args: { id: Id<"links"> }) => Promise<unknown>;
  savedMessage: (form: LinkFormState) => string;
}) {
  const [form, setForm] = useState(initialLinkForm);
  const [saving, setSaving] = useState(false);
  const [editingId, setEditingId] = useState<Id<"links"> | "">("");
  const [actionId, setActionId] = useState<Id<"links"> | "">("");
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");

  async function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setSaving(true);
    setMessage("");
    setError("");
    try {
      await save({ ...form, folders: normalizeFoldersInput(form.folderPath) });
      setMessage(savedMessage(form));
      setForm((current) => ({ ...current, slug: "", destinationUrl: "" }));
      setEditingId("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "Save failed");
    } finally {
      setSaving(false);
    }
  }

  function onEdit(link: Link) {
    setForm({
      folderPath: link.folderPath,
      slug: link.slug,
      destinationUrl: link.destinationUrl,
      enabled: link.enabled,
      statusCode: link.statusCode ?? 307,
    });
    setEditingId(link.id);
    setMessage("");
    setError("");
  }

  function onCancelEdit() {
    setForm(initialLinkForm);
    setEditingId("");
    setMessage("");
    setError("");
  }

  async function onToggleEnabled(link: Link) {
    setActionId(link.id);
    setMessage("");
    setError("");
    try {
      await setEnabled({ id: link.id, enabled: !link.enabled });
    } catch (err) {
      setError(err instanceof Error ? err.message : "Update failed");
    } finally {
      setActionId("");
    }
  }

  async function onDelete(link: Link) {
    if (!window.confirm(`Delete /${link.folderPath}/${link.slug}?`)) return;
    setActionId(link.id);
    setMessage("");
    setError("");
    try {
      await remove({ id: link.id });
      if (editingId === link.id) onCancelEdit();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Delete failed");
    } finally {
      setActionId("");
    }
  }

  return {
    form,
    setForm,
    saving,
    editingId,
    actionId,
    message,
    setMessage,
    error,
    setError,
    onSubmit,
    onEdit,
    onCancelEdit,
    onToggleEnabled,
    onDelete,
  };
}
