import { FfmpegToolsPanel } from "./FfmpegToolsPanel";
import { YoutubeDownloaderPanel } from "./YoutubeDownloaderPanel";

export type MediaSubTab = "youtube" | "ffmpeg";

interface MediaPageProps {
  activeSubTab?: MediaSubTab;
}

export function MediaPage({ activeSubTab = "youtube" }: MediaPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "youtube" && <YoutubeDownloaderPanel />}
      {activeSubTab === "ffmpeg" && <FfmpegToolsPanel />}
    </div>
  );
}
