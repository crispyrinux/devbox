import { QrGeneratePanel } from "./QrGeneratePanel";
import { QrScanPanel } from "./QrScanPanel";

export type QrSubTab = "generate" | "scan";

interface QrToolsPageProps {
  activeSubTab?: QrSubTab;
}

export function QrToolsPage({ activeSubTab = "generate" }: QrToolsPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "generate" && <QrGeneratePanel />}
      {activeSubTab === "scan" && <QrScanPanel />}
    </div>
  );
}
