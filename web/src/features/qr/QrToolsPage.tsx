import { useState } from "react";
import { QrGeneratePanel } from "./QrGeneratePanel";
import { QrScanPanel } from "./QrScanPanel";

type QrSubTab = "generate" | "scan";

const SUB_TABS: Array<{ id: QrSubTab; label: string }> = [
  { id: "generate", label: "Generate QR" },
  { id: "scan", label: "Scan QR Image" },
];

export function QrToolsPage() {
  const [subTab, setSubTab] = useState<QrSubTab>("generate");

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          QR Generator &amp; Scanner
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Generate custom SVG/PNG QR codes or decode QR images locally without external services.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="QR utilities"
        className="flex flex-wrap items-center gap-2"
      >
        {SUB_TABS.map((tab) => {
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              role="tab"
              type="button"
              aria-selected={active}
              onClick={() => setSubTab(tab.id)}
              className="min-h-[44px] rounded-[4px] border px-3.5 py-2 text-sm font-medium transition-colors cursor-pointer"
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

      {subTab === "generate" && <QrGeneratePanel />}
      {subTab === "scan" && <QrScanPanel />}
    </div>
  );
}
