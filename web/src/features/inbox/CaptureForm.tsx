import { useMemo, useState, type FormEvent } from "react";
import type {
  CreateItemPayload,
  ExtractedCandidate,
  ItemCategory,
} from "../../lib/types";
import { MediaExtractPanel } from "./MediaExtractPanel";

interface CaptureFormProps {
  onSubmit: (payload: CreateItemPayload) => Promise<void>;
}

const CATEGORY_OPTIONS: Array<{ value: "auto" | ItemCategory; label: string }> = [
  { value: "auto", label: "Auto detect" },
  { value: "repo", label: "Repo" },
  { value: "skill", label: "Skill (SKILL.md)" },
  { value: "tool", label: "Tool" },
  { value: "article", label: "Article" },
  { value: "video", label: "Video" },
];

function detectUrlHint(raw: string): string | null {
  const trimmed = raw.trim();
  if (!trimmed) return null;
  try {
    const parsed = new URL(trimmed);
    const host = parsed.hostname.toLowerCase();
    if (
      host === "github.com" ||
      host === "www.github.com" ||
      host === "raw.githubusercontent.com"
    ) {
      const parts = parsed.pathname.split("/").filter(Boolean);
      if (parts.length >= 2) {
        const repo = parts[1].replace(/\.git$/i, "");
        const isSkill =
          parsed.pathname.toLowerCase().includes("skill.md") ||
          repo.toLowerCase().includes("skill");
        return isSkill
          ? `Detected GitHub skill target: ${parts[0]}/${repo}`
          : `Detected GitHub repo: ${parts[0]}/${repo}`;
      }
    }
    if (
      host === "instagram.com" ||
      host.endsWith(".instagram.com") ||
      host === "instagr.am" ||
      host === "tiktok.com" ||
      host.endsWith(".tiktok.com")
    ) {
      return `Detected social link (${host}): open Extract IG/TikTok below to read caption and repo links.`;
    }
    return `Host: ${host}`;
  } catch {
    return null;
  }
}

export function CaptureForm({ onSubmit }: CaptureFormProps) {
  const [url, setUrl] = useState("");
  const [title, setTitle] = useState("");
  const [category, setCategory] = useState<"auto" | ItemCategory>("auto");
  const [tagsRaw, setTagsRaw] = useState("");
  const [notes, setNotes] = useState("");
  const [autoEnrich, setAutoEnrich] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [applyNotice, setApplyNotice] = useState<string | null>(null);
  const [showAdvanced, setShowAdvanced] = useState(false);
  const [showMediaExtract, setShowMediaExtract] = useState(false);

  const hint = useMemo(() => detectUrlHint(url), [url]);

  function handleApplyExtractedCandidate(
    candidate: ExtractedCandidate,
    mode: "replace_url" | "keep_url",
    _rawCaption: string,
    sourceUrl?: string
  ) {
    if (mode === "replace_url" && candidate.suggested_url) {
      setUrl(candidate.suggested_url);
    } else if (sourceUrl && !url.trim()) {
      setUrl(sourceUrl);
    }

    setTitle(candidate.name);
    setCategory(candidate.category);
    if (candidate.tags.length > 0) {
      setTagsRaw(candidate.tags.join(", "));
    }

    const noteParts: string[] = [];
    if (mode === "replace_url" && sourceUrl) {
      noteParts.push(`From post: ${sourceUrl}`);
    } else if (candidate.suggested_url) {
      noteParts.push(`Detected target: ${candidate.suggested_url}`);
    }
    if (candidate.reason) {
      noteParts.push(candidate.reason);
    }
    if (noteParts.length > 0) {
      setNotes(noteParts.join(" | "));
    }

    setShowAdvanced(true);
    setError(null);
    setApplyNotice(
      "Applied extracted candidate fields to form. Review values and click Save to Inbox to confirm."
    );
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const trimmedUrl = url.trim();
    if (!trimmedUrl) {
      setError("Paste a valid http or https URL before saving.");
      return;
    }

    setError(null);
    setSubmitting(true);

    const parsedTags = tagsRaw
      .split(",")
      .map((part) => part.trim())
      .filter(Boolean);

    try {
      await onSubmit({
        url: trimmedUrl,
        title: title.trim() || undefined,
        category: category === "auto" ? undefined : category,
        tags: parsedTags.length > 0 ? parsedTags : undefined,
        notes: notes.trim() || undefined,
        auto_enrich: autoEnrich,
      });

      setUrl("");
      setTitle("");
      setCategory("auto");
      setTagsRaw("");
      setNotes("");
      setApplyNotice(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to save item.");
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <section
      aria-labelledby="capture-heading"
      className="wb-panel p-4 sm:p-5"
    >
      <div className="mb-3 flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h1 id="capture-heading" className="text-lg font-semibold tracking-tight">
            Save link to Discovery Inbox
          </h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Store GitHub repos, SKILL.md links, tools, or articles directly from this PC.
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={() => setShowMediaExtract((prev) => !prev)}
            aria-expanded={showMediaExtract}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {showMediaExtract ? "Hide IG/TikTok Extractor" : "Extract IG/TikTok"}
          </button>
          <button
            type="button"
            onClick={() => setShowAdvanced((prev) => !prev)}
            aria-expanded={showAdvanced}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {showAdvanced ? "Hide optional fields" : "More fields"}
          </button>
        </div>
      </div>

      <form onSubmit={handleSubmit} className="space-y-3" noValidate>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
          <div className="md:col-span-6">
            <label
              htmlFor="inbox-url"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              URL
            </label>
            <input
              id="inbox-url"
              name="url"
              type="url"
              required
              value={url}
              onChange={(e) => {
                setUrl(e.target.value);
                if (error) setError(null);
              }}
              placeholder="https://github.com/owner/repo"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div className="md:col-span-3">
            <label
              htmlFor="inbox-category"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Category
            </label>
            <select
              id="inbox-category"
              name="category"
              value={category}
              onChange={(e) => setCategory(e.target.value as "auto" | ItemCategory)}
              className="wb-input w-full"
            >
              {CATEGORY_OPTIONS.map((opt) => (
                <option key={opt.value} value={opt.value}>
                  {opt.label}
                </option>
              ))}
            </select>
          </div>

          <div className="flex items-end md:col-span-3">
            <button
              type="submit"
              disabled={submitting}
              className="wb-btn-primary w-full"
            >
              {submitting ? "Saving..." : "Save to Inbox"}
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <div>
            <label
              htmlFor="inbox-tags"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Tags (comma separated)
            </label>
            <input
              id="inbox-tags"
              name="tags"
              type="text"
              value={tagsRaw}
              onChange={(e) => setTagsRaw(e.target.value)}
              placeholder="rust, axum, skill"
              className="wb-input w-full font-mono text-sm"
            />
          </div>

          <div>
            <label
              htmlFor="inbox-notes"
              className="mb-1 block text-xs font-medium"
              style={{ color: "var(--text-secondary)" }}
            >
              Note (optional)
            </label>
            <input
              id="inbox-notes"
              name="notes"
              type="text"
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="Why you saved this link..."
              className="wb-input w-full"
            />
          </div>
        </div>

        {showAdvanced && (
          <div className="grid grid-cols-1 gap-3 pt-1 md:grid-cols-2">
            <div>
              <label
                htmlFor="inbox-title"
                className="mb-1 block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Custom title (optional)
              </label>
              <input
                id="inbox-title"
                name="title"
                type="text"
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="Leave blank to use GitHub repo name or URL path"
                className="wb-input w-full"
              />
            </div>

            <div className="flex items-end pb-2">
              <label className="flex min-h-[44px] cursor-pointer items-center gap-2.5 text-sm">
                <input
                  type="checkbox"
                  checked={autoEnrich}
                  onChange={(e) => setAutoEnrich(e.target.checked)}
                  className="h-4 w-4 accent-[var(--accent-primary)]"
                />
                <span>Fetch metadata from GitHub API when URL is on github.com</span>
              </label>
            </div>
          </div>
        )}

        {hint && (
          <p className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
            {hint}
          </p>
        )}

        {applyNotice && (
          <div
            role="status"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-ok)",
              color: "var(--status-ok)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {applyNotice}
          </div>
        )}

        {error && (
          <div
            role="alert"
            className="rounded-[4px] border px-3 py-2 text-sm"
            style={{
              borderColor: "var(--status-err)",
              color: "var(--status-err)",
              backgroundColor: "var(--bg-elevated)",
            }}
          >
            {error}
          </div>
        )}
      </form>

      {showMediaExtract && (
        <MediaExtractPanel
          initialUrl={url}
          onApplyCandidate={handleApplyExtractedCandidate}
          onClose={() => setShowMediaExtract(false)}
        />
      )}
    </section>
  );
}
