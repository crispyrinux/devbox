import { useState } from "react";
import { MdToPdfPanel } from "./MdToPdfPanel";
import { PdfDocxPanel } from "./PdfDocxPanel";

type DocsTab = "pdf-docx" | "md-pdf";

const TABS: Array<{ id: DocsTab; label: string }> = [
  { id: "pdf-docx", label: "PDF <-> DOCX" },
  { id: "md-pdf", label: "Markdown -> PDF" },
];

export function DocsPage() {
  const [activeTab, setActiveTab] = useState<DocsTab>("pdf-docx");

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="text-lg font-semibold tracking-tight">
            Document Conversion
          </h1>
          <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
            Convert PDF/DOCX documents via LibreOffice or AI structure validation, and compile Markdown to styled PDFs with Typst or Pandoc.
          </p>
        </div>

        <div
          className="inline-flex rounded-[4px] border p-1 gap-1"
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

      {activeTab === "pdf-docx" ? <PdfDocxPanel /> : <MdToPdfPanel />}
    </div>
  );
}
