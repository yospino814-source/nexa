"use client";

import { useEffect, useRef, type ReactNode } from "react";

/** Diálogo del diseño definitivo (`dialog.pvmodal`): título, cuerpo y pie. */
export function PvModal({
  open,
  title,
  onClose,
  children,
  footer,
}: {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
  /** Sin pie: el cuerpo trae sus propios botones. */
  footer?: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) {
      d.showModal();
      // showModal enfoca la ×; el cajero tiene que poder digitar de una en el primer campo.
      d.querySelector<HTMLElement>(".pvmbody input, .pvmbody textarea")?.focus();
    }
    if (!open && d.open) d.close();
  }, [open]);

  return (
    <dialog
      ref={ref}
      className="pvmodal"
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClick={(e) => {
        // Clic en el fondo: cierra.
        if (e.target === e.currentTarget) onClose();
      }}
    >
      {open && (
        <>
          <div className="opshead">
            <h2>{title}</h2>
            <button type="button" aria-label="Cerrar" onClick={onClose}>
              ×
            </button>
          </div>
          <div className="pvmbody">{children}</div>
          {footer && <div className="pvmfoot">{footer}</div>}
        </>
      )}
    </dialog>
  );
}
