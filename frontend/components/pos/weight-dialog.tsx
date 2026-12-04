"use client";

import { useState } from "react";

import { formatCOP } from "@/lib/format";
import { formatKg, parseDecimal, roundKg } from "@/lib/weight";

import { PvModal } from "./pv-modal";

export type WeighTarget = {
  name: string;
  /** Precio por kilo sin impuesto. */
  pricePerKg: number;
  /** Fracción (0.19) o null si es exento. */
  taxRate: number | null;
  /** Kilos disponibles; null = sin control. */
  available: number | null;
  /** Al corregir una línea: el peso que ya tenía. */
  initialKg?: number;
};

type Mode = "PESO" | "VALOR";

const QUICK_KG = [0.25, 0.5, 1, 2];
const QUICK_VALUE = [1000, 2000, 5000, 10000];

/** Producto por kilo: el cajero digita lo que marca la báscula o la plata que pide el cliente. */
export function WeightDialog({
  target,
  onConfirm,
  onClose,
}: {
  /** null: cerrado. */
  target: WeighTarget | null;
  onConfirm: (kg: number) => void;
  onClose: () => void;
}) {
  return (
    <PvModal open={target !== null} title={target?.initialKg ? "Corregir peso" : "¿Cuánto pesa?"} onClose={onClose}>
      {target && <WeightForm key={target.name + (target.initialKg ?? "")} target={target} onConfirm={onConfirm} onClose={onClose} />}
    </PvModal>
  );
}

function WeightForm({
  target,
  onConfirm,
  onClose,
}: {
  target: WeighTarget;
  onConfirm: (kg: number) => void;
  onClose: () => void;
}) {
  const [mode, setMode] = useState<Mode>("PESO");
  const [raw, setRaw] = useState(target.initialKg ? String(target.initialKg).replace(".", ",") : "");

  // Lo que paga el cliente por kilo, con el impuesto incluido.
  const kgPrice = target.pricePerKg * (1 + (target.taxRate ?? 0));
  const n = parseDecimal(raw);
  const kg = !raw.trim() || !(n > 0) ? 0 : mode === "PESO" ? roundKg(n) : kgPrice > 0 ? roundKg(n / kgPrice, 4) : 0;
  // Lo que se va a cobrar de verdad. Por valor el peso va a 4 decimales (lo que guarda la base),
  // así que puede diferir en $1 o $2 de lo que pidió el cliente.
  const total = Math.round(kg * kgPrice);
  const overStock = target.available != null && kg > target.available;
  const valid = kg >= 0.001 && !overStock;

  function switchMode(next: Mode) {
    if (next === mode) return;
    setMode(next);
    setRaw("");
  }

  function confirm() {
    if (!valid) return;
    onConfirm(kg);
    onClose();
  }

  return (
    <>
      <p className="pvmuted">
        <b style={{ color: "#171a25" }}>{target.name}</b> · {formatCOP(kgPrice)}/kg
        {target.taxRate ? " con impuesto" : ""}
        {target.available != null && ` · quedan ${formatKg(target.available)}`}
      </p>

      <div className="pvseg" style={{ gridTemplateColumns: "repeat(2,minmax(0,1fr))" }} role="tablist">
        <button type="button" className={mode === "PESO" ? "on" : ""} onClick={() => switchMode("PESO")}>
          Por peso
        </button>
        <button type="button" className={mode === "VALOR" ? "on" : ""} onClick={() => switchMode("VALOR")}>
          Por valor
        </button>
      </div>

      <label className="pvfield">
        <span>{mode === "PESO" ? "Peso que marca la báscula (kg)" : "Valor que pide el cliente ($)"}</span>
        <input
          autoFocus
          inputMode="decimal"
          value={raw}
          onChange={(e) => setRaw(e.target.value.replace(/[^\d.,]/g, ""))}
          onKeyDown={(e) => {
            if (e.key !== "Enter") return;
            e.preventDefault(); // Si no, el mismo Enter "toca" la tarjeta del producto al cerrar.
            confirm();
          }}
          placeholder={mode === "PESO" ? "Ej.: 0,750" : "Ej.: 2000"}
          aria-label={mode === "PESO" ? "Peso en kilos" : "Valor en pesos"}
          style={{ fontSize: 22, height: 54, fontWeight: 600 }}
        />
      </label>

      <div className="pvquick">
        {mode === "PESO"
          ? QUICK_KG.map((q) => (
              <button key={q} type="button" onClick={() => setRaw(String(q).replace(".", ","))}>
                {q === 0.25 ? "¼ kg" : q === 0.5 ? "½ kg" : `${q} kg`}
              </button>
            ))
          : QUICK_VALUE.map((q) => (
              <button key={q} type="button" onClick={() => setRaw(String(q))}>
                {formatCOP(q)}
              </button>
            ))}
      </div>

      <div className="pvweighres" aria-live="polite">
        {kg > 0 ? (
          <>
            <span>
              {formatKg(kg)} × {formatCOP(kgPrice)}
            </span>
            <b>{formatCOP(total)}</b>
          </>
        ) : (
          <span>{mode === "PESO" ? "Digitá el peso para ver el valor." : "Digitá el valor para calcular el peso."}</span>
        )}
      </div>
      {overStock && <p className="pvwarn">Solo quedan {formatKg(target.available ?? 0)} en inventario.</p>}

      <div className="pvmfoot">
        <button type="button" onClick={onClose}>
          Cancelar
        </button>
        <button type="button" className="primary" disabled={!valid} onClick={confirm}>
          {target.initialKg ? "Guardar peso" : "Agregar"}
        </button>
      </div>
    </>
  );
}
