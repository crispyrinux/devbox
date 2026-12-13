import { useCallback, useEffect, useState } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  extractInboxMedia,
  fetchInboxMediaCapabilities,
} from "../../lib/api";
import type {
  ExtractedCandidate,
  ExtractMediaResponse,
  InboxMediaCapabilities,
} from "../../lib/types";

interface MediaExtractPanelProps {
  initialUrl?: string;
  onApplyCandidate: (
    candidate: ExtractedCandidate,
    mode: "replace_url" | "keep_url",
    rawCaption: string,
    sourceUrl?: string
  ) => void;
  onClose?: () => void;
}

export function MediaExtractPanel({
  initialUrl = "",
  onApplyCandidate,
  onClose,
}: MediaExtractPanelProps) {
  const [caps, setCaps] = useState<InboxMediaCapabilities | null>(null);
  const [loadingCaps, setLoadingCaps] = useState(true);
  const [socialUrl, setSocialUrl] = useState(initialUrl);
  const [manualCaption, setManualCaption] = useState("");
  const [useAi, setUseAi] = useState(true);
  const [extracting, setExtracting] = useState(false);
  const [result, setResult] = useState<ExtractMediaResponse | null>(null);
  const [copiedCmd, setCopiedCmd] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (initialUrl) {
      setSocialUrl(initialUrl);
    }
  }, [initialUrl]);

  const loadCapabilities = useCallback(async () => {
    setLoadingCaps(true);
    try {
      const next = await fetchInboxMediaCapabilities();
      setCaps(next);
    } catch {
      // Capability probe failure stays non-blocking for manual caption extraction.
    } finally {
      setLoadingCaps(false);
    }
  }, []);

  useEffect(() => {
    void loadCapabilities();
  }, [loadCapabilities]);

  async function handleCopyInstallCmd() {
    if (!caps?.install_hint) return;
    try {
      await navigator.clipboard.writeText(caps.install_hint);
      setCopiedCmd(true);
      setTimeout(() => setCopiedCmd(false), 1600);
    } catch {
      setError("Clipboard permission denied. Copy the command manually.");
    }
  }

  async function handleExtract() {
    setError(null);
    const trimmedUrl = socialUrl.trim();
    const trimmedCaption = manualCaption.trim();

    if (!trimmedUrl && !trimmedCaption) {
      setError("Paste an Instagram/TikTok URL or manual caption text first.");
      return;
    }

    setExtracting(true);
    try {
      const next = await extractInboxMedia({
        url: trimmedUrl || undefined,
        manual_caption: trimmedCaption || undefined,
        use_ai: useAi,
      });
      setResult(next);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Failed to extract caption or repository candidates."
      );
    } finally {
      setExtracting(false);
    }
  }

  return (
    <div
      className="mt-3 rounded-[6px] border p-4 space-y-4"
      style={{
        backgroundColor: "var(--bg-elevated)",
        borderColor: "var(--border-default)",
      }}
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          <span className="text-sm font-semibold">
            IG / TikTok Caption & Repo Extractor
          </span>
          {loadingCaps ? (
            <StatusTag tone="neutral" label="CHECKING..." />
          ) : (
            <>
              <StatusTag
                tone={caps?.yt_dlp_available ? "ok" : "err"}
                label={caps?.yt_dlp_available ? "YT-DLP AVAILABLE" : "YT-DLP MISSING"}
              />
              <StatusTag
                tone={caps?.ai_backend === "none" ? "neutral" : "ok"}
                label={`AI: ${(caps?.ai_backend ?? "none").toUpperCase()}`}
              />
            </>
          )}
        </div>

        {onClose && (
          <button
            type="button"
            onClick={onClose}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            Close Extractor
          </button>
        )}
      </div>

      {caps && !caps.yt_dlp_available && (
        <div
          className="rounded-[4px] border p-3 flex flex-wrap items-center justify-between gap-3"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--border-subtle)",
          }}
        >
          <div className="space-y-1 min-w-0">
            <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
              Install yt-dlp via Windows winget to fetch IG/TikTok captions automatically, or paste caption text below:
            </p>
            <code
              className="block font-mono text-xs break-all"
              style={{ color: "var(--text-secondary)" }}
            >
              {caps.install_hint}
            </code>
          </div>
          <button
            type="button"
            onClick={() => void handleCopyInstallCmd()}
            className="wb-btn-secondary text-xs min-h-[44px]"
          >
            {copiedCmd ? "Copied" : "Copy Command"}
          </button>
        </div>
      )}

      <div className="grid grid-cols-1 gap-3 md:grid-cols-12">
        <div className="md:col-span-8 space-y-1.5">
          <label
            htmlFor="media-extract-url"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            Instagram or TikTok URL (https only)
          </label>
          <input
            id="media-extract-url"
            type="url"
            value={socialUrl}
            onChange={(e) => {
              setSocialUrl(e.target.value);
              if (error) setError(null);
            }}
            placeholder="https://www.instagram.com/reel/... or https://www.tiktok.com/@user/video/..."
            className="wb-input w-full font-mono text-sm min-h-[44px]"
          />
        </div>

        <div className="md:col-span-4 flex items-end">
          <label className="flex min-h-[44px] cursor-pointer items-center gap-2 text-sm">
            <input
              type="checkbox"
              checked={useAi}
              onChange={(e) => setUseAi(e.target.checked)}
              className="h-4 w-4 accent-[var(--accent-primary)]"
            />
            <span>Use AI Layer if enabled</span>
          </label>
        </div>
      </div>

      <div className="space-y-1.5">
        <label
          htmlFor="media-manual-caption"
          className="block text-xs font-medium"
          style={{ color: "var(--text-secondary)" }}
        >
          Manual caption fallback (optional: skips yt-dlp and extracts directly from pasted text)
        </label>
        <textarea
          id="media-manual-caption"
          rows={3}
          value={manualCaption}
          onChange={(e) => {
            setManualCaption(e.target.value);
            if (error) setError(null);
          }}
          placeholder="Paste IG/TikTok description or pinned comment mentioning GitHub repos, tools, or skills..."
          className="wb-input w-full text-sm"
        />
      </div>

      <div className="flex flex-wrap items-center justify-end gap-2">
        <button
          type="button"
          disabled={extracting}
          onClick={() => void handleExtract()}
          className="wb-btn-primary min-h-[44px]"
        >
          {extracting ? "Extracting..." : "Extract repo from caption"}
        </button>
      </div>

      {error && (
        <div
          role="alert"
          className="rounded-[4px] border px-3 py-2 text-sm"
          style={{
            backgroundColor: "var(--bg-surface)",
            borderColor: "var(--status-err)",
            color: "var(--status-err)",
          }}
        >
          {error}
        </div>
      )}

      {result && (
        <div
          className="space-y-3 border-t pt-3"
          style={{ borderColor: "var(--border-subtle)" }}
        >
          <div className="space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-xs font-semibold uppercase tracking-wide">
                Raw Caption ({result.platform})
              </span>
              {result.uploader && (
                <span className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
                  by {result.uploader}
                </span>
              )}
              {result.ai_used && <StatusTag tone="ok" label="AI EXTRACTED" />}
            </div>
            <pre
              className="max-h-36 overflow-auto whitespace-pre-wrap rounded-[4px] border p-3 font-mono text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-subtle)",
                color: "var(--text-primary)",
              }}
            >
              {result.raw_caption}
            </pre>
          </div>

          {result.ai_warning && (
            <div
              className="rounded-[4px] border px-3 py-2 text-xs"
              style={{
                backgroundColor: "var(--bg-surface)",
                borderColor: "var(--border-default)",
                color: "var(--text-secondary)",
              }}
            >
              {result.ai_warning}
            </div>
          )}

          {result.candidates.length === 0 ? (
            <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
              No GitHub repo or tool links detected in this caption. Enable AI in #ai or fill fields manually before saving.
            </p>
          ) : (
            <div className="space-y-2">
              <p className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Detected candidates (confirm before saving):
              </p>
              {result.candidates.map((cand, idx) => (
                <div
                  key={`${cand.name}-${idx}`}
                  className="rounded-[4px] border p-3 flex flex-col gap-2 md:flex-row md:items-center md:justify-between"
                  style={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                  }}
                >
                  <div className="min-w-0 space-y-1">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-semibold text-sm">{cand.name}</span>
                      <StatusTag tone="accent" label={cand.category.toUpperCase()} />
                      <StatusTag
                        tone={cand.source === "ai" ? "ok" : "neutral"}
                        label={cand.source === "ai" ? "AI" : "REGEX"}
                      />
                    </div>
                    {cand.suggested_url && (
                      <p
                        className="font-mono text-xs break-all"
                        style={{ color: "var(--text-secondary)" }}
                      >
                        {cand.suggested_url}
                      </p>
                    )}
                    <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                      {cand.reason}
                    </p>
                    {cand.tags.length > 0 && (
                      <div className="flex flex-wrap gap-1">
                        {cand.tags.map((t) => (
                          <span key={t} className="wb-chip font-mono text-[11px]">
                            #{t}
                          </span>
                        ))}
                      </div>
                    )}
                  </div>

                  <div className="flex flex-wrap items-center gap-2 shrink-0">
                    {cand.suggested_url && (
                      <button
                        type="button"
                        onClick={() =>
                          onApplyCandidate(
                            cand,
                            "replace_url",
                            result.raw_caption,
                            result.source_url ?? (socialUrl.trim() || undefined)
                          )
                        }
                        className="wb-btn-primary text-xs min-h-[44px]"
                      >
                        Apply repo URL & fields
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() =>
                        onApplyCandidate(
                          cand,
                          "keep_url",
                          result.raw_caption,
                          result.source_url ?? (socialUrl.trim() || undefined)
                        )
                      }
                      className="wb-btn-secondary text-xs min-h-[44px]"
                    >
                      Keep social URL (apply metadata)
                    </button>
                  </div>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}
