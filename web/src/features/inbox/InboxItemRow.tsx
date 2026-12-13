import { useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import type {
  DiscoveryItem,
  ItemCategory,
  ItemStatus,
  UpdateItemPayload,
} from "../../lib/types";

interface InboxItemRowProps {
  item: DiscoveryItem;
  onUpdate: (id: string, payload: UpdateItemPayload) => Promise<void>;
  onRefreshMetadata: (id: string) => Promise<void>;
  onDelete: (id: string) => Promise<void>;
  onFilterByTag: (tag: string) => void;
}

const STATUS_OPTIONS: Array<{ value: ItemStatus; label: string }> = [
  { value: "inbox", label: "Inbox" },
  { value: "trying", label: "Trying" },
  { value: "useful", label: "Useful" },
  { value: "archived", label: "Archived" },
];

const CATEGORY_OPTIONS: Array<{ value: ItemCategory; label: string }> = [
  { value: "repo", label: "Repo" },
  { value: "skill", label: "Skill" },
  { value: "tool", label: "Tool" },
  { value: "article", label: "Article" },
  { value: "video", label: "Video" },
];

function formatDate(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
}

export function InboxItemRow({
  item,
  onUpdate,
  onRefreshMetadata,
  onDelete,
  onFilterByTag,
}: InboxItemRowProps) {
  const [editing, setEditing] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [busy, setBusy] = useState(false);
  const [rowError, setRowError] = useState<string | null>(null);

  const [editTitle, setEditTitle] = useState(item.title);
  const [editCategory, setEditCategory] = useState<ItemCategory>(item.category);
  const [editTags, setEditTags] = useState(item.tags.join(", "));
  const [editNotes, setEditNotes] = useState(item.notes);

  const isGitHub = Boolean(item.github_owner && item.github_repo);

  async function handleStatusChange(nextStatus: ItemStatus) {
    setBusy(true);
    setRowError(null);
    try {
      await onUpdate(item.id, { status: nextStatus });
    } catch (err) {
      setRowError(err instanceof Error ? err.message : "Failed to update status.");
    } finally {
      setBusy(false);
    }
  }

  async function handleSaveEdit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedTitle = editTitle.trim();
    if (!trimmedTitle) {
      setRowError("Title cannot be empty.");
      return;
    }

    setBusy(true);
    setRowError(null);
    try {
      const parsedTags = editTags
        .split(",")
        .map((t) => t.trim())
        .filter(Boolean);
      await onUpdate(item.id, {
        title: trimmedTitle,
        category: editCategory,
        tags: parsedTags,
        notes: editNotes.trim(),
      });
      setEditing(false);
    } catch (err) {
      setRowError(err instanceof Error ? err.message : "Failed to save changes.");
    } finally {
      setBusy(false);
    }
  }

  async function handleRefresh() {
    setBusy(true);
    setRowError(null);
    try {
      await onRefreshMetadata(item.id);
    } catch (err) {
      setRowError(
        err instanceof Error ? err.message : "GitHub metadata refresh failed."
      );
    } finally {
      setBusy(false);
    }
  }

  async function handleDelete() {
    setBusy(true);
    setRowError(null);
    try {
      await onDelete(item.id);
    } catch (err) {
      setRowError(err instanceof Error ? err.message : "Failed to delete item.");
      setBusy(false);
    }
  }

  return (
    <article
      className="rounded-[6px] border p-4"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-subtle)",
      }}
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          setEditing(false);
          setConfirmDelete(false);
        }
      }}
    >
      <div className="flex flex-col gap-3 lg:flex-row lg:items-start lg:justify-between">
        <div className="min-w-0 flex-1 space-y-2">
          <div className="flex flex-wrap items-center gap-2">
            <StatusTag tone="accent" label={item.category.toUpperCase()} />
            {item.language && (
              <span
                className="font-mono text-xs"
                style={{ color: "var(--text-secondary)" }}
              >
                {item.language}
              </span>
            )}
            {item.stars !== null && (
              <span
                className="font-mono text-xs tabular-nums"
                style={{ color: "var(--text-secondary)" }}
              >
                {item.stars.toLocaleString()} stars
              </span>
            )}
            {item.enrichment_status === "failed" && (
              <StatusTag tone="err" label="METADATA FAILED" />
            )}
            <span
              className="font-mono text-xs tabular-nums"
              style={{ color: "var(--text-secondary)" }}
            >
              {formatDate(item.created_at)}
            </span>
          </div>

          <div className="min-w-0">
            <a
              href={item.url}
              target="_blank"
              rel="noopener noreferrer"
              className="break-words text-base font-semibold underline decoration-[var(--border-default)] underline-offset-4 hover:decoration-[var(--accent-primary)]"
              style={{ color: "var(--text-primary)" }}
            >
              {item.title}
            </a>
            <p
              className="mt-0.5 break-all font-mono text-xs"
              style={{ color: "var(--text-secondary)" }}
            >
              {item.url}
            </p>
          </div>

          {item.description && (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              {item.description}
            </p>
          )}

          {item.notes && (
            <div
              className="rounded-[4px] border-l-2 px-3 py-1.5 text-sm"
              style={{
                borderColor: "var(--accent-primary)",
                backgroundColor: "var(--bg-surface)",
              }}
            >
              {item.notes}
            </div>
          )}

          {item.tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5">
              {item.tags.map((tag) => (
                <button
                  key={tag}
                  type="button"
                  onClick={() => onFilterByTag(tag)}
                  className="wb-chip font-mono hover:border-[var(--accent-primary)] cursor-pointer"
                  title={`Filter by tag ${tag}`}
                >
                  #{tag}
                </button>
              ))}
            </div>
          )}
        </div>

        <div className="flex flex-wrap items-center gap-2 lg:flex-nowrap lg:justify-end">
          <label htmlFor={`status-${item.id}`} className="sr-only">
            Item status
          </label>
          <select
            id={`status-${item.id}`}
            disabled={busy}
            value={item.status}
            onChange={(e) => handleStatusChange(e.target.value as ItemStatus)}
            className="wb-input text-sm"
          >
            {STATUS_OPTIONS.map((opt) => (
              <option key={opt.value} value={opt.value}>
                {opt.label}
              </option>
            ))}
          </select>

          {isGitHub && (
            <button
              type="button"
              disabled={busy}
              onClick={handleRefresh}
              className="wb-btn-secondary"
            >
              Refresh
            </button>
          )}

          <button
            type="button"
            disabled={busy}
            onClick={() => {
              setEditTitle(item.title);
              setEditCategory(item.category);
              setEditTags(item.tags.join(", "));
              setEditNotes(item.notes);
              setEditing((prev) => !prev);
              setConfirmDelete(false);
            }}
            className="wb-btn-secondary"
          >
            {editing ? "Close" : "Edit"}
          </button>

          {!confirmDelete ? (
            <button
              type="button"
              disabled={busy}
              onClick={() => {
                setConfirmDelete(true);
                setEditing(false);
              }}
              className="wb-btn-secondary"
            >
              Delete
            </button>
          ) : (
            <div className="flex items-center gap-2">
              <button
                type="button"
                disabled={busy}
                onClick={handleDelete}
                className="wb-btn-danger"
              >
                Confirm delete
              </button>
              <button
                type="button"
                disabled={busy}
                onClick={() => setConfirmDelete(false)}
                className="wb-btn-secondary"
              >
                Cancel
              </button>
            </div>
          )}
        </div>
      </div>

      {editing && (
        <form
          onSubmit={handleSaveEdit}
          className="mt-4 space-y-3 border-t pt-4"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
            <div className="md:col-span-8">
              <label
                htmlFor={`edit-title-${item.id}`}
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Title
              </label>
              <input
                id={`edit-title-${item.id}`}
                type="text"
                value={editTitle}
                onChange={(e) => setEditTitle(e.target.value)}
                className="wb-input w-full"
              />
            </div>

            <div className="md:col-span-4">
              <label
                htmlFor={`edit-cat-${item.id}`}
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Category
              </label>
              <select
                id={`edit-cat-${item.id}`}
                value={editCategory}
                onChange={(e) => setEditCategory(e.target.value as ItemCategory)}
                className="wb-input w-full"
              >
                {CATEGORY_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            <div>
              <label
                htmlFor={`edit-tags-${item.id}`}
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Tags (comma separated)
              </label>
              <input
                id={`edit-tags-${item.id}`}
                type="text"
                value={editTags}
                onChange={(e) => setEditTags(e.target.value)}
                className="wb-input w-full font-mono text-sm"
              />
            </div>

            <div>
              <label
                htmlFor={`edit-notes-${item.id}`}
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Notes
              </label>
              <input
                id={`edit-notes-${item.id}`}
                type="text"
                value={editNotes}
                onChange={(e) => setEditNotes(e.target.value)}
                className="wb-input w-full"
              />
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            <button type="submit" disabled={busy} className="wb-btn-primary">
              {busy ? "Saving..." : "Save changes"}
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => setEditing(false)}
              className="wb-btn-secondary"
            >
              Cancel
            </button>
          </div>
        </form>
      )}

      {rowError && (
        <p
          role="alert"
          className="mt-3 text-sm font-medium"
          style={{ color: "var(--status-err)" }}
        >
          {rowError}
        </p>
      )}
    </article>
  );
}
