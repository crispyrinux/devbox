import { LanDropPanel } from "./LanDropPanel";
import { PortInspectorPanel } from "./PortInspectorPanel";

export type NetworkSubTab = "ports" | "lan-drop";

interface NetworkPageProps {
  activeSubTab?: NetworkSubTab;
}

export function NetworkPage({ activeSubTab = "ports" }: NetworkPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "ports" && <PortInspectorPanel />}
      {activeSubTab === "lan-drop" && <LanDropPanel />}
    </div>
  );
}
