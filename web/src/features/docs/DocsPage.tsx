import { PdfDocxPanel } from "./PdfDocxPanel";

export function DocsPage() {
  return (
    <div className="space-y-5">
      <div>
        <h1 className="text-lg font-semibold tracking-tight">
          Document Conversion
        </h1>
        <p className="text-sm" style={{ color: "var(--text-secondary)" }}>
          Convert PDF and DOCX documents using LibreOffice headless layout preservation or opt-in AI structure reconstruction with token validation.
        </p>
      </div>

      <PdfDocxPanel />
    </div>
  );
}
