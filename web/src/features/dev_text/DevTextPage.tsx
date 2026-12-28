import { DiffPanel } from "./DiffPanel";
import { JqPanel } from "./JqPanel";
import { RegexPanel } from "./RegexPanel";
import { SqlPanel } from "./SqlPanel";
import { StructuredPanel } from "./StructuredPanel";
import { TimeCronPanel } from "./TimeCronPanel";

export type TextSubTab = "structured" | "jq" | "sql" | "regex" | "diff" | "time";

interface DevTextPageProps {
  activeSubTab?: TextSubTab;
}

export function DevTextPage({ activeSubTab = "structured" }: DevTextPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "structured" && <StructuredPanel />}
      {activeSubTab === "jq" && <JqPanel />}
      {activeSubTab === "sql" && <SqlPanel />}
      {activeSubTab === "regex" && <RegexPanel />}
      {activeSubTab === "diff" && <DiffPanel />}
      {activeSubTab === "time" && <TimeCronPanel />}
    </div>
  );
}
