import { useEffect, useState } from "react";
import { CertificatesPanel } from "./CertificatesPanel";
import { JwtPanel } from "./JwtPanel";
import { KeypairPanel } from "./KeypairPanel";
import { PasswordHashPanel } from "./PasswordHashPanel";

export type AuthSubTab = "jwt" | "password" | "certs" | "keys";

interface AuthToolsPageProps {
  initialSubTab?: AuthSubTab;
}

const SUB_TABS: Array<{ id: AuthSubTab; label: string }> = [
  { id: "jwt", label: "JWT Inspector" },
  { id: "password", label: "Bcrypt / Argon2" },
  { id: "certs", label: "Certificates (X.509)" },
  { id: "keys", label: "Keypair Generator" },
];

export function AuthToolsPage({ initialSubTab = "jwt" }: AuthToolsPageProps) {
  const [subTab, setSubTab] = useState<AuthSubTab>(initialSubTab);

  useEffect(() => {
    setSubTab(initialSubTab);
  }, [initialSubTab]);

  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Auth, Certificates &amp; Crypto Tools
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Inspect JWTs, hash/verify passwords, inspect or generate X.509 dev certificates, and create ephemeral asymmetric keypairs locally.
        </p>
      </div>

      <div
        role="tablist"
        aria-label="Auth and crypto utilities"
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
              className="min-h-[44px] rounded-[4px] border px-3.5 py-2 text-sm font-medium transition-[border-color] cursor-pointer"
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
      {subTab === "certs" && <CertificatesPanel />}
      {subTab === "keys" && <KeypairPanel />}
    </div>
  );
}
