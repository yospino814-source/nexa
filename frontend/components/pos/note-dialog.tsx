"use client";

import { useState } from "react";

import type { BusinessType } from "@/lib/api";
import { useSession } from "@/lib/stores/session";

import { PvModal } from "./pv-modal";

/** Largo máximo de una observación (el backend valida lo mismo). */
export const NOTE_MAX = 140;

/** Observaciones rápidas por tipo de negocio (las del diseño). */
const QUICK_NOTES: Record<BusinessType, string[]> = {
  RESTAURANTE: [
    "Sin cebolla",
    "Sin sal",
    "Término medio",
    "Tres cuartos",
    "Bien asado",
    "Salsa aparte",
    "Sin hielo",
    "Para llevar",
  ],
  LICORERA: ["Con hielo", "Bien fría", "Con limón", "Vasos adicionales", "Para llevar"],
  TIENDA: ["Empacar aparte", "Bolsa adicional"],
  BODEGA: ["Empacar aparte", "Bolsa adicional"],
  OTRO: ["Empacar aparte", "Para llevar"],
};

/** Observación de un producto del pedido: se imprime en la comanda. */
export function NoteDialog({
  productName,
  initial,
  onSave,
  onClose,
}: {
  /** null: cerrado. */
  productName: string | null;
  initial: string;
  onSave: (note: string) => void;
  onClose: () => void;
}) {
  const open = productName !== null;
  return (
    <PvModal open={open} title="Observación" onClose={onClose}>
      {open && (
        <NoteForm
          key={productName + initial}
          productName={productName}
          initial={initial}
          onSave={onSave}
          onClose={onClose}
        />
      )}
    </PvModal>
  );
}

function NoteForm({
  productName,
  initial,
  onSave,
  onClose,
}: {
  productName: string;
  initial: string;
  onSave: (note: string) => void;
  onClose: () => void;
}) {
  const businessType = useSession((s) => s.businessType);
  const [text, setText] = useState(initial);

  function addChip(chip: string) {
    setText((t) => {
      const parts = t
        .split(",")
        .map((p) => p.trim())
        .filter(Boolean);
      if (parts.includes(chip)) return t;
      return [...parts, chip].join(", ").slice(0, NOTE_MAX);
    });
  }

  return (
    <>
      <p className="pvmuted">
        <b style={{ color: "#171a25" }}>{productName}</b> · se imprime en la comanda.
      </p>
      <div className="pvquick">
        {QUICK_NOTES[businessType].map((n) => (
          <button key={n} type="button" onClick={() => addChip(n)}>
            {n}
          </button>
        ))}
      </div>
      <label className="pvfield">
        <span>Observación del producto</span>
        <textarea
          autoFocus
          rows={3}
          maxLength={NOTE_MAX}
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Escribí o tocá una opción"
        />
      </label>
      <div className="pvmfoot">
        <button type="button" onClick={onClose}>
          Cancelar
        </button>
        <button
          type="button"
          className="primary"
          onClick={() => {
            onSave(text.trim());
            onClose();
          }}
        >
          Guardar observación
        </button>
      </div>
    </>
  );
}
