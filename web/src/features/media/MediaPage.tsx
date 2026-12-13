import { useState } from "react";
import { FfmpegToolsPanel } from "./FfmpegToolsPanel";
import { YoutubeDownloaderPanel } from "./YoutubeDownloaderPanel";

type MediaSubTab = "youtube" | "ffmpeg";

const MEDIA_TABS: Array<{ id: MediaSubTab; label: string }> = [
  { id: "youtube", label: "YouTube Downloader" },
  { id: "ffmpeg", label: "FFmpeg Utilities" },
];

export function MediaPage() {
  const [subTab, setSubTab] = useState<MediaSubTab>("youtube");

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Media &amp; Creative Utilities
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Download YouTube MP4/MP3 or run local FFmpeg trim, audio extraction, two-pass compression, GIF, and PNG sequence renders.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Media utilities"
        className="flex flex-wrap items-center gap-2"
      >
        {MEDIA_TABS.map((tab) => {
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              role="tab"
              type="button"
              aria-selected={active}
              onClick={() => setSubTab(tab.id)}
              className="min-h-[44px] rounded-[4px] border px-3.5 py-2 text-sm font-medium cursor-pointer"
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
              {tab.label}
            </button>
          );
        })}
      </div>

      {subTab === "youtube" && <YoutubeDownloaderPanel />}
      {subTab === "ffmpeg" && <FfmpegToolsPanel />}
    </div>
  );
}
