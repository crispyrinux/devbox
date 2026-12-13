import { useState } from "react";
import { EncodePanel } from "./EncodePanel";
import { HashPanel } from "./HashPanel";
import { IdGeneratorPanel } from "./IdGeneratorPanel";

type CryptoSubTab = "hash" | "encode" | "ids";

const SUB_TABS: Array<{ id: CryptoSubTab; label: string }> = [
  { id: "hash", label: "Hash & HMAC" },
  { id: "encode", label: "Encoding" },
  { id: "ids", label: "ID Generator" },
];

export function CryptoEncodePage() {
  const [subTab, setSubTab] = useState<CryptoSubTab>("hash");

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-baseline justify-between gap-2">
        <div>
          <h1 className="text-lg font-semibold tracking-tight">
            Hash, HMAC, Encoding &amp; IDs
          </h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Pure Rust utilities for digests, webhook signatures, codecs, and unique identifiers.
          </p>
        </div>
      </div>

      <div
        role="tablist"
        aria-label="Hash and encoding tools"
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

      {subTab === "hash" && <HashPanel />}
      {subTab === "encode" && <EncodePanel />}
      {subTab === "ids" && <IdGeneratorPanel />}
    </div>
  );
}
