import { YoutubeDownloaderPanel } from "./YoutubeDownloaderPanel";

export function MediaPage() {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Media &amp; Creative Utilities
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Download YouTube MP4/MP3 via yt-dlp + ffmpeg through the Async Job Queue with live progress streaming.
        </p>
      </div>

      <YoutubeDownloaderPanel />
    </div>
  );
}
