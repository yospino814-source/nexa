"use client";

import { useEffect, useRef, type FormEvent, type ReactNode } from "react";

import { useSession } from "@/lib/stores/session";
import { BUSINESS_LABEL } from "@/lib/design-nav";

/** Íconos de las pantallas de operación (trazos del prototipo, `pvIco`). */
const ICONS = {
  search: (
    <>
      <circle cx="11" cy="11" r="7" />
      <path d="m20 20-3.5-3.5" />
    </>
  ),
  items: (
    <>
      <path d="M9 6h12M9 12h12M9 18h12" />
      <path d="M4 6h.01M4 12h.01M4 18h.01" />
    </>
  ),
  receipt: (
    <>
      <path d="M6 2h12v20l-3-2-3 2-3-2-3 2z" />
      <path d="M9 7h6M9 11h6M9 15h4" />
    </>
  ),
  user: (
    <>
      <circle cx="12" cy="8" r="4" />
      <path d="M4 21c1.5-4 4.5-6 8-6s6.5 2 8 6" />
    </>
  ),
  table: (
    <>
      <rect x="3" y="7" width="18" height="4" rx="1" />
      <path d="M6 11v9M18 11v9" />
    </>
  ),
  plus: <path d="M12 5v14M5 12h14" />,
  minus: <path d="M5 12h14" />,
  trash: <path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" />,
  pencil: (
    <>
      <path d="M4 20h4L19 9l-4-4L4 16z" />
      <path d="m13 7 4 4" />
    </>
  ),
  close: <path d="M6 6l12 12M18 6 6 18" />,
  bag: (
    <>
      <path d="M5 8h14l-1 13H6z" />
      <path d="M9 8V6a3 3 0 0 1 6 0v2" />
    </>
  ),
  cash: (
    <>
      <rect x="2" y="6" width="20" height="12" rx="2" />
      <circle cx="12" cy="12" r="2.5" />
    </>
  ),
  chef: (
    <>
      <path d="M6 13a4 4 0 1 1 2-7.5A4 4 0 0 1 16 5.5 4 4 0 1 1 18 13v6H6z" />
      <path d="M6 17h12" />
    </>
  ),
  truck: (
    <>
      <path d="M3 6h11v9H3zM14 9h4l3 3v3h-7" />
      <circle cx="7" cy="17" r="2" />
      <circle cx="17" cy="17" r="2" />
    </>
  ),
  box: (
    <>
      <path d="M21 8 12 3 3 8v8l9 5 9-5z" />
      <path d="M3 8l9 5 9-5M12 13v8" />
    </>
  ),
  alert: (
    <>
      <path d="M12 3 2 21h20z" />
      <path d="M12 10v5M12 18h.01" />
    </>
  ),
  eye: (
    <>
      <path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
} as const;

export type NxIconName = keyof typeof ICONS;

export function NxIcon({ name, size = 18 }: { name: NxIconName; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {ICONS[name]}
    </svg>
  );
}

/**
 * Página de operación del diseño: miga de pan «Sede / Tipo de negocio»,
 * título, descripción y acciones a la derecha (`mxTitle` + `nxShell`).
 */
export function NxPage({
  title,
  subtitle,
  actions,
  children,
  kind = "nx",
}: {
  /** Clase de la envoltura: `nx` (pantallas de gestión) o `pv` (punto de venta). */
  kind?: "nx" | "pv";
  title: string;
  subtitle?: React.ReactNode;
  actions?: React.ReactNode;
  children: React.ReactNode;
}) {
  const { branches, branchId, businessType } = useSession();
  const branch = branches.find((b) => b.id === branchId) ?? branches[0];
  return (
    <div className="nxpage">
      <div className={kind}>
        <div className="mxhead">
          <div>
            <div className="rcrumb">
              {branch?.name} / {BUSINESS_LABEL[businessType]}
            </div>
            <h1>{title}</h1>
            {subtitle && <p>{subtitle}</p>}
          </div>
          {actions && <div className="mxactions">{actions}</div>}
        </div>
        {children}
      </div>
    </div>
  );
}

export function NxEmpty({
  icon,
  title,
  text,
  action,
}: {
  icon: NxIconName;
  title: string;
  text: string;
  action?: React.ReactNode;
}) {
  return (
    <div className="nxempty">
      <NxIcon name={icon} size={28} />
      <b>{title}</b>
      <span>{text}</span>
      {action}
    </div>
  );
}

/** Panel del diseño (`section.mxpanel`) con título opcional y acciones. */
export function NxPanel({
  title,
  actions,
  children,
  className,
}: {
  title?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
}) {
  return (
    <section className={className ? `mxpanel ${className}` : "mxpanel"}>
      {title && !actions && <h2>{title}</h2>}
      {title && actions && (
        <div className="mxhead" style={{ marginBottom: 0 }}>
          <h2>{title}</h2>
          <div className="mxactions">{actions}</div>
        </div>
      )}
      {children}
    </section>
  );
}

/**
 * Tabla del diseño (`.mxtable`). `empty` se muestra como fila `.mxempty`
 * cuando no hay filas.
 */
export function NxTable({
  head,
  children,
  empty,
  isEmpty,
  cols,
}: {
  /** Celdas `<th>`; si van en un fragmento, pasá `cols`. */
  head: ReactNode;
  cols?: number;
  children?: ReactNode;
  empty?: ReactNode;
  isEmpty?: boolean;
}) {
  const span = cols ?? (Array.isArray(head) ? head.length : 1);
  return (
    <div className="mxtable">
      <table>
        <thead>
          <tr>{head}</tr>
        </thead>
        <tbody>
          {isEmpty ? (
            <tr>
              <td colSpan={span} className="mxempty">
                {empty}
              </td>
            </tr>
          ) : (
            children
          )}
        </tbody>
      </table>
    </div>
  );
}

/** Pestañas del diseño (`.rtabs`). */
export function NxTabs<T extends string>({
  tabs,
  value,
  onChange,
}: {
  tabs: readonly { id: T; label: ReactNode }[];
  value: T;
  onChange: (id: T) => void;
}) {
  return (
    <div className="rtabs" role="tablist">
      {tabs.map((t) => (
        <button
          key={t.id}
          type="button"
          role="tab"
          aria-selected={value === t.id}
          className={value === t.id ? "on" : undefined}
          onClick={() => onChange(t.id)}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}

/**
 * Diálogo de formulario del prototipo (`<dialog id="edit">` con
 * `form.mxform`): título con ×, campos en dos columnas y pie fijo con
 * Cancelar / Guardar. Si `onSubmit` falta, el cuerpo va sin formulario y
 * trae sus propios botones.
 */
export function NxDialog({
  open,
  title,
  onClose,
  onSubmit,
  children,
  submitLabel = "Guardar",
  cancelLabel = "Cancelar",
  busy = false,
  submitDisabled = false,
  wide = false,
  footer,
}: {
  open: boolean;
  title: string;
  onClose: () => void;
  onSubmit?: (e: FormEvent<HTMLFormElement>) => void;
  children: ReactNode;
  submitLabel?: string;
  cancelLabel?: string;
  busy?: boolean;
  submitDisabled?: boolean;
  /** 680 px en vez de 420 px, para formularios largos. */
  wide?: boolean;
  /** Reemplaza los botones Cancelar / Guardar. */
  footer?: ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);

  const actions = footer ?? (
    <>
      <button type="button" onClick={onClose} disabled={busy}>
        {cancelLabel}
      </button>
      <button className="primary" type="submit" disabled={busy || submitDisabled}>
        {busy ? "Guardando…" : submitLabel}
      </button>
    </>
  );

  return (
    <dialog
      ref={ref}
      className={wide ? "nxdialog wide" : "nxdialog"}
      aria-label={title}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) onClose();
      }}
      onClick={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      {open && (
        <>
          <div className="opshead">
            <h2>{title}</h2>
            <button type="button" aria-label="Cerrar" onClick={onClose} disabled={busy}>
              ×
            </button>
          </div>
          {onSubmit ? (
            <form
              className="mxform"
              onSubmit={(e) => {
                e.preventDefault();
                onSubmit(e);
              }}
            >
              {children}
              <div className="mxactions">{actions}</div>
            </form>
          ) : (
            <div className="mxform">
              {children}
              {footer && <div className="mxactions">{footer}</div>}
            </div>
          )}
        </>
      )}
    </dialog>
  );
}
