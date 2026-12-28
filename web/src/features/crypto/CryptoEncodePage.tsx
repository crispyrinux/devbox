import { EncodePanel } from "./EncodePanel";
import { HashPanel } from "./HashPanel";
import { IdGeneratorPanel } from "./IdGeneratorPanel";

export type CryptoSubTab = "hash" | "encode" | "ids";

interface CryptoEncodePageProps {
  activeSubTab?: CryptoSubTab;
}

export function CryptoEncodePage({ activeSubTab = "hash" }: CryptoEncodePageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "hash" && <HashPanel />}
      {activeSubTab === "encode" && <EncodePanel />}
      {activeSubTab === "ids" && <IdGeneratorPanel />}
    </div>
  );
}
