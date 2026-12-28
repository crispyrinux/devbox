import { useEffect, useRef, type ReactNode } from "react";
import { BracketTag } from "./BlueprintFrame";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: string;
  index?: string;
  specTag?: string;
  children: ReactNode;
  footer?: ReactNode;
}

export function Modal({
  open,
  onClose,
  title,
  index = "DLG",
  specTag,
  children,
  footer,
}: ModalProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const openerRef = useRef<HTMLElement | null>(null);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (open) {
      openerRef.current = document.activeElement as HTMLElement | null;
      if (!dialog.open) {
        dialog.showModal();
      }
    } else if (dialog.open) {
      dialog.close();
      openerRef.current?.focus();
    }
  }, [open]);

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="bp-modal-title"
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        if (e.target === dialogRef.current) {
          onClose();
        }
      }}
      className="bp-dialog m-auto w-[min(92vw,36rem)] max-w-full p-0"
      style={{
        backgroundColor: "var(--surface-card)",
        color: "var(--ink-primary)",
        border: "2px solid var(--border-strong)",
        borderRadius: "var(--radius-surface)",
        boxShadow: "var(--shadow-modal)",
      }}
    >
      <header
        className="flex items-center justify-between gap-3 border-b px-4 py-3"
        style={{
          borderColor: "var(--border-default)",
          backgroundColor: "var(--surface-elevated)",
        }}
      >
        <div className="flex min-w-0 flex-wrap items-baseline gap-2.5">
          <span
            className="font-mono text-xs font-bold tracking-[0.06em]"
            style={{ color: "var(--accent-primary)" }}
          >
            {index}
          </span>
          <h3
            id="bp-modal-title"
            className="text-sm font-bold tracking-[-0.01em] uppercase"
            style={{ color: "var(--ink-primary)" }}
          >
            {title}
          </h3>
          {specTag && <BracketTag tone="muted">{specTag}</BracketTag>}
        </div>

        <button
          type="button"
          onClick={onClose}
          className="wb-btn-secondary min-h-[44px] px-3 py-1 font-mono text-xs font-semibold tracking-[0.05em] uppercase"
          aria-label="Close specification dialog"
        >
          [ESC / CLOSE]
        </button>
      </header>

      <div className="p-4 sm:p-5">{children}</div>

      {footer && (
        <footer
          className="flex flex-wrap items-center justify-end gap-2 border-t px-4 py-3"
          style={{
            borderColor: "var(--border-subtle)",
            backgroundColor: "var(--surface-muted)",
          }}
        >
          {footer}
        </footer>
      )}
    </dialog>
  );
}
