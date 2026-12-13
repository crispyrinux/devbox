import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  cancelJob,
  enqueueFfmpegCompress,
  enqueueFfmpegExtractAudio,
  enqueueFfmpegSequenceToMp4,
  enqueueFfmpegToGif,
  enqueueFfmpegTrim,
  fetchMediaCapabilities,
} from "../../lib/api";
import type {
  FfmpegAudioFormat,
  FfmpegOperation,
  JobRecord,
  MediaCapabilities,
} from "../../lib/types";

const OPERATIONS: Array<{ id: FfmpegOperation; label: string; summary: string }> = [
  { id: "trim", label: "Trim", summary: "Cut audio/video segment by start and end timestamp" },
  { id: "extract-audio", label: "Extract Audio", summary: "Strip video and output MP3, WAV, or M4A" },
  { id: "compress", label: "Two-Pass Compress", summary: "Hit target file size MB using ffprobe + two-pass H.264" },
  { id: "to-gif", label: "Video to GIF", summary: "High-quality palettegen + paletteuse animated GIF" },
  { id: "sequence-to-mp4", label: "PNG Sequence to MP4", summary: "Turn a ZIP of PNG frames (Blender) into H.264 MP4" },
];

export function FfmpegToolsPanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const sseRef = useRef<EventSource | null>(null);

  const [caps, setCaps] = useState<MediaCapabilities | null>(null);
  const [loadingCaps, setLoadingCaps] = useState<boolean>(true);
  const [operation, setOperation] = useState<FfmpegOperation>("trim");
  const [selectedFile, setSelectedFile] = useState<File | null>(null);

  // Operation-specific inputs
  const [trimStart, setTrimStart] = useState<string>("00:00");
  const [trimEnd, setTrimEnd] = useState<string>("00:15");
  const [trimPrecise, setTrimPrecise] = useState<boolean>(false);
  const [audioFormat, setAudioFormat] = useState<FfmpegAudioFormat>("mp3");
  const [targetMb, setTargetMb] = useState<number>(8);
  const [gifStart, setGifStart] = useState<string>("00:00");
  const [gifDuration, setGifDuration] = useState<number>(5);
  const [gifFps, setGifFps] = useState<number>(15);
  const [gifWidth, setGifWidth] = useState<number>(480);
  const [seqFps, setSeqFps] = useState<number>(24);
  const [seqCrf, setSeqCrf] = useState<number>(18);

  const [activeJob, setActiveJob] = useState<JobRecord | null>(null);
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
        err instanceof Error ? err.message : "Failed to inspect ffmpeg capabilities."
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

  function handleSelectOperation(nextOp: FfmpegOperation) {
    setOperation(nextOp);
    setSelectedFile(null);
    setError(null);
    if (fileInputRef.current) {
      fileInputRef.current.value = "";
    }
  }

  async function handleSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selectedFile) {
      setError("Choose a valid media file (or PNG ZIP archive) before enqueuing.");
      return;
    }

    setSubmitting(true);
    setError(null);
    try {
      let job: JobRecord;
      if (operation === "trim") {
        job = await enqueueFfmpegTrim(selectedFile, {
          start: trimStart,
          end: trimEnd,
          precise: trimPrecise,
        });
      } else if (operation === "extract-audio") {
        job = await enqueueFfmpegExtractAudio(selectedFile, audioFormat);
      } else if (operation === "compress") {
        job = await enqueueFfmpegCompress(selectedFile, targetMb);
      } else if (operation === "to-gif") {
        job = await enqueueFfmpegToGif(selectedFile, {
          start: gifStart,
          duration: gifDuration,
          fps: gifFps,
          width: gifWidth,
        });
      } else {
        job = await enqueueFfmpegSequenceToMp4(selectedFile, {
          fps: seqFps,
          crf: seqCrf,
        });
      }
      setActiveJob(job);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to enqueue FFmpeg job."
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
      setError(err instanceof Error ? err.message : "Failed to cancel FFmpeg job.");
    } finally {
      setCancelling(false);
    }
  }

  async function handleCopyCmd() {
    if (!caps) return;
    try {
      await navigator.clipboard.writeText(caps.install_hint);
      setCopiedCmd(true);
      window.setTimeout(() => setCopiedCmd(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const acceptAttr =
    operation === "sequence-to-mp4"
      ? ".zip,application/zip"
      : operation === "trim"
        ? "video/*,audio/*"
        : "video/*";

  const missingTools =
    caps !== null && (!caps.ffmpeg_available || !caps.ffprobe_available);

  return (
    <div className="space-y-4">
      <section className="wb-panel p-4 sm:p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <span className="text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              FFmpeg binaries:
            </span>
            {loadingCaps ? (
              <StatusTag tone="neutral" label="CHECKING..." />
            ) : (
              <>
                <StatusTag
                  tone={caps?.ffmpeg_available ? "ok" : "err"}
                  label={caps?.ffmpeg_available ? "FFMPEG AVAILABLE" : "FFMPEG MISSING"}
                />
                <StatusTag
                  tone={caps?.ffprobe_available ? "ok" : "err"}
                  label={caps?.ffprobe_available ? "FFPROBE AVAILABLE" : "FFPROBE MISSING"}
                />
              </>
            )}
          </div>

          <button
            type="button"
            onClick={() => void loadCapabilities()}
            disabled={loadingCaps}
            className="wb-btn-secondary text-xs"
          >
            {loadingCaps ? "Checking..." : "Re-check Binaries"}
          </button>
        </div>

        {missingTools && caps && (
          <div
            className="rounded-[4px] border p-3.5 flex flex-wrap items-center justify-between gap-3"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
            }}
          >
            <div className="space-y-1 min-w-0">
              <p className="text-xs font-medium" style={{ color: "var(--text-primary)" }}>
                Install ffmpeg + ffprobe via Windows winget before running jobs:
              </p>
              <code className="block font-mono text-xs break-all" style={{ color: "var(--text-secondary)" }}>
                {caps.install_hint}
              </code>
            </div>
            <button
              type="button"
              onClick={() => void handleCopyCmd()}
              className="wb-btn-secondary text-xs"
            >
              {copiedCmd ? "Copied" : "Copy Command"}
            </button>
          </div>
        )}
      </section>

      <form onSubmit={handleSubmit} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
        <div className="space-y-2">
          <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
            FFmpeg workflow
          </span>
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-2 lg:grid-cols-5" role="group" aria-label="FFmpeg workflow selector">
            {OPERATIONS.map((item) => {
              const active = operation === item.id;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => handleSelectOperation(item.id)}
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
                  <div className="text-xs opacity-85">{item.summary}</div>
                </button>
              );
            })}
          </div>
        </div>

        <div
          className="rounded-[4px] border p-3.5 space-y-2"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-default)",
          }}
        >
          <label
            htmlFor="ffmpeg-file-input"
            className="block text-xs font-medium"
            style={{ color: "var(--text-secondary)" }}
          >
            {operation === "sequence-to-mp4"
              ? "PNG sequence archive (.zip, max 100 MiB, up to 2000 .png frames)"
              : "Source media file (max 100 MiB; magic bytes verified)"}
          </label>
          <input
            ref={fileInputRef}
            id="ffmpeg-file-input"
            type="file"
            accept={acceptAttr}
            onChange={(e) => {
              setSelectedFile(e.target.files?.[0] ?? null);
              if (error) setError(null);
            }}
            className="block w-full text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
          />
          {selectedFile && (
            <p className="font-mono text-xs" style={{ color: "var(--text-secondary)" }}>
              Selected: {selectedFile.name} ({selectedFile.size} bytes)
            </p>
          )}
        </div>

        {operation === "trim" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 items-end">
            <div className="space-y-1.5">
              <label htmlFor="trim-start" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Start timestamp (SS or MM:SS)
              </label>
              <input
                id="trim-start"
                type="text"
                value={trimStart}
                onChange={(e) => setTrimStart(e.target.value)}
                className="wb-input w-full font-mono text-sm"
              />
            </div>
            <div className="space-y-1.5">
              <label htmlFor="trim-end" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                End timestamp (SS or MM:SS)
              </label>
              <input
                id="trim-end"
                type="text"
                value={trimEnd}
                onChange={(e) => setTrimEnd(e.target.value)}
                className="wb-input w-full font-mono text-sm"
              />
            </div>
            <label
              className="min-h-[44px] flex items-center gap-2.5 rounded-[4px] border px-3 py-2 text-sm cursor-pointer"
              style={{
                backgroundColor: "var(--bg-elevated)",
                borderColor: "var(--border-default)",
              }}
            >
              <input
                type="checkbox"
                checked={trimPrecise}
                onChange={(e) => setTrimPrecise(e.target.checked)}
                className="h-4 w-4"
              />
              <span>Frame-accurate H.264 re-encode</span>
            </label>
          </div>
        )}

        {operation === "extract-audio" && (
          <div className="space-y-1.5 max-w-xs">
            <label htmlFor="audio-format" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Output audio format
            </label>
            <select
              id="audio-format"
              value={audioFormat}
              onChange={(e) => setAudioFormat(e.target.value as FfmpegAudioFormat)}
              className="wb-input w-full text-sm"
            >
              <option value="mp3">MP3 (V2 LAME)</option>
              <option value="wav">WAV (PCM 16-bit)</option>
              <option value="m4a">M4A (AAC 192 kbps)</option>
            </select>
          </div>
        )}

        {operation === "compress" && (
          <div className="space-y-1.5 max-w-xs">
            <label htmlFor="compress-target-mb" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
              Target output size (MB, 0.2 to 2048)
            </label>
            <input
              id="compress-target-mb"
              type="number"
              min={0.2}
              max={2048}
              step={0.5}
              value={targetMb}
              onChange={(e) => {
                const parsed = Number.parseFloat(e.target.value);
                setTargetMb(Number.isFinite(parsed) ? parsed : 8);
              }}
              className="wb-input w-full font-mono text-sm tabular-nums"
            />
          </div>
        )}

        {operation === "to-gif" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="space-y-1.5">
              <label htmlFor="gif-start" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Start (SS or MM:SS)
              </label>
              <input
                id="gif-start"
                type="text"
                value={gifStart}
                onChange={(e) => setGifStart(e.target.value)}
                className="wb-input w-full font-mono text-sm"
              />
            </div>
            <div className="space-y-1.5">
              <label htmlFor="gif-duration" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Duration secs (0.5 to 30)
              </label>
              <input
                id="gif-duration"
                type="number"
                min={0.5}
                max={30}
                step={0.5}
                value={gifDuration}
                onChange={(e) => setGifDuration(Number.parseFloat(e.target.value) || 5)}
                className="wb-input w-full font-mono text-sm tabular-nums"
              />
            </div>
            <div className="space-y-1.5">
              <label htmlFor="gif-fps" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                FPS (5 to 30)
              </label>
              <input
                id="gif-fps"
                type="number"
                min={5}
                max={30}
                value={gifFps}
                onChange={(e) => setGifFps(Number.parseInt(e.target.value, 10) || 15)}
                className="wb-input w-full font-mono text-sm tabular-nums"
              />
            </div>
            <div className="space-y-1.5">
              <label htmlFor="gif-width" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Width px (120 to 1280)
              </label>
              <input
                id="gif-width"
                type="number"
                min={120}
                max={1280}
                value={gifWidth}
                onChange={(e) => setGifWidth(Number.parseInt(e.target.value, 10) || 480)}
                className="wb-input w-full font-mono text-sm tabular-nums"
              />
            </div>
          </div>
        )}

        {operation === "sequence-to-mp4" && (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 max-w-md">
            <div className="space-y-1.5">
              <label htmlFor="seq-fps" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                Framerate FPS (1 to 120)
              </label>
              <input
                id="seq-fps"
                type="number"
                min={1}
                max={120}
                value={seqFps}
                onChange={(e) => setSeqFps(Number.parseInt(e.target.value, 10) || 24)}
                className="wb-input w-full font-mono text-sm tabular-nums"
              />
            </div>
            <div className="space-y-1.5">
              <label htmlFor="seq-crf" className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                H.264 CRF quality (0 to 51)
              </label>
              <input
                id="seq-crf"
                type="number"
                min={0}
                max={51}
                value={seqCrf}
                onChange={(e) => setSeqCrf(Number.parseInt(e.target.value, 10) || 18)}
                className="wb-input w-full font-mono text-sm tabular-nums"
              />
            </div>
          </div>
        )}

        <div className="flex justify-end">
          <button
            type="submit"
            disabled={submitting}
            className="wb-btn-primary"
          >
            {submitting ? "Enqueuing FFmpeg job..." : "Enqueue FFmpeg Job"}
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

      {!activeJob ? (
        <section className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          No FFmpeg job queued yet. Select a workflow, attach a media file or PNG sequence ZIP, and click Enqueue FFmpeg Job.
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
                  className="wb-btn-secondary text-xs"
                >
                  {cancelling ? "Cancelling..." : "Cancel Job"}
                </button>
              )}
              {activeJob.status === "completed" && activeJob.has_output && (
                <a
                  href={`/api/jobs/${activeJob.id}/download`}
                  download={activeJob.output_filename ?? "media-output"}
                  className="wb-btn-primary inline-flex items-center text-xs no-underline"
                >
                  Download {activeJob.output_filename ?? "Output"}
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
              className="h-full"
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
