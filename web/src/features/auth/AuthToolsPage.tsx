import { useState } from "react";
import { JwtPanel } from "./JwtPanel";
import { PasswordHashPanel } from "./PasswordHashPanel";

type AuthSubTab = "jwt" | "password";

const SUB_TABS: Array<{ id: AuthSubTab; label: string }> = [
  { id: "jwt", label: "JWT Inspector" },
  { id: "password", label: "Bcrypt / Argon2" },
];

export function AuthToolsPage() {
  const [subTab, setSubTab] = useState<AuthSubTab>("jwt");

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Auth &amp; Security Dev Tools
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Inspect JWTs offline and generate or verify password hashes locally.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Auth utilities"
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

      {subTab === "jwt" && <JwtPanel />}
      {subTab === "password" && <PasswordHashPanel />}
    </div>
  );
}
