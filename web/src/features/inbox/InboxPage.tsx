import { useCallback, useEffect, useRef, useState } from "react";
import {
  createInboxItem,
  deleteInboxItem,
  enrichInboxItem,
  listInboxItems,
  updateInboxItem,
} from "../../lib/api";
import type {
  CreateItemPayload,
  DiscoveryItem,
  InboxCounts,
  ItemCategory,
  ItemStatus,
  UpdateItemPayload,
} from "../../lib/types";
import { CaptureForm } from "./CaptureForm";
import { InboxFilters } from "./InboxFilters";
import { InboxItemRow } from "./InboxItemRow";

const EMPTY_COUNTS: InboxCounts = {
  all: 0,
  inbox: 0,
  trying: 0,
  useful: 0,
  archived: 0,
};

export function InboxPage() {
  const [items, setItems] = useState<DiscoveryItem[]>([]);
  const [counts, setCounts] = useState<InboxCounts>(EMPTY_COUNTS);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);

  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState<ItemStatus | "all">("all");
  const [categoryFilter, setCategoryFilter] = useState<ItemCategory | "all">("all");
  const [tagFilter, setTagFilter] = useState<string | null>(null);

  const searchInputRef = useRef<HTMLInputElement | null>(null);

  const fetchItems = useCallback(async () => {
    setLoading(true);
    setLoadError(null);
    try {
      const response = await listInboxItems({
        q: query,
        status: statusFilter,
        category: categoryFilter,
        tag: tagFilter ?? undefined,
      });
      setItems(response.items);
      setCounts(response.counts);
    } catch (err) {
      setLoadError(
        err instanceof Error ? err.message : "Failed to load Discovery Inbox."
      );
    } finally {
      setLoading(false);
    }
  }, [query, statusFilter, categoryFilter, tagFilter]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      void fetchItems();
    }, 120);
    return () => window.clearTimeout(timer);
  }, [fetchItems]);

  // Press '/' outside form inputs to jump to inbox search.
  useEffect(() => {
    function handleGlobalKey(event: KeyboardEvent) {
      if (event.key !== "/" || event.ctrlKey || event.metaKey || event.altKey) {
        return;
      }
      const target = event.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }
      event.preventDefault();
      searchInputRef.current?.focus();
    }
    window.addEventListener("keydown", handleGlobalKey);
    return () => window.removeEventListener("keydown", handleGlobalKey);
  }, []);

  async function handleCreate(payload: CreateItemPayload) {
    await createInboxItem(payload);
    await fetchItems();
  }

  async function handleUpdate(id: string, payload: UpdateItemPayload) {
    await updateInboxItem(id, payload);
    await fetchItems();
  }

  async function handleRefreshMetadata(id: string) {
    await enrichInboxItem(id);
    await fetchItems();
  }

  async function handleDelete(id: string) {
    await deleteInboxItem(id);
    await fetchItems();
  }

  const hasActiveFilter =
    Boolean(query.trim()) ||
    statusFilter !== "all" ||
    categoryFilter !== "all" ||
    Boolean(tagFilter);

  function resetFilters() {
    setQuery("");
    setStatusFilter("all");
    setCategoryFilter("all");
    setTagFilter(null);
  }

  return (
    <div className="space-y-6">
      <CaptureForm onSubmit={handleCreate} />

      <div className="space-y-4">
        <InboxFilters
          searchInputRef={searchInputRef}
          query={query}
          onQueryChange={setQuery}
          statusFilter={statusFilter}
          onStatusChange={setStatusFilter}
          categoryFilter={categoryFilter}
          onCategoryChange={setCategoryFilter}
          counts={counts}
        />

        {tagFilter && (
          <div className="flex flex-wrap items-center gap-2 text-sm">
            <span style={{ color: "var(--text-secondary)" }}>
              Filtered by tag:
            </span>
            <span className="wb-chip font-mono">#{tagFilter}</span>
            <button
              type="button"
              onClick={() => setTagFilter(null)}
              className="wb-btn-secondary text-xs"
            >
              Remove tag filter
            </button>
          </div>
        )}

        {loading && (
          <div
            role="status"
            className="wb-panel p-6 text-sm"
            style={{ color: "var(--text-secondary)" }}
          >
            Loading saved items...
          </div>
        )}

        {!loading && loadError && (
          <div
            role="alert"
            className="wb-panel flex flex-wrap items-center justify-between gap-3 p-5"
            style={{ borderColor: "var(--status-err)" }}
          >
            <div className="space-y-1">
              <p className="font-semibold" style={{ color: "var(--status-err)" }}>
                Failed to load inbox
              </p>
              <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                {loadError}
              </p>
            </div>
            <button
              type="button"
              onClick={() => void fetchItems()}
              className="wb-btn-secondary"
            >
              Retry
            </button>
          </div>
        )}

        {!loading && !loadError && items.length === 0 && (
          <div className="wb-panel p-6 space-y-3">
            {hasActiveFilter ? (
              <>
                <p className="font-medium">No items match your current filter.</p>
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  Try adjusting your search query, category, or status tab.
                </p>
                <button
                  type="button"
                  onClick={resetFilters}
                  className="wb-btn-secondary"
                >
                  Reset filters
                </button>
              </>
            ) : (
              <>
                <p className="font-medium">No saved links yet.</p>
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  Paste a GitHub repo, SKILL.md URL, or article into the form above to build your local inbox.
                </p>
              </>
            )}
          </div>
        )}

        {!loading && !loadError && items.length > 0 && (
          <div className="space-y-3">
            {items.map((item) => (
              <InboxItemRow
                key={item.id}
                item={item}
                onUpdate={handleUpdate}
                onRefreshMetadata={handleRefreshMetadata}
                onDelete={handleDelete}
                onFilterByTag={(tag) => setTagFilter(tag)}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}
