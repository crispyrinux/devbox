import { useCallback, useEffect, useState } from "react";
import { TopBar, type ActiveView } from "./components/TopBar";
import { AuthToolsPage, type AuthSubTab } from "./features/auth/AuthToolsPage";
import { AiSettingsPage } from "./features/ai/AiSettingsPage";
import { CryptoEncodePage } from "./features/crypto/CryptoEncodePage";
import { DevTextPage } from "./features/dev_text/DevTextPage";
import { DocsPage, type DocsSubTab } from "./features/docs/DocsPage";
import { FileUtilsPage } from "./features/files/FileUtilsPage";
import { InboxPage } from "./features/inbox/InboxPage";
import { ImageToolsPage } from "./features/images/ImageToolsPage";
import { JobsPage } from "./features/jobs/JobsPage";
import { LogsPage } from "./features/logs/LogsPage";
import { MediaPage } from "./features/media/MediaPage";
import { NetworkPage, type NetworkSubTab } from "./features/network/NetworkPage";
import { QrToolsPage } from "./features/qr/QrToolsPage";
import { SpecialistPage } from "./features/specialist/SpecialistPage";
import { SystemPage } from "./features/system/SystemPage";
import { useTheme } from "./hooks/useTheme";

function parseHashState(): {
  view: ActiveView;
  networkTab: NetworkSubTab;
  docsTab: DocsSubTab;
  authTab: AuthSubTab;
} {
  if (typeof window === "undefined") {
    return { view: "inbox", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  }
  const hash = window.location.hash.replace(/^#/, "").toLowerCase();
  if (hash === "crypto") return { view: "crypto", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "auth/certs") return { view: "auth", networkTab: "ports", docsTab: "pdf-docx", authTab: "certs" };
  if (hash === "auth/keys") return { view: "auth", networkTab: "ports", docsTab: "pdf-docx", authTab: "keys" };
  if (hash === "auth") return { view: "auth", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "qr") return { view: "qr", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "text") return { view: "text", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "images") return { view: "images", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "media") return { view: "media", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "docs/md-pdf") return { view: "docs", networkTab: "ports", docsTab: "md-pdf", authTab: "jwt" };
  if (hash === "docs/markitdown") return { view: "docs", networkTab: "ports", docsTab: "markitdown", authTab: "jwt" };
  if (hash === "docs/pdf-utils") return { view: "docs", networkTab: "ports", docsTab: "pdf-utils", authTab: "jwt" };
  if (hash === "docs") return { view: "docs", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "files") return { view: "files", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "specialist") return { view: "specialist", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "network/lan-drop") return { view: "network", networkTab: "lan-drop", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "network") return { view: "network", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "jobs") return { view: "jobs", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "logs") return { view: "logs", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "ai") return { view: "ai", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  if (hash === "system") return { view: "system", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
  return { view: "inbox", networkTab: "ports", docsTab: "pdf-docx", authTab: "jwt" };
}

export function App() {
  const initial = parseHashState();
  const [activeView, setActiveView] = useState<ActiveView>(initial.view);
  const [networkTab, setNetworkTab] = useState<NetworkSubTab>(initial.networkTab);
  const [docsTab, setDocsTab] = useState<DocsSubTab>(initial.docsTab);
  const [authTab, setAuthTab] = useState<AuthSubTab>(initial.authTab);
  const { theme, toggleTheme } = useTheme();

  useEffect(() => {
    function handleHashChange() {
      const next = parseHashState();
      setActiveView(next.view);
      setNetworkTab(next.networkTab);
      setDocsTab(next.docsTab);
      setAuthTab(next.authTab);
    }
    window.addEventListener("hashchange", handleHashChange);
    return () => window.removeEventListener("hashchange", handleHashChange);
  }, []);

  const selectView = useCallback((view: ActiveView, subHash?: string) => {
    setActiveView(view);
    if (view === "network") {
      setNetworkTab(subHash === "lan-drop" ? "lan-drop" : "ports");
    }
    if (view === "docs") {
      if (subHash === "md-pdf" || subHash === "markitdown" || subHash === "pdf-utils") {
        setDocsTab(subHash);
      } else {
        setDocsTab("pdf-docx");
      }
    }
    if (view === "auth") {
      if (subHash === "password" || subHash === "certs" || subHash === "keys") {
        setAuthTab(subHash);
      } else {
        setAuthTab("jwt");
      }
    }
    if (typeof window !== "undefined") {
      const targetHash = subHash ? `#${view}/${subHash}` : `#${view}`;
      if (window.location.hash !== targetHash) {
        window.history.pushState(null, "", targetHash);
      }
    }
  }, []);

  const handleOpenTool = useCallback(
    (toolId: string) => {
      if (toolId === "hash-encoding") {
        selectView("crypto");
      } else if (toolId === "jwt-inspector") {
        selectView("auth");
      } else if (toolId === "cert-crypto") {
        selectView("auth", "certs");
      } else if (toolId === "qr") {
        selectView("qr");
      } else if (toolId === "formatters") {
        selectView("text");
      } else if (toolId === "image-tools") {
        selectView("images");
      } else if (toolId === "youtube-media") {
        selectView("media");
      } else if (toolId === "pdf-docx") {
        selectView("docs");
      } else if (toolId === "md-to-pdf") {
        selectView("docs", "md-pdf");
      } else if (toolId === "markitdown-rs") {
        selectView("docs", "markitdown");
      } else if (toolId === "pdf-utils") {
        selectView("docs", "pdf-utils");
      } else if (toolId === "file-utils") {
        selectView("files");
      } else if (toolId === "specialist") {
        selectView("specialist");
      } else if (toolId === "port-inspector") {
        selectView("network", undefined);
      } else if (toolId === "lan-drop") {
        selectView("network", "lan-drop");
      } else if (toolId === "ai-settings") {
        selectView("ai");
      } else {
        selectView("inbox");
      }
    },
    [selectView]
  );

  return (
    <div className="min-h-screen flex flex-col">
      <TopBar
        activeView={activeView}
        onSelectView={selectView}
        theme={theme}
        onToggleTheme={toggleTheme}
      />

      <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-6 sm:px-6">
        {activeView === "inbox" && <InboxPage />}
        {activeView === "crypto" && <CryptoEncodePage />}
        {activeView === "auth" && <AuthToolsPage initialSubTab={authTab} />}
        {activeView === "qr" && <QrToolsPage />}
        {activeView === "text" && <DevTextPage />}
        {activeView === "images" && <ImageToolsPage />}
        {activeView === "media" && <MediaPage />}
        {activeView === "docs" && <DocsPage initialSubTab={docsTab} />}
        {activeView === "files" && <FileUtilsPage />}
        {activeView === "specialist" && <SpecialistPage />}
        {activeView === "network" && <NetworkPage initialSubTab={networkTab} />}
        {activeView === "jobs" && <JobsPage />}
        {activeView === "logs" && <LogsPage />}
        {activeView === "ai" && <AiSettingsPage />}
        {activeView === "system" && <SystemPage onOpenTool={handleOpenTool} />}
      </main>
    </div>
  );
}

export default App;
