import { useEffect, useState } from "react";
import { LanDropPanel } from "./LanDropPanel";
import { PortInspectorPanel } from "./PortInspectorPanel";

export type NetworkSubTab = "ports" | "lan-drop";

interface NetworkPageProps {
  initialSubTab?: NetworkSubTab;
}

const SUB_TABS: Array<{ id: NetworkSubTab; label: string }> = [
  { id: "ports", label: "Port Inspector" },
  { id: "lan-drop", label: "LAN Drop" },
];

export function NetworkPage({ initialSubTab = "ports" }: NetworkPageProps) {
  const [subTab, setSubTab] = useState<NetworkSubTab>(initialSubTab);

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Local Networking
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Inspect active local TCP/UDP listening ports or run a temporary QR-authenticated LAN file drop session.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Local networking utilities"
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

      {subTab === "ports" && <PortInspectorPanel />}
      {subTab === "lan-drop" && <LanDropPanel />}
    </div>
  );
}
