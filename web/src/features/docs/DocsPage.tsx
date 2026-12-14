import { useEffect, useState } from "react";
import { MarkitdownPanel } from "./MarkitdownPanel";
import { MdToPdfPanel } from "./MdToPdfPanel";
import { PdfDocxPanel } from "./PdfDocxPanel";
import { PdfUtilsPanel } from "./PdfUtilsPanel";

export type DocsSubTab = "pdf-docx" | "md-pdf" | "markitdown" | "pdf-utils";

interface DocsPageProps {
  initialSubTab?: DocsSubTab;
}

const TABS: Array<{ id: DocsSubTab; label: string }> = [
  { id: "pdf-docx", label: "PDF <-> DOCX" },
  { id: "md-pdf", label: "Markdown -> PDF" },
  { id: "markitdown", label: "Docs -> Markdown (Rust)" },
  { id: "pdf-utils", label: "PDF Utilities" },
];

export function DocsPage({ initialSubTab = "pdf-docx" }: DocsPageProps) {
  const [activeTab, setActiveTab] = useState<DocsSubTab>(initialSubTab);

  useEffect(() => {
    setActiveTab(initialSubTab);
  }, [initialSubTab]);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-lg font-semibold tracking-tight">
            Document & PDF Workbench
          </h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Convert PDF/DOCX, compile Markdown to PDFs, batch convert documents to Markdown in pure Rust, and merge/split/rotate/watermark PDFs.
          </p>
        </div>

        <div
          className="flex flex-wrap rounded-[4px] border p-1 gap-1"
          style={{
            backgroundColor: "var(--bg-elevated)",
            borderColor: "var(--border-default)",
          }}
          role="tablist"
          aria-label="Document tools"
        >
          {TABS.map((tab) => {
            const active = activeTab === tab.id;
            return (
              <button
                key={tab.id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setActiveTab(tab.id)}
                className="min-h-[44px] rounded-[3px] px-3.5 text-sm font-medium cursor-pointer"
                style={
                  active
                    ? {
                        backgroundColor: "var(--accent-primary)",
                        color: "var(--accent-ink)",
                      }
                    : {
                        backgroundColor: "transparent",
                        color: "var(--text-primary)",
                      }
                }
              >
                {tab.label}
              </button>
            );
          })}
        </div>
      </div>

      {activeTab === "pdf-docx" && <PdfDocxPanel />}
      {activeTab === "md-pdf" && <MdToPdfPanel />}
      {activeTab === "markitdown" && <MarkitdownPanel />}
      {activeTab === "pdf-utils" && <PdfUtilsPanel />}
    </div>
  );
}
