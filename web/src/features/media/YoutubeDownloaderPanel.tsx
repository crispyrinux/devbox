import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  cancelJob,
  enqueueYoutubeDownload,
  fetchMediaCapabilities,
  fetchYoutubeInfo,
} from "../../lib/api";
import type {
  JobRecord,
  MediaCapabilities,
  YoutubeDownloadMode,
  YoutubeVideoInfo,
} from "../../lib/types";

const DOWNLOAD_MODES: Array<{ id: YoutubeDownloadMode; label: string; detail: string }> = [
  { id: "mp4_best", label: "MP4 Best", detail: "Highest available video + audio merged to MP4" },
  { id: "mp4_1080", label: "MP4 1080p", detail: "Capped at 1080p MP4" },
  { id: "mp4_720", label: "MP4 720p", detail: "Balanced 720p MP4" },
  { id: "mp3_audio", label: "MP3 Audio", detail: "Audio extraction at V0 quality" },
];

function formatDuration(secs: number | null): string {
  if (secs === null || !Number.isFinite(secs)) return "Unknown duration";
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  const s = secs % 60;
  if (h > 0) {
    return `${h}:${String(m).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
  }
  return `${m}:${String(s).padStart(2, "0")}`;
}

export function YoutubeDownloaderPanel() {
  const sseRef = useRef<EventSource | null>(null);
  const [caps, setCaps] = useState<MediaCapabilities | null>(null);
  const [url, setUrl] = useState<string>("");
  const [mode, setMode] = useState<YoutubeDownloadMode>("mp4_720");
  const [info, setInfo] = useState<YoutubeVideoInfo | null>(null);
  const [activeJob, setActiveJob] = useState<JobRecord | null>(null);

  const [loadingCaps, setLoadingCaps] = useState<boolean>(true);
  const [fetchingInfo, setFetchingInfo] = useState<boolean>(false);
  const [submitting, setSubmitting] = useState<boolean>(false);
  const [cancelling, setCancelling] = useState<boolean>(false);
  const [copiedCmd, setCopiedCmd] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const loadCapabilities = useCallback(async () => {
    setLoadingCaps(true);
    try {
      const next = await fetchMediaCapabilities();
      setCaps(next);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to inspect local media binaries."
      );
    } finally {
      setLoadingCaps(false);
    }
  }, []);

  useEffect(() => {
    void loadCapabilities();
  }, [loadCapabilities]);

  useEffect(() => {
    const jobId = activeJob?.id;
    const isTerminal =
      activeJob?.status === "completed" ||
      activeJob?.status === "failed" ||
      activeJob?.status === "cancelled";

    if (!jobId || isTerminal) {
      if (sseRef.current) {
        sseRef.current.close();
        sseRef.current = null;
      }
      return;
    }

    if (sseRef.current) {
      sseRef.current.close();
    }

    const source = new EventSource(`/api/jobs/${jobId}/events`);
    source.addEventListener("progress", (evt: MessageEvent<string>) => {
      try {
        const nextJob = JSON.parse(evt.data) as JobRecord;
        setActiveJob(nextJob);
        if (
          nextJob.status === "completed" ||
          nextJob.status === "failed" ||
          nextJob.status === "cancelled"
        ) {
          source.close();
          sseRef.current = null;
        }
      } catch {
        // Ignore malformed SSE payload chunk.
      }
    });
    source.onerror = () => {
      source.close();
      sseRef.current = null;
    };
    sseRef.current = source;

    return () => {
      source.close();
      sseRef.current = null;
    };
  }, [activeJob?.id, activeJob?.status]);

  async function handleFetchInfo(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFetchingInfo(true);
    setError(null);
    setInfo(null);
    try {
      const fetched = await fetchYoutubeInfo({ url: url.trim() });
      setInfo(fetched);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to inspect YouTube URL."
      );
    } finally {
      setFetchingInfo(false);
    }
  }

  async function handleEnqueueDownload() {
    setSubmitting(true);
    setError(null);
    try {
      const record = await enqueueYoutubeDownload({
        url: url.trim(),
        mode,
        title_hint: info?.title,
      });
      setActiveJob(record);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to enqueue download job."
      );
    } finally {
      setSubmitting(false);
    }
  }

  async function handleCancelJob() {
    if (!activeJob) return;
    setCancelling(true);
    setError(null);
    try {
      const updated = await cancelJob(activeJob.id);
      setActiveJob(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to cancel job.");
    } finally {
      setCancelling(false);
    }
  }

  async function handleCopyInstallCmd() {
    if (!caps) return;
    try {
      await navigator.clipboard.writeText(caps.install_hint);
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const missingDependency =
    caps !== null && (!caps.yt_dlp_available || !caps.ffmpeg_available);

  return (
    <div className="space-y-4">
      <section className="wb-panel p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Local media binaries:
            </span>
            {loadingCaps ? (
              <StatusTag tone="neutral" label="CHECKING..." />
            ) : (
              <>
                <StatusTag
                  tone={caps?.yt_dlp_available ? "ok" : "err"}
                  label={caps?.yt_dlp_available ? `YT-DLP ${caps.yt_dlp_version ?? "OK"}` : "YT-DLP MISSING"}
                />
                <StatusTag
                  tone={caps?.ffmpeg_available ? "ok" : "err"}
                  label={caps?.ffmpeg_available ? "FFMPEG AVAILABLE" : "FFMPEG MISSING"}
                />
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => void loadCapabilities()}
            disabled={loadingCaps}
            className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
          >
            {loadingCaps ? "Checking..." : "Re-check Binaries"}
          </button>
        </div>

        {missingDependency && caps && (
          <div
            className="rounded-[4px] border p-3.5 flex flex-wrap items-center justify-between gap-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
            }}
          >
            <div className="space-y-1 min-w-0">
              <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                Install external binaries via Windows winget before downloading media:
              </p>
              <code className="block font-mono text-xs break-all" style={{ color: "var(--text-secondary)" }}>
                {caps.install_hint}
              </code>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyInstallCmd()}
              className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
            >
              {copiedCmd ? "Copied" : "Copy Command"}
            </button>
          </div>
        )}
      </section>

      <form onSubmit={handleFetchInfo} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-1.5">
          <label
            htmlFor="yt-url-input"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            YouTube URL (https://youtube.com/watch?v=... or https://youtu.be/...)
          </label>
          <div className="flex flex-wrap items-center gap-2.5">
            <input
              id="yt-url-input"
              type="url"
              placeholder="https://www.youtube.com/watch?v=dQw4w9WgXcQ"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              className="wb-input min-h-[44px] flex-1 min-w-[220px] px-3 py-2 font-mono text-sm"
            />
            <button
              type="submit"
              disabled={fetchingInfo}
              className="wb-btn-secondary min-h-[44px] px-4 py-2 text-sm"
            >
              {fetchingInfo ? "Inspecting..." : "Fetch Video Info"}
            </button>
          </div>
        </div>

        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            Download format preset
          </span>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-4" role="group" aria-label="Download format">
            {DOWNLOAD_MODES.map((item) => {
              const active = mode === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => setMode(item.id)}
                  aria-pressed={active}
                  className="min-h-[44px] rounded-[4px] border px-3 py-2 text-left cursor-pointer"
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
                  <div className="text-sm font-semibold">{item.label}</div>
                  <div className="text-xs opacity-85">{item.detail}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3 pt-1">
          <span className="text-xs" style={{ color: "var(--text-muted)" }}>
            Strict allowlist checks hostnames and passes -- before the URL to prevent flag injection.
          </span>
          <button
            type="button"
            disabled={submitting}
            onClick={() => void handleEnqueueDownload()}
            className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
          >
            {submitting ? "Enqueuing..." : "Enqueue Download Job"}
          </button>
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
      </form>

      {info && (
        <section className="wb-panel p-4 sm:p-5 flex flex-wrap items-start gap-4">
          {info.thumbnail_url && (
            <img
              src={info.thumbnail_url}
              alt={info.title}
              className="h-24 w-40 rounded-[4px] border object-cover"
              style={{ borderColor: "var(--border-default)" }}
            />
          )}
          <div className="space-y-1 min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-2">
              <StatusTag tone="ok" label="METADATA READY" />
              <span className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {formatDuration(info.duration_secs)}
              </span>
            </div>
            <h2 className="text-base font-semibold break-words">{info.title}</h2>
            {info.uploader && (
              <p className="text-xs" style={{ color: "var(--text-secondary)" }}>
                Channel: {info.uploader}
              </p>
            )}
          </div>
        </section>
      )}

      {!activeJob ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No download job active. Paste a YouTube link above to preview metadata or queue an MP4/MP3 download job.
        </section>
      ) : (
        <section className="wb-panel p-4 sm:p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="space-y-1 min-w-0">
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-semibold">{activeJob.title}</h2>
                <StatusTag
                  tone={
                    activeJob.status === "completed"
                      ? "ok"
                      : activeJob.status === "failed"
                        ? "err"
                        : activeJob.status === "running"
                          ? "accent"
                          : "neutral"
                  }
                  label={activeJob.status.toUpperCase()}
                />
              </div>
              <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                {activeJob.stage_message} ({activeJob.progress_pct}%)
              </p>
            </div>

            <div className="flex items-center gap-2">
              {(activeJob.status === "queued" || activeJob.status === "running") && (
                <button
                  type="button"
                  disabled={cancelling}
                  onClick={() => void handleCancelJob()}
                  className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
                >
                  {cancelling ? "Cancelling..." : "Cancel Job"}
                </button>
              )}
              {activeJob.status === "completed" && activeJob.has_output && (
                <a
                  href={`/api/jobs/${activeJob.id}/download`}
                  download={activeJob.output_filename ?? "youtube-media"}
                  className="wb-btn-primary inline-flex min-h-[44px] items-center px-4 py-2 text-xs no-underline"
                >
                  Download {activeJob.output_filename ?? "File"}
                </a>
              )}
            </div>
          </div>

          <div
            className="h-2 w-full overflow-hidden rounded-[2px] border"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-subtle)",
            }}
          >
            <div
              className="h-full transition-all duration-150"
              style={{
                width: `${Math.min(100, Math.max(0, activeJob.progress_pct))}%`,
                backgroundColor:
                  activeJob.status === "failed"
                    ? "var(--status-err)"
                    : activeJob.status === "completed"
                      ? "var(--status-ok)"
                      : "var(--accent-primary)",
              }}
            />
          </div>

          {activeJob.error_message && (
            <p className="font-mono text-xs" style={{ color: "var(--status-err)" }}>
              {activeJob.error_message}
            </p>
          )}
        </section>
      )}
    </div>
  );
}
