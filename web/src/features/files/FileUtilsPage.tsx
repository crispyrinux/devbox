import { useCallback, useEffect, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  analyzeDiskUsage,
  applyBatchRename,
  fetchRenameHistory,
  previewBatchRename,
  scanDuplicateFiles,
  trashDuplicateFiles,
  undoBatchRename,
} from "../../lib/api";
import type {
  DiskUsageResponse,
  DuplicateScanResponse,
  RenamePreviewResponse,
  UndoBatchSummary,
} from "../../lib/types";

type FileTab = "duplicates" | "rename" | "disk";

const TABS: Array<{ id: FileTab; label: string }> = [
  { id: "duplicates", label: "Duplicate Finder" },
  { id: "rename", label: "Batch Rename" },
  { id: "disk", label: "Disk Usage" },
];

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const kb = bytes / 1024;
  if (kb < 1024) return `${kb.toFixed(1)} KB`;
  const mb = kb / 1024;
  if (mb < 1024) return `${mb.toFixed(2)} MB`;
  return `${(mb / 1024).toFixed(2)} GB`;
}

export function FileUtilsPage() {
  const [activeTab, setActiveTab] = useState<FileTab>("duplicates");
  const [rootDir, setRootDir] = useState<string>("");

  // Duplicate Finder state
  const [minSizeBytes, setMinSizeBytes] = useState<number>(1);
  const [dupMaxDepth, setDupMaxDepth] = useState<number>(8);
  const [includeHidden, setIncludeHidden] = useState<boolean>(false);
  const [dupBusy, setDupBusy] = useState<boolean>(false);
  const [dupResult, setDupResult] = useState<DuplicateScanResponse | null>(null);
  const [selectedTrash, setSelectedTrash] = useState<Set<string>>(new Set());
  const [confirmTrash, setConfirmTrash] = useState<boolean>(false);
  const [trashNotice, setTrashNotice] = useState<string | null>(null);

  // Batch Rename state
  const [includeSubdirs, setIncludeSubdirs] = useState<boolean>(false);
  const [findPattern, setFindPattern] = useState<string>("");
  const [replaceWith, setReplaceWith] = useState<string>("");
  const [useRegex, setUseRegex] = useState<boolean>(false);
  const [prefix, setPrefix] = useState<string>("");
  const [suffix, setSuffix] = useState<string>("");
  const [lowercase, setLowercase] = useState<boolean>(false);
  const [enableCounter, setEnableCounter] = useState<boolean>(false);
  const [counterStart, setCounterStart] = useState<number>(1);
  const [counterPad, setCounterPad] = useState<number>(3);
  const [renameBusy, setRenameBusy] = useState<boolean>(false);
  const [renamePreview, setRenamePreview] = useState<RenamePreviewResponse | null>(null);
  const [renameNotice, setRenameNotice] = useState<string | null>(null);
  const [undoHistory, setUndoHistory] = useState<UndoBatchSummary[]>([]);

  // Disk Usage state
  const [diskMaxDepth, setDiskMaxDepth] = useState<number>(6);
  const [diskBusy, setDiskBusy] = useState<boolean>(false);
  const [diskResult, setDiskResult] = useState<DiskUsageResponse | null>(null);

  const [error, setError] = useState<string | null>(null);

  const loadUndoHistory = useCallback(async () => {
    try {
      const list = await fetchRenameHistory();
      setUndoHistory(list);
    } catch {
      // Non-blocking history load
    }
  }, []);

  useEffect(() => {
    void loadUndoHistory();
  }, [loadUndoHistory]);

  async function handleScanDuplicates(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setTrashNotice(null);
    setConfirmTrash(false);
    if (!rootDir.trim()) {
      setError("Enter a local directory path to scan.");
      return;
    }

    setDupBusy(true);
    try {
      const res = await scanDuplicateFiles({
        root_dir: rootDir.trim(),
        min_size_bytes: minSizeBytes,
        max_depth: dupMaxDepth,
        include_hidden: includeHidden,
      });
      setDupResult(res);
      setSelectedTrash(new Set());
    } catch (err) {
      setError(err instanceof Error ? err.message : "Duplicate scan failed.");
    } finally {
      setDupBusy(false);
    }
  }

  function handleSelectExtraCopies() {
    if (!dupResult) return;
    const next = new Set<string>();
    for (const group of dupResult.groups) {
      for (const p of group.paths.slice(1)) {
        next.add(p);
      }
    }
    setSelectedTrash(next);
    setConfirmTrash(false);
  }

  async function handleMoveSelectedToTrash() {
    if (!dupResult || selectedTrash.size === 0) return;
    setError(null);
    setDupBusy(true);
    try {
      const res = await trashDuplicateFiles({
        root_dir: dupResult.root_dir,
        paths: Array.from(selectedTrash),
      });
      setTrashNotice(`Moved ${res.trashed_count} duplicate file(s) to the Recycle Bin.`);
      setSelectedTrash(new Set());
      setConfirmTrash(false);
      // Re-scan to show updated groups
      const updated = await scanDuplicateFiles({
        root_dir: dupResult.root_dir,
        min_size_bytes: minSizeBytes,
        max_depth: dupMaxDepth,
        include_hidden: includeHidden,
      });
      setDupResult(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed moving files to Recycle Bin.");
    } finally {
      setDupBusy(false);
    }
  }

  async function handleRenamePreview(e: FormEvent) {
    e.preventDefault();
    setError(null);
    setRenameNotice(null);
    if (!rootDir.trim()) {
      setError("Enter a local directory path before previewing renames.");
      return;
    }

    setRenameBusy(true);
    try {
      const res = await previewBatchRename({
        root_dir: rootDir.trim(),
        include_subdirs: includeSubdirs,
        find_pattern: findPattern || undefined,
        replace_with: replaceWith || undefined,
        use_regex: useRegex,
        prefix: prefix || undefined,
        suffix: suffix || undefined,
        lowercase,
        counter_start: enableCounter ? counterStart : undefined,
        counter_pad: enableCounter ? counterPad : undefined,
      });
      setRenamePreview(res);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Batch rename preview failed.");
    } finally {
      setRenameBusy(false);
    }
  }

  async function handleApplyRename() {
    if (!renamePreview) return;
    const ops = renamePreview.items
      .filter((i) => i.changed && !i.collision && !i.invalid_reason)
      .map((i) => ({ from: i.from, to: i.to }));
    if (ops.length === 0) return;

    setError(null);
    setRenameBusy(true);
    try {
      const res = await applyBatchRename({
        root_dir: renamePreview.root_dir,
        operations: ops,
      });
      setRenameNotice(
        `Renamed ${res.renamed_count} file(s). Undo entry recorded (id: ${res.undo_id.slice(0, 8)}).`
      );
      setRenamePreview(null);
      await loadUndoHistory();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed applying batch rename.");
    } finally {
      setRenameBusy(false);
    }
  }

  async function handleUndoRename(undoId: string) {
    setError(null);
    setRenameBusy(true);
    try {
      const res = await undoBatchRename(undoId);
      setRenameNotice(`Restored ${res.restored_count} original filename(s).`);
      await loadUndoHistory();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed undoing batch rename.");
    } finally {
      setRenameBusy(false);
    }
  }

  async function handleAnalyzeDisk(e?: FormEvent, overrideDir?: string) {
    e?.preventDefault();
    setError(null);
    const target = (overrideDir ?? rootDir).trim();
    if (!target) {
      setError("Enter a local directory path to analyze disk usage.");
      return;
    }

    setDiskBusy(true);
    try {
      const res = await analyzeDiskUsage({
        root_dir: target,
        max_depth: diskMaxDepth,
        top_n: 30,
      });
      setDiskResult(res);
      if (overrideDir) {
        setRootDir(res.root_dir);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Disk usage analysis failed.");
    } finally {
      setDiskBusy(false);
    }
  }

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-lg font-semibold tracking-tight">Local File Utilities</h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Find exact BLAKE3 duplicates with Recycle Bin safety, preview and undo batch renames, and analyze heavy folders locally.
          </p>
        </div>

        <div
          className="flex flex-wrap rounded-[4px] border p-1 gap-1"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-default)",
          }}
          role="tablist"
          aria-label="Local file tools"
        >
          {TABS.map((tab) => {
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => {
                  setActiveTab(tab.id);
                  setError(null);
                }}
                className="min-h-[44px] rounded-[3px] px-3.5 text-sm font-medium cursor-pointer"
                style={
                  active
                    ? {
                        backgroundColor: "var(--accent-primary)",
                        color: "var(--accent-ink)",
                      }
                    : {
                        backgroundColor: "transparent",
                        color: "var(--text-primary)",
                      }
                }
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      <section className="wb-panel p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <StatusTag tone="ok" label="PATH GUARDRAIL ACTIVE" />
          <StatusTag tone="neutral" label="RECYCLE BIN ONLY" />
          <StatusTag tone="neutral" label="BLAKE3 + RAYON" />
        </div>
        <div className="space-y-1.5">
          <label
            htmlFor="file-utils-root-dir"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Target local folder (absolute path; drive roots like C:\ and system folders like C:\Windows are blocked)
          </label>
          <input
            id="file-utils-root-dir"
            type="text"
            value={rootDir}
            onChange={(e) => {
              setRootDir(e.target.value);
              if (error) setError(null);
            }}
            placeholder="C:\Kuliah\Project\devbox\web\src"
            className="wb-input w-full font-mono text-sm min-h-[44px]"
          />
        </div>

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2.5 text-sm"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
            }}
          >
            {error}
          </div>
        )}
      </section>

      {activeTab === "duplicates" && (
        <div className="space-y-4">
          <form onSubmit={handleScanDuplicates} className="wb-panel p-4 sm:p-5 space-y-4">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div className="space-y-1.5">
                <label
                  htmlFor="dup-min-size"
                  className="block text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Minimum file size (bytes)
                </label>
                <input
                  id="dup-min-size"
                  type="number"
                  min={1}
                  value={minSizeBytes}
                  onChange={(e) => setMinSizeBytes(Math.max(1, Number(e.target.value) || 1))}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>

              <div className="space-y-1.5">
                <label
                  htmlFor="dup-max-depth"
                  className="block text-xs font-medium"
                  style={{ color: "var(--text-secondary)" }}
                >
                  Max folder depth (1-20)
                </label>
                <input
                  id="dup-max-depth"
                  type="number"
                  min={1}
                  max={20}
                  value={dupMaxDepth}
                  onChange={(e) => setDupMaxDepth(Math.min(20, Math.max(1, Number(e.target.value) || 8)))}
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>

              <div className="flex items-end">
                <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                  <input
                    type="checkbox"
                    checked={includeHidden}
                    onChange={(e) => setIncludeHidden(e.target.checked)}
                    className="h-4 w-4 accent-[var(--accent-primary)]"
                  />
                  <span>Include dotfiles/folders</span>
                </label>
              </div>
            </div>

            <div className="flex justify-end">
              <button type="submit" disabled={dupBusy} className="wb-btn-primary min-h-[44px]">
                {dupBusy ? "Scanning..." : "Scan Duplicates (BLAKE3)"}
              </button>
            </div>
          </form>

          {trashNotice && (
            <div
              role="status"
              className="rounded-[4px] border px-3 py-2.5 text-sm"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--status-ok)",
                color: "var(--status-ok)",
              }}
            >
              {trashNotice}
            </div>
          )}

          {!dupResult ? (
            <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
              No duplicate scan run yet. Enter a local folder path above to run the 3-stage pipeline (size filter, 4 KiB prefix hash, then parallel full BLAKE3).
            </section>
          ) : (
            <section className="wb-panel p-4 sm:p-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <h2 className="text-base font-semibold">Duplicate Groups</h2>
                    <StatusTag
                      tone={dupResult.duplicate_groups > 0 ? "accent" : "ok"}
                      label={`${dupResult.duplicate_groups} GROUPS`}
                    />
                    <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                      Reclaimable: {formatBytes(dupResult.total_reclaimable_bytes)} | {dupResult.duration_ms} ms
                    </span>
                  </div>
                  <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                    Scanned: {dupResult.scanned_files} files | Size matches: {dupResult.size_candidates} | 4 KB prefix matches: {dupResult.prefix_candidates}
                  </p>
                </div>

                {dupResult.groups.length > 0 && (
                  <div className="flex flex-wrap items-center gap-2">
                    <button
                      type="button"
                      onClick={handleSelectExtraCopies}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Select Extra Copies
                    </button>
                    {selectedTrash.size > 0 && !confirmTrash && (
                      <button
                        type="button"
                        onClick={() => setConfirmTrash(true)}
                        className="wb-btn-danger text-xs min-h-[44px]"
                      >
                        Move {selectedTrash.size} to Recycle Bin
                      </button>
                    )}
                    {confirmTrash && (
                      <>
                        <button
                          type="button"
                          disabled={dupBusy}
                          onClick={() => void handleMoveSelectedToTrash()}
                          className="wb-btn-danger text-xs min-h-[44px]"
                        >
                          Confirm Move ({selectedTrash.size})
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmTrash(false)}
                          className="wb-btn-secondary text-xs min-h-[44px]"
                        >
                          Cancel
                        </button>
                      </>
                    )}
                  </div>
                )}
              </div>

              {dupResult.groups.length === 0 ? (
                <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                  No duplicate files found in {dupResult.root_dir}.
                </p>
              ) : (
                <div className="space-y-3">
                  {dupResult.groups.map((group) => (
                    <div
                      key={group.blake3_hex}
                      className="rounded-[4px] border p-3.5 space-y-2"
                      style={{
                        backgroundColor: "var(--bg-elevated)",
                        borderColor: "var(--border-subtle)",
                      }}
                    >
                      <div className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums">
                        <span style={{ color: "var(--text-secondary)" }}>
                          BLAKE3: {group.blake3_hex.slice(0, 16)}...
                        </span>
                        <span>
                          {formatBytes(group.size_bytes)} each ({group.paths.length} copies, save {formatBytes(group.reclaimable_bytes)})
                        </span>
                      </div>
                      <div className="space-y-1">
                        {group.paths.map((p, idx) => {
                          const checked = selectedTrash.has(p);
                          return (
                            <label
                              key={p}
                              className="flex min-h-[44px] cursor-pointer items-center gap-2.5 rounded-[4px] px-2 py-1 text-xs font-mono break-all"
                              style={{ backgroundColor: "var(--bg-surface)" }}
                            >
                              <input
                                type="checkbox"
                                checked={checked}
                                onChange={(e) => {
                                  const next = new Set(selectedTrash);
                                  if (e.target.checked) next.add(p);
                                  else next.delete(p);
                                  setSelectedTrash(next);
                                  setConfirmTrash(false);
                                }}
                                className="h-4 w-4 shrink-0 accent-[var(--accent-primary)]"
                              />
                              <span className="flex-1">{p}</span>
                              {idx === 0 && <StatusTag tone="neutral" label="ORIGINAL" />}
                            </label>
                          );
                        })}
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </section>
          )}
        </div>
      )}

      {activeTab === "rename" && (
        <div className="space-y-4">
          <form onSubmit={handleRenamePreview} className="wb-panel p-4 sm:p-5 space-y-4">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
              <div className="space-y-1.5">
                <label htmlFor="ren-find" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Find text or regex
                </label>
                <input
                  id="ren-find"
                  type="text"
                  value={findPattern}
                  onChange={(e) => setFindPattern(e.target.value)}
                  placeholder="IMG_"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="ren-replace" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Replace with
                </label>
                <input
                  id="ren-replace"
                  type="text"
                  value={replaceWith}
                  onChange={(e) => setReplaceWith(e.target.value)}
                  placeholder="photo_"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="ren-prefix" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Prefix
                </label>
                <input
                  id="ren-prefix"
                  type="text"
                  value={prefix}
                  onChange={(e) => setPrefix(e.target.value)}
                  placeholder="2026_"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
              <div className="space-y-1.5">
                <label htmlFor="ren-suffix" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                  Suffix (before extension)
                </label>
                <input
                  id="ren-suffix"
                  type="text"
                  value={suffix}
                  onChange={(e) => setSuffix(e.target.value)}
                  placeholder="_final"
                  className="wb-input w-full font-mono text-sm min-h-[44px]"
                />
              </div>
            </div>

            <div className="flex flex-wrap items-center gap-4">
              <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={useRegex}
                  onChange={(e) => setUseRegex(e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span>Use regex</span>
              </label>
              <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={lowercase}
                  onChange={(e) => setLowercase(e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span>Lowercase filenames</span>
              </label>
              <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={includeSubdirs}
                  onChange={(e) => setIncludeSubdirs(e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span>Include subdirectories</span>
              </label>
              <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
                <input
                  type="checkbox"
                  checked={enableCounter}
                  onChange={(e) => setEnableCounter(e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span>Append counter</span>
              </label>
            </div>

            {enableCounter && (
              <div className="grid grid-cols-2 gap-3 max-w-sm">
                <div className="space-y-1.5">
                  <label htmlFor="ren-cstart" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    Start number
                  </label>
                  <input
                    id="ren-cstart"
                    type="number"
                    min={0}
                    value={counterStart}
                    onChange={(e) => setCounterStart(Math.max(0, Number(e.target.value) || 0))}
                    className="wb-input w-full font-mono text-sm min-h-[44px]"
                  />
                </div>
                <div className="space-y-1.5">
                  <label htmlFor="ren-cpad" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    Zero pad (1-8)
                  </label>
                  <input
                    id="ren-cpad"
                    type="number"
                    min={1}
                    max={8}
                    value={counterPad}
                    onChange={(e) => setCounterPad(Math.min(8, Math.max(1, Number(e.target.value) || 3)))}
                    className="wb-input w-full font-mono text-sm min-h-[44px]"
                  />
                </div>
              </div>
            )}

            <div className="flex justify-end">
              <button type="submit" disabled={renameBusy} className="wb-btn-primary min-h-[44px]">
                {renameBusy ? "Computing Preview..." : "Preview Before -> After"}
              </button>
            </div>
          </form>

          {renameNotice && (
            <div
              role="status"
              className="rounded-[4px] border px-3 py-2.5 text-sm"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--status-ok)",
                color: "var(--status-ok)",
              }}
            >
              {renameNotice}
            </div>
          )}

          {renamePreview && (
            <section className="wb-panel p-4 sm:p-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-wrap items-center gap-2">
                  <h2 className="text-base font-semibold">Rename Preview</h2>
                  <StatusTag tone="accent" label={`${renamePreview.changed_count} CHANGED`} />
                  {renamePreview.collision_count > 0 && (
                    <StatusTag tone="err" label={`${renamePreview.collision_count} COLLISIONS`} />
                  )}
                  {renamePreview.invalid_count > 0 && (
                    <StatusTag tone="err" label={`${renamePreview.invalid_count} INVALID`} />
                  )}
                </div>

                <button
                  type="button"
                  disabled={
                    renameBusy ||
                    renamePreview.changed_count === 0 ||
                    renamePreview.collision_count > 0 ||
                    renamePreview.invalid_count > 0
                  }
                  onClick={() => void handleApplyRename()}
                  className="wb-btn-primary text-xs min-h-[44px]"
                >
                  Apply {renamePreview.changed_count} Rename(s)
                </button>
              </div>

              <div className="overflow-x-auto max-h-96">
                <table className="w-full text-left text-xs font-mono">
                  <thead>
                    <tr className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                      <th className="py-2 pr-4">Before</th>
                      <th className="py-2 pr-4">After</th>
                      <th className="py-2">Status</th>
                    </tr>
                  </thead>
                  <tbody>
                    {renamePreview.items.slice(0, 200).map((item, idx) => (
                      <tr key={`${item.from}-${idx}`} className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                        <td className="py-2 pr-4 break-all">{item.original_name}</td>
                        <td className="py-2 pr-4 break-all">{item.new_name}</td>
                        <td className="py-2">
                          {item.invalid_reason ? (
                            <StatusTag tone="err" label={item.invalid_reason} />
                          ) : item.collision ? (
                            <StatusTag tone="err" label="COLLISION" />
                          ) : item.changed ? (
                            <StatusTag tone="ok" label="READY" />
                          ) : (
                            <StatusTag tone="neutral" label="UNCHANGED" />
                          )}
                        </td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            </section>
          )}

          {undoHistory.length > 0 && (
            <section className="wb-panel p-4 sm:p-5 space-y-3">
              <h2 className="text-sm font-semibold">Recent Batch Rename Undo Log</h2>
              <div className="space-y-2">
                {undoHistory.map((batch) => (
                  <div
                    key={batch.undo_id}
                    className="rounded-[4px] border p-3 flex flex-wrap items-center justify-between gap-2"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-subtle)",
                    }}
                  >
                    <div className="min-w-0 font-mono text-xs">
                      <div className="break-all font-semibold">{batch.root_dir}</div>
                      <div style={{ color: "var(--text-secondary)" }}>
                        {batch.file_count} file(s) | ID {batch.undo_id.slice(0, 8)}
                      </div>
                    </div>
                    <button
                      type="button"
                      disabled={renameBusy}
                      onClick={() => void handleUndoRename(batch.undo_id)}
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Undo Batch
                    </button>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>
      )}

      {activeTab === "disk" && (
        <div className="space-y-4">
          <form onSubmit={(e) => void handleAnalyzeDisk(e)} className="wb-panel p-4 sm:p-5 flex flex-wrap items-end justify-between gap-3">
            <div className="space-y-1.5 w-48">
              <label htmlFor="disk-depth" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Max traversal depth (1-20)
              </label>
              <input
                id="disk-depth"
                type="number"
                min={1}
                max={20}
                value={diskMaxDepth}
                onChange={(e) => setDiskMaxDepth(Math.min(20, Math.max(1, Number(e.target.value) || 6)))}
                className="wb-input w-full font-mono text-sm min-h-[44px]"
              />
            </div>

            <button type="submit" disabled={diskBusy} className="wb-btn-primary min-h-[44px]">
              {diskBusy ? "Analyzing..." : "Analyze Disk Usage"}
            </button>
          </form>

          {!diskResult ? (
            <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
              No disk usage analysis run yet. Enter a local project or download folder path above to measure folder sizes and highlight heavy caches like node_modules or target.
            </section>
          ) : (
            <div className="space-y-4">
              <section className="wb-panel p-4 sm:p-5 space-y-3">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <h2 className="text-base font-semibold break-all">{diskResult.root_dir}</h2>
                  <div className="flex flex-wrap items-center gap-2 font-mono text-xs tabular-nums">
                    <StatusTag tone="accent" label={formatBytes(diskResult.total_bytes)} />
                    <span style={{ color: "var(--text-secondary)" }}>
                      {diskResult.total_files.toLocaleString()} files | {diskResult.total_dirs.toLocaleString()} dirs | {diskResult.duration_ms} ms
                    </span>
                  </div>
                </div>

                {diskResult.heavy_caches.length > 0 && (
                  <div
                    className="rounded-[4px] border p-3.5 space-y-2"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-default)",
                    }}
                  >
                    <div className="flex items-center gap-2">
                      <StatusTag tone="err" label="HEAVY DEV CACHES" />
                      <span className="text-xs" style={{ color: "var(--text-secondary)" }}>
                        Build artifacts & dependency folders detected inside this tree
                      </span>
                    </div>
                    <div className="space-y-1.5">
                      {diskResult.heavy_caches.map((cache) => (
                        <div
                          key={cache.path}
                          className="flex flex-wrap items-center justify-between gap-2 font-mono text-xs tabular-nums"
                        >
                          <span className="break-all">{cache.path}</span>
                          <span className="font-semibold">
                            {formatBytes(cache.size_bytes)} ({cache.percent_of_total}%)
                          </span>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                <div className="overflow-x-auto">
                  <table className="w-full text-left text-xs font-mono tabular-nums">
                    <thead>
                      <tr className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                        <th className="py-2 pr-4">Entry</th>
                        <th className="py-2 pr-4">Size</th>
                        <th className="py-2 pr-4">Share</th>
                        <th className="py-2 pr-4">Files</th>
                        <th className="py-2">Action</th>
                      </tr>
                    </thead>
                    <tbody>
                      {diskResult.entries.map((entry) => (
                        <tr key={entry.path} className="border-b" style={{ borderColor: "var(--border-subtle)" }}>
                          <td className="py-2 pr-4">
                            <div className="flex flex-wrap items-center gap-1.5">
                              <span>{entry.is_dir ? `${entry.name}/` : entry.name}</span>
                              {entry.is_heavy_cache && <StatusTag tone="err" label="CACHE" />}
                            </div>
                          </td>
                          <td className="py-2 pr-4">{formatBytes(entry.size_bytes)}</td>
                          <td className="py-2 pr-4 w-36">
                            <div className="flex items-center gap-2">
                              <div
                                className="h-2 flex-1 rounded-[2px] overflow-hidden"
                                style={{ backgroundColor: "var(--bg-elevated)" }}
                              >
                                <div
                                  className="h-full"
                                  style={{
                                    width: `${Math.min(100, entry.percent_of_total)}%`,
                                    backgroundColor: entry.is_heavy_cache
                                      ? "var(--status-err)"
                                      : "var(--accent-primary)",
                                  }}
                                />
                              </div>
                              <span>{entry.percent_of_total}%</span>
                            </div>
                          </td>
                          <td className="py-2 pr-4">{entry.file_count.toLocaleString()}</td>
                          <td className="py-2">
                            {entry.is_dir && (
                              <button
                                type="button"
                                disabled={diskBusy}
                                onClick={() => void handleAnalyzeDisk(undefined, entry.path)}
                                className="wb-btn-secondary text-xs min-h-[44px]"
                              >
                                Drill In
                              </button>
                            )}
                          </td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </section>
            </div>
          )}
        </div>
      )}
    </div>
  );
}
