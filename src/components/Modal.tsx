import { useEffect, type ReactNode } from "react";
import { X } from "lucide-react";
import { api } from "../lib/api";

export function Modal({
  title,
  subtitle,
  onClose,
  children,
  footer,
  width = 520,
}: {
  title: string;
  subtitle?: string;
  onClose: () => void;
  children: ReactNode;
  footer?: ReactNode;
  width?: number;
}) {
  useEffect(() => {
    void api.setModalOpen(true);
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        event.stopImmediatePropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      void api.setModalOpen(false);
    };
  }, [onClose]);

  return (
    <div
      data-modal-open="true"
      className="modal-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <div className="modal-card" style={{ maxWidth: width }}>
        <div className="flex items-start justify-between gap-4 border-b border-white/[0.06] px-4 py-3">
          <div>
            <h2 className="text-[13.5px] font-semibold text-mist-100">{title}</h2>
            {subtitle && (
              <p className="mt-0.5 text-[11px] text-mist-500">{subtitle}</p>
            )}
          </div>
          <button type="button" className="icon-btn" onClick={onClose} title="Close">
            <X size={13} />
          </button>
        </div>
        <div className="px-4 py-3.5">{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-2 border-t border-white/[0.06] bg-black/20 px-4 py-2.5">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
