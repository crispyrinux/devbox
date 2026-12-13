import type { RefObject } from "react";
import type { InboxCounts, ItemCategory, ItemStatus } from "../../lib/types";

interface InboxFiltersProps {
  searchInputRef: RefObject<HTMLInputElement | null>;
  query: string;
  onQueryChange: (value: string) => void;
  statusFilter: ItemStatus | "all";
  onStatusChange: (status: ItemStatus | "all") => void;
  categoryFilter: ItemCategory | "all";
  onCategoryChange: (category: ItemCategory | "all") => void;
  counts: InboxCounts;
}

const STATUS_TABS: Array<{ key: ItemStatus | "all"; label: string }> = [
  { key: "all", label: "All" },
  { key: "inbox", label: "Inbox" },
  { key: "trying", label: "Trying" },
  { key: "useful", label: "Useful" },
  { key: "archived", label: "Archived" },
];

const CATEGORY_FILTERS: Array<{ key: ItemCategory | "all"; label: string }> = [
  { key: "all", label: "All categories" },
  { key: "repo", label: "Repo" },
  { key: "skill", label: "Skill" },
  { key: "tool", label: "Tool" },
  { key: "article", label: "Article" },
  { key: "video", label: "Video" },
];

export function InboxFilters({
  searchInputRef,
  query,
  onQueryChange,
  statusFilter,
  onStatusChange,
  categoryFilter,
  onCategoryChange,
  counts,
}: InboxFiltersProps) {
  return (
    <section aria-label="Search and filter inbox" className="space-y-3">
      <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
        <div className="relative md:col-span-8">
          <label htmlFor="inbox-search" className="sr-only">
            Search saved items
          </label>
          <input
            ref={searchInputRef}
            id="inbox-search"
            type="search"
            value={query}
            onChange={(e) => onQueryChange(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") {
                if (query) {
                  onQueryChange("");
                } else {
                  e.currentTarget.blur();
                }
              }
            }}
            placeholder="Search title, URL, tags, notes (press / to focus)"
            className="wb-input w-full pr-16"
          />
          {query && (
            <button
              type="button"
              onClick={() => onQueryChange("")}
              className="absolute top-1/2 right-2 -translate-y-1/2 rounded-[2px] border px-2 py-1 text-xs cursor-pointer"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-default)",
                color: "var(--text-primary)",
              }}
            >
              Clear
            </button>
          )}
        </div>

        <div className="md:col-span-4">
          <label htmlFor="inbox-category-filter" className="sr-only">
            Filter by category
          </label>
          <select
            id="inbox-category-filter"
            value={categoryFilter}
            onChange={(e) =>
              onCategoryChange(e.target.value as ItemCategory | "all")
            }
            className="wb-input w-full"
          >
            {CATEGORY_FILTERS.map((opt) => (
              <option key={opt.key} value={opt.key}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>
      </div>

      <div
        role="tablist"
        aria-label="Filter by status"
        className="flex flex-wrap items-center gap-2"
      >
        {STATUS_TABS.map((tab) => {
          const active = statusFilter === tab.key;
          const count = counts[tab.key];
          return (
            <button
              key={tab.key}
              role="tab"
              type="button"
              aria-selected={active}
              onClick={() => onStatusChange(tab.key)}
              className="min-h-[44px] rounded-[4px] border px-3 py-2 text-sm font-medium transition-colors cursor-pointer"
              style={
                active
                  ? {
                      backgroundColor: "var(--accent-primary)",
                      borderColor: "var(--accent-primary)",
                      color: "var(--accent-ink)",
                    }
                  : {
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-default)",
                      color: "var(--text-primary)",
                    }
              }
            >
              <span>{tab.label}</span>{" "}
              <span className="font-mono text-xs tabular-nums opacity-90">
                ({count})
              </span>
            </button>
          );
        })}
      </div>
    </section>
  );
}
