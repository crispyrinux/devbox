import { CertificatesPanel } from "./CertificatesPanel";
import { JwtPanel } from "./JwtPanel";
import { KeypairPanel } from "./KeypairPanel";
import { PasswordHashPanel } from "./PasswordHashPanel";

export type AuthSubTab = "jwt" | "password" | "certs" | "keys";

interface AuthToolsPageProps {
  activeSubTab?: AuthSubTab;
}

export function AuthToolsPage({ activeSubTab = "jwt" }: AuthToolsPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "jwt" && <JwtPanel />}
      {activeSubTab === "password" && <PasswordHashPanel />}
      {activeSubTab === "certs" && <CertificatesPanel />}
      {activeSubTab === "keys" && <KeypairPanel />}
    </div>
  );
}
