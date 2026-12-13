import { useCallback, useEffect, useRef, useState, type FormEvent } from "react";
import { StatusTag } from "../../components/StatusTag";
import {
  deleteLanDropFile,
  fetchLanDropStatus,
  startLanDropSession,
  stopLanDropSession,
  uploadLanDropFile,
} from "../../lib/api";
import type { LanDropBindMode, LanDropStatus } from "../../lib/types";

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function LanDropPanel() {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [status, setStatus] = useState<LanDropStatus | null>(null);
  const [bindMode, setBindMode] = useState<LanDropBindMode>("lan");
  const [ttlMinutes, setTtlMinutes] = useState<number>(15);
  const [loading, setLoading] = useState<boolean>(true);
  const [busyAction, setBusyAction] = useState<boolean>(false);
  const [uploading, setUploading] = useState<boolean>(false);
  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [copiedUrl, setCopiedUrl] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);

  const refreshStatus = useCallback(async () => {
    try {
      const next = await fetchLanDropStatus();
      setStatus(next);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to fetch LAN Drop status."
      );
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refreshStatus();
  }, [refreshStatus]);

  useEffect(() => {
    if (!status?.active) return;
    const timer = window.setInterval(() => {
      void refreshStatus();
    }, 4000);
    return () => window.clearInterval(timer);
  }, [status?.active, refreshStatus]);

  async function handleStart(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setBusyAction(true);
    setError(null);
    try {
      const started = await startLanDropSession({
        bind_mode: bindMode,
        ttl_minutes: ttlMinutes,
      });
      setStatus(started);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to start LAN Drop session."
      );
    } finally {
      setBusyAction(false);
    }
  }

  async function handleStop() {
    setBusyAction(true);
    setError(null);
    try {
      const stopped = await stopLanDropSession();
      setStatus(stopped);
      setSelectedFile(null);
      if (fileInputRef.current) {
        fileInputRef.current.value = "";
      }
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to stop LAN Drop session."
      );
    } finally {
      setBusyAction(false);
    }
  }

  async function handleUploadPcFile(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (!selectedFile) {
      setError("Choose a file from this PC before sending to the session.");
      return;
    }
    setUploading(true);
    setError(null);
    try {
      await uploadLanDropFile(selectedFile);
      setSelectedFile(null);
      if (fileInputRef.current) {
        fileInputRef.current.value = "";
      }
      await refreshStatus();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to upload file to session."
      );
    } finally {
      setUploading(false);
    }
  }

  async function handleDeleteFile(fileId: string) {
    setError(null);
    try {
      await deleteLanDropFile(fileId);
      await refreshStatus();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to remove session file."
      );
    }
  }

  async function handleCopyUrl(url: string) {
    try {
      await navigator.clipboard.writeText(url);
      setCopiedUrl(true);
      window.setTimeout(() => setCopiedUrl(false), 1500);
    } catch {
      setError("Clipboard access was blocked by the browser.");
    }
  }

  const session = status?.session ?? null;

  return (
    <div className="space-y-4">
      <div
        className="wb-panel p-4 text-sm flex flex-wrap items-center gap-2.5"
        style={{ color: "var(--text-secondary)" }}
      >
        <StatusTag tone="neutral" label="ISOLATED SESSION" />
        <span>
          DevBox main server remains bound to 127.0.0.1. LAN Drop opens a temporary listener protected by a one-time 256-bit token and auto-expires after its TTL.
        </span>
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

      {loading ? (
        <div className="wb-panel p-5 text-sm" style={{ color: "var(--text-secondary)" }}>
          Checking LAN Drop session state...
        </div>
      ) : !session ? (
        <form onSubmit={handleStart} className="wb-panel p-4 sm:p-5 space-y-4" noValidate>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="text-base font-semibold">Start Ephemeral LAN Drop Session</h2>
              <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                Scan the QR code from your phone over the same Wi-Fi network to transfer files without cloud storage.
              </p>
            </div>
            <StatusTag tone="neutral" label="INACTIVE" />
          </div>

          <div
            className="rounded-[4px] border p-3.5 text-xs font-mono"
            style={{
              backgroundColor: "var(--bg-elevated)",
              borderColor: "var(--border-default)",
              color: "var(--text-secondary)",
            }}
          >
            Detected LAN IPv4:{" "}
            <span style={{ color: "var(--text-primary)" }}>
              {status?.detected_lan_ip ?? "Not detected (use Loopback mode for local testing)"}
            </span>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <label
                htmlFor="lan-drop-bind-mode"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Listener bind mode
              </label>
              <select
                id="lan-drop-bind-mode"
                value={bindMode}
                onChange={(e) => setBindMode(e.target.value as LanDropBindMode)}
                className="wb-input min-h-[44px] w-full px-3 py-2 text-sm"
              >
                <option value="lan">LAN Wi-Fi (phone + laptop)</option>
                <option value="loopback">Loopback 127.0.0.1 (Local test)</option>
              </select>
            </div>

            <div className="space-y-1.5">
              <label
                htmlFor="lan-drop-ttl"
                className="block text-xs font-medium"
                style={{ color: "var(--text-secondary)" }}
              >
                Auto-expire TTL
              </label>
              <select
                id="lan-drop-ttl"
                value={ttlMinutes}
                onChange={(e) => setTtlMinutes(Number.parseInt(e.target.value, 10))}
                className="wb-input min-h-[44px] w-full px-3 py-2 text-sm"
              >
                <option value={5}>5 minutes</option>
                <option value={15}>15 minutes</option>
                <option value={30}>30 minutes</option>
                <option value={60}>60 minutes</option>
              </select>
            </div>
          </div>

          <div className="flex justify-end">
            <button
              type="submit"
              disabled={busyAction}
              className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
            >
              {busyAction ? "Starting listener..." : "Start LAN Drop Session"}
            </button>
          </div>
        </form>
      ) : (
        <div className="space-y-4">
          <section className="wb-panel p-4 sm:p-5 space-y-4">
            <div
              className="flex flex-wrap items-center justify-between gap-3 border-b pb-4"
              style={{ borderColor: "var(--border-subtle)" }}
            >
              <div className="space-y-1">
                <div className="flex flex-wrap items-center gap-2">
                  <h2 className="text-base font-semibold">Active LAN Drop Session</h2>
                  <StatusTag tone="ok" label="LISTENING" />
                  <StatusTag
                    tone="neutral"
                    label={session.bind_mode === "loopback" ? "LOOPBACK" : "LAN WIFI"}
                  />
                </div>
                <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                  {session.host_ip}:{session.port} | TTL {session.ttl_minutes} min | Expires {new Date(session.expires_at).toLocaleTimeString()}
                </p>
              </div>

              <button
                type="button"
                disabled={busyAction}
                onClick={handleStop}
                className="min-h-[44px] rounded-[4px] border px-4 py-2 text-sm font-medium cursor-pointer"
                style={{
                  backgroundColor: "var(--bg-elevated)",
                  borderColor: "var(--status-err)",
                  color: "var(--status-err)",
                }}
              >
                {busyAction ? "Stopping..." : "Stop Session"}
              </button>
            </div>

            <div className="grid grid-cols-1 gap-5 md:grid-cols-[240px_1fr] items-start">
              <div
                className="rounded-[4px] border p-3 flex flex-col items-center gap-2"
                style={{
                  backgroundColor: "#FFFFFF",
                  borderColor: "var(--border-default)",
                }}
              >
                <img
                  src={`data:image/svg+xml;charset=utf-8,${encodeURIComponent(session.qr_svg)}`}
                  alt="QR code for LAN Drop phone session"
                  className="h-52 w-52 object-contain"
                />
              </div>

              <div className="space-y-4 min-w-0">
                <div className="space-y-1.5">
                  <span className="block text-xs font-medium" style={{ color: "var(--text-secondary)" }}>
                    Session URL (token included)
                  </span>
                  <div className="flex flex-wrap items-center gap-2">
                    <code
                      className="wb-input min-h-[44px] flex-1 min-w-0 px-3 py-2.5 font-mono text-xs break-all"
                    >
                      {session.url}
                    </code>
                    <button
                      type="button"
                      onClick={() => handleCopyUrl(session.url)}
                      className="wb-btn-secondary min-h-[44px] px-3.5 py-2 text-xs"
                    >
                      {copiedUrl ? "Copied" : "Copy URL"}
                    </button>
                  </div>
                </div>

                <form
                  onSubmit={handleUploadPcFile}
                  className="rounded-[4px] border p-3.5 space-y-3"
                  style={{
                    backgroundColor: "var(--bg-elevated)",
                    borderColor: "var(--border-default)",
                  }}
                  noValidate
                >
                  <label
                    htmlFor="lan-drop-pc-file"
                    className="block text-xs font-medium"
                    style={{ color: "var(--text-secondary)" }}
                  >
                    Share file from PC to Phone (max 100 MiB)
                  </label>
                  <div className="flex flex-wrap items-center gap-2.5">
                    <input
                      ref={fileInputRef}
                      id="lan-drop-pc-file"
                      type="file"
                      onChange={(e) => setSelectedFile(e.target.files?.[0] ?? null)}
                      className="block flex-1 min-w-[200px] text-sm file:mr-3 file:min-h-[44px] file:rounded-[4px] file:border file:px-3 file:py-2 file:font-medium file:cursor-pointer"
                    />
                    <button
                      type="submit"
                      disabled={uploading}
                      className="wb-btn-primary min-h-[44px] px-4 py-2 text-sm"
                    >
                      {uploading ? "Sending..." : "Send to Session"}
                    </button>
                  </div>
                </form>
              </div>
            </div>
          </section>

          <section className="wb-panel p-4 sm:p-5 space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-sm font-semibold">Shared &amp; Received Files</h3>
              <button
                type="button"
                onClick={() => void refreshStatus()}
                className="wb-btn-secondary min-h-[44px] px-3 py-1.5 text-xs"
              >
                Refresh Files
              </button>
            </div>

            {session.files.length === 0 ? (
              <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
                No files in this session yet. Upload from this PC above or send a file from your phone page.
              </p>
            ) : (
              <ul className="space-y-2">
                {session.files.map((file) => (
                  <li
                    key={file.id}
                    className="rounded-[4px] border p-3 flex flex-wrap items-center justify-between gap-3"
                    style={{
                      backgroundColor: "var(--bg-elevated)",
                      borderColor: "var(--border-default)",
                    }}
                  >
                    <div className="min-w-0 space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="font-mono text-xs font-semibold break-all">
                          {file.filename}
                        </span>
                        <StatusTag
                          tone={file.origin === "phone" ? "accent" : "ok"}
                          label={file.origin === "phone" ? "FROM PHONE" : "FROM PC"}
                        />
                      </div>
                      <p className="font-mono text-xs tabular-nums" style={{ color: "var(--text-secondary)" }}>
                        {formatBytes(file.size_bytes)} | {file.content_type}
                      </p>
                    </div>

                    <div className="flex items-center gap-2">
                      <a
                        href={`/api/tools/network/lan-drop/files/${file.id}`}
                        download={file.filename}
                        className="wb-btn-primary inline-flex min-h-[44px] items-center px-3.5 py-2 text-xs no-underline"
                      >
                        Download
                      </a>
                      <button
                        type="button"
                        onClick={() => void handleDeleteFile(file.id)}
                        className="wb-btn-secondary min-h-[44px] px-3 py-2 text-xs"
                      >
                        Remove
                      </button>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
      )}
    </div>
  );
}
