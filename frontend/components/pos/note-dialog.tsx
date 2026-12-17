"use client";

import { useEffect, useState } from "react";

import { api, type BusinessType } from "@/lib/api";
import { useSession } from "@/lib/stores/session";

import { PvModal } from "./pv-modal";

/** Largo máximo de una observación (el backend valida lo mismo). */
export const NOTE_MAX = 140;

/** Observaciones rápidas por tipo de negocio (las del diseño). */
const QUICK_NOTES: Record<BusinessType, string[]> = {
  RESTAURANTE: ["Para llevar"],
  LICORERA: ["Con hielo", "Bien fría", "Con limón", "Vasos adicionales", "Para llevar"],
  TIENDA: ["Empacar aparte", "Bolsa adicional"],
  BODEGA: ["Empacar aparte", "Bolsa adicional"],
  OTRO: ["Empacar aparte", "Para llevar"],
};

/** Observación de un producto del pedido: se imprime en la comanda. */
export function NoteDialog({
  productId,
  quantity,
  unit,
  productName,
  initial,
  onSave,
  onClose,
}: {
  /** null: cerrado. */
  productName: string | null;
  productId: string | null;
  quantity: number;
  unit?: string | null;
  initial: string;
  onSave: (note: string) => void;
  onClose: () => void;
}) {
  const open = productName !== null;
  return (
    <PvModal open={open} title="Observación" onClose={onClose}>
      {open && (
        <NoteForm
          key={productId ?? productName}
          productId={productId}
          quantity={unit === "KG" ? 1 : quantity}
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
  productId,
  quantity,
  productName,
  initial,
  onSave,
  onClose,
}: {
  productName: string;
  productId: string | null;
  quantity: number;
  initial: string;
  onSave: (note: string) => void;
  onClose: () => void;
}) {
  const businessType = useSession((s) => s.businessType);
  const [text, setText] = useState(initial);
  const [ingredients, setIngredients] = useState<string[] | null>(null);
  const [failed, setFailed] = useState(false);
  const showRecipe = businessType === "RESTAURANTE" && !!productId;
  useEffect(() => {
    if (!showRecipe) return;
    let current = true;
    api.catalog.ingredients(productId).then(
      (names) => { if (current) setIngredients(names); },
      () => { if (current) setFailed(true); },
    );
    return () => { current = false; };
  }, [productId, showRecipe]);

  function option(chip: string) {
    const matches = (part: string) => part.trim().toLowerCase() === chip.toLowerCase();
    const parts = text.split(",");
    const active = parts.some(matches);
    const next = active
      ? parts.filter(p => !matches(p)).join(",").trim()
      : [text.trim(), chip].filter(Boolean).join(", ");
    const full = next.length > NOTE_MAX;
    return (
      <button key={chip} type="button" aria-pressed={active} disabled={full}
        title={full ? "Falta espacio en la observación" : undefined}
        onClick={() => setText(next)}>
        {active && "✓ "}{chip}
      </button>
    );
  }

  return (
    <>
      <p className="pvmuted">
        <b style={{ color: "#171a25" }}>{productName}</b> · se imprime en la comanda.
      </p>
      {quantity > 1 && <p className="pvmuted">Se aplica a las {quantity} unidades de esta línea.</p>}
      {showRecipe && (failed ? (
        <p role="status">No se pudo consultar la receta. Escribe la indicación abajo.</p>
      ) : ingredients === null ? (
        <p role="status">Consultando ingredientes…</p>
      ) : ingredients.length ? (
        <fieldset className="space-y-2">
          <legend className="font-semibold">¿Qué ingredientes quieres quitar?</legend>
          <div className="pvquick">{ingredients.map(name => option("Sin " + name))}</div>
        </fieldset>
      ) : <p className="pvmuted">Este producto no tiene ingredientes registrados.</p>)}
      <div className="pvquick">{QUICK_NOTES[businessType].map(option)}</div>
      <label className="pvfield">
        <span>Observación del producto · {text.length}/{NOTE_MAX}</span>
        <textarea
          autoFocus
          rows={3}
          maxLength={NOTE_MAX}
          value={text}
          onChange={(e) => setText(e.target.value)}
          placeholder="Escribe o toca una opción"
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
