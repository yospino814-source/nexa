"use client";

import { useState } from "react";

import type { TableInfo } from "@/lib/api";

import { PvModal } from "./pv-modal";
import { tableNumber } from "./salon-panel";

const MAX_GUESTS = 30;

/** "Abrir mesa": cuántos comensales son. Se guarda en el nombre de la cuenta. */
export function OpenTableDialog({
  table,
  busy,
  onConfirm,
  onClose,
}: {
  /** null: cerrado. */
  table: TableInfo | null;
  busy: boolean;
  onConfirm: (guests: number) => void;
  onClose: () => void;
}) {
  return (
    <PvModal open={table !== null} title={table ? `Abrir mesa ${tableNumber(table.code)}` : "Abrir mesa"} onClose={onClose}>
      {table && <OpenForm key={table.id} table={table} busy={busy} onConfirm={onConfirm} onClose={onClose} />}
    </PvModal>
  );
}

function OpenForm({
  table,
  busy,
  onConfirm,
  onClose,
}: {
  table: TableInfo;
  busy: boolean;
  onConfirm: (guests: number) => void;
  onClose: () => void;
}) {
  const [guests, setGuests] = useState(Math.min(2, table.seats ?? 2));
  const over = table.seats != null && guests > table.seats;
  return (
    <>
      <div className="pvguests">
        <span>Comensales</span>
        <div className="pvstep">
          <button type="button" aria-label="Uno menos" onClick={() => setGuests((g) => Math.max(1, g - 1))}>−</button>
          <b aria-live="polite">{guests}</b>
          <button type="button" aria-label="Uno más" onClick={() => setGuests((g) => Math.min(MAX_GUESTS, g + 1))}>+</button>
        </div>
      </div>
      {table.seats != null && <p className="pvmuted">La mesa tiene {table.seats} puestos.</p>}
      {over && <p className="pvwarn">Son más personas que puestos. Puedes abrirla igual y juntar sillas.</p>}
      <div className="pvmfoot">
        <button type="button" onClick={onClose}>Cancelar</button>
        <button type="button" className="primary" disabled={busy} onClick={() => onConfirm(guests)}>
          {busy ? "Abriendo…" : "Abrir y tomar pedido"}
        </button>
      </div>
    </>
  );
}
