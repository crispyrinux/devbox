import { useState } from "react";
import { DiffPanel } from "./DiffPanel";
import { JqPanel } from "./JqPanel";
import { RegexPanel } from "./RegexPanel";
import { SqlPanel } from "./SqlPanel";
import { StructuredPanel } from "./StructuredPanel";
import { TimeCronPanel } from "./TimeCronPanel";

type TextSubTab = "structured" | "jq" | "sql" | "regex" | "diff" | "time";

const SUB_TABS: Array<{ id: TextSubTab; label: string }> = [
  { id: "structured", label: "JSON / YAML / TOML" },
  { id: "jq", label: "jq Query" },
  { id: "sql", label: "SQL" },
  { id: "regex", label: "Regex" },
  { id: "diff", label: "Diff" },
  { id: "time", label: "Time & Cron" },
];

export function DevTextPage() {
  const [subTab, setSubTab] = useState<TextSubTab>("structured");

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Formatters, Query &amp; Text Utilities
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Config conversion, jq queries, SQL indentation, regex matching, diffs, and time/cron tools.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Formatter and text tools"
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

      {subTab === "structured" && <StructuredPanel />}
      {subTab === "jq" && <JqPanel />}
      {subTab === "sql" && <SqlPanel />}
      {subTab === "regex" && <RegexPanel />}
      {subTab === "diff" && <DiffPanel />}
      {subTab === "time" && <TimeCronPanel />}
    </div>
  );
}
