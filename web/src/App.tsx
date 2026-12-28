import { useCallback, useEffect, useState } from "react";
import { BlueprintShell } from "./components/BlueprintShell";
import {
  parseToolRouteFromLocation,
  type ToolRouteId,
} from "./components/navCatalog";
import { AiSettingsPage } from "./features/ai/AiSettingsPage";
import { AuthToolsPage, type AuthSubTab } from "./features/auth/AuthToolsPage";
import {
  CryptoEncodePage,
  type CryptoSubTab,
} from "./features/crypto/CryptoEncodePage";
import { DevTextPage, type TextSubTab } from "./features/dev_text/DevTextPage";
import { DocsPage, type DocsSubTab } from "./features/docs/DocsPage";
import { FileUtilsPage, type FileTab } from "./features/files/FileUtilsPage";
import { ImageToolsPage, type ImagesSubTab } from "./features/images/ImageToolsPage";
import { InboxPage } from "./features/inbox/InboxPage";
import { JobsPage } from "./features/jobs/JobsPage";
import { LogsPage } from "./features/logs/LogsPage";
import { MediaPage, type MediaSubTab } from "./features/media/MediaPage";
import { NetworkPage, type NetworkSubTab } from "./features/network/NetworkPage";
import { QrToolsPage, type QrSubTab } from "./features/qr/QrToolsPage";
import {
  SpecialistPage,
  type SpecialistSubTab,
} from "./features/specialist/SpecialistPage";
import { StyleguidePage } from "./features/styleguide/StyleguidePage";
import { SystemPage } from "./features/system/SystemPage";
import { useTheme } from "./hooks/useTheme";

export function App() {
  const [activeRoute, setActiveRoute] = useState<ToolRouteId>(
    parseToolRouteFromLocation
  );
  const { theme, toggleTheme } = useTheme();

  useEffect(() => {
    function handleHashChange() {
      setActiveRoute(parseToolRouteFromLocation());
    }
    window.addEventListener("hashchange", handleHashChange);
    return () => window.removeEventListener("hashchange", handleHashChange);
  }, []);

  const selectRoute = useCallback((route: ToolRouteId) => {
    setActiveRoute(route);
    if (typeof window !== "undefined") {
      const targetHash = `#${route}`;
      if (window.location.pathname !== "/" || window.location.hash !== targetHash) {
        window.history.pushState(null, "", `/${targetHash}`);
      }
      window.scrollTo({ top: 0, behavior: "auto" });
    }
  }, []);

  const handleOpenTool = useCallback(
    (toolId: string) => {
      const routeMap: Record<string, ToolRouteId> = {
        "hash-encoding": "crypto/hash",
        "jwt-inspector": "auth/jwt",
        "cert-crypto": "auth/certs",
        qr: "qr/generate",
        formatters: "text/structured",
        "image-tools": "images/batch",
        "youtube-media": "media/youtube",
        "pdf-docx": "docs/pdf-docx",
        "md-to-pdf": "docs/md-pdf",
        "markitdown-rs": "docs/markitdown",
        "pdf-utils": "docs/pdf-utils",
        "file-utils": "files/duplicates",
        specialist: "specialist/evm",
        "port-inspector": "network/ports",
        "lan-drop": "network/lan-drop",
        "ai-settings": "ai",
      };
      selectRoute(routeMap[toolId] ?? "inbox");
    },
    [selectRoute]
  );

  function renderActiveTool() {
    if (activeRoute === "inbox") return <InboxPage />;
    if (activeRoute === "jobs") return <JobsPage />;
    if (activeRoute === "logs") return <LogsPage />;
    if (activeRoute === "ai") return <AiSettingsPage />;
    if (activeRoute === "system") return <SystemPage onOpenTool={handleOpenTool} />;
    if (activeRoute === "styleguide") {
      return (
        <StyleguidePage
          theme={theme}
          onToggleTheme={toggleTheme}
          onBackToDashboard={() => selectRoute("inbox")}
        />
      );
    }

    if (activeRoute.startsWith("crypto/")) {
      const sub = activeRoute.slice("crypto/".length) as CryptoSubTab;
      return <CryptoEncodePage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("auth/")) {
      const sub = activeRoute.slice("auth/".length) as AuthSubTab;
      return <AuthToolsPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("text/")) {
      const sub = activeRoute.slice("text/".length) as TextSubTab;
      return <DevTextPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("qr/")) {
      const sub = activeRoute.slice("qr/".length) as QrSubTab;
      return <QrToolsPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("images/")) {
      const sub = activeRoute.slice("images/".length) as ImagesSubTab;
      return <ImageToolsPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("media/")) {
      const sub = activeRoute.slice("media/".length) as MediaSubTab;
      return <MediaPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("docs/")) {
      const sub = activeRoute.slice("docs/".length) as DocsSubTab;
      return <DocsPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("files/")) {
      const sub = activeRoute.slice("files/".length) as FileTab;
      return <FileUtilsPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("network/")) {
      const sub = activeRoute.slice("network/".length) as NetworkSubTab;
      return <NetworkPage activeSubTab={sub} />;
    }
    if (activeRoute.startsWith("specialist/")) {
      const sub = activeRoute.slice("specialist/".length) as SpecialistSubTab;
      return <SpecialistPage activeSubTab={sub} />;
    }

    return <InboxPage />;
  }

  return (
    <BlueprintShell
      activeRoute={activeRoute}
      onSelectRoute={selectRoute}
      theme={theme}
      onToggleTheme={toggleTheme}
    >
      {renderActiveTool()}
    </BlueprintShell>
  );
}

export default App;
