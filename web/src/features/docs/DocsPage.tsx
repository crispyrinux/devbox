import { MarkitdownPanel } from "./MarkitdownPanel";
import { MdToPdfPanel } from "./MdToPdfPanel";
import { PdfDocxPanel } from "./PdfDocxPanel";
import { PdfUtilsPanel } from "./PdfUtilsPanel";

export type DocsSubTab = "pdf-docx" | "md-pdf" | "markitdown" | "pdf-utils";

interface DocsPageProps {
  activeSubTab?: DocsSubTab;
}

export function DocsPage({ activeSubTab = "pdf-docx" }: DocsPageProps) {
  return (
    <div className="space-y-5">
      {activeSubTab === "pdf-docx" && <PdfDocxPanel />}
      {activeSubTab === "md-pdf" && <MdToPdfPanel />}
      {activeSubTab === "markitdown" && <MarkitdownPanel />}
      {activeSubTab === "pdf-utils" && <PdfUtilsPanel />}
    </div>
  );
}
