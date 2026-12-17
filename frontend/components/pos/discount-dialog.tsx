"use client";

import { useState } from "react";

import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { useCart, type CartLine } from "@/lib/stores/cart";
import { useSession } from "@/lib/stores/session";

/** F1.14 (F6): descuento manual en porcentaje para la línea seleccionada. */
export function DiscountDialog({
  line,
  general = false,
  maxPct,
  onClose,
}: {
  line: CartLine | null;
  general?: boolean;
  /** Ajuste `pos.max_discount_pct` de la sucursal. */
  maxPct: number;
  onClose: () => void;
}) {
  return (
    <Dialog open={line !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="rounded-3xl p-6 sm:max-w-sm">
        {line && <DiscountForm general={general} key={line.key} line={line} maxPct={maxPct} onClose={onClose} />}
      </DialogContent>
    </Dialog>
  );
}

function DiscountForm({ line, general, maxPct, onClose }: { general: boolean; line: CartLine; maxPct: number; onClose: () => void }) {
  const canDiscount = useSession((s) => s.can("pos:discount"));
  const setDiscount = useCart((s) => s.setDiscount);
  const pendingOwnerPin = useCart((s) => s.pendingOwnerPin);
  const setPendingOwnerPin = useCart((s) => s.setPendingOwnerPin);

  const [pct, setPct] = useState<number>(general ? 0 : line.discountPct ?? 0);
  const [ownerPin, setOwnerPin] = useState<string>(pendingOwnerPin ?? "");
  const validPct = pct >= 0 && pct <= maxPct;
  const needsPin = !canDiscount && pct > 0;
  const validPin = !needsPin || /^[0-9]{4,6}$/.test(ownerPin.trim());
  const valid = validPct && validPin;

  return (
    <form
      className="space-y-5"
      onSubmit={(e) => {
        e.preventDefault();
        if (!valid) return;
        if (needsPin) {
          setPendingOwnerPin(ownerPin.trim());
        }
        const discountPct = pct > 0 ? pct : null;
        if (general) {
          useCart.setState(state => ({
            lines: state.lines.map(item => item.productId === null ? item : { ...item, discountPct }),
          }));
        } else setDiscount(line.key, discountPct);
        onClose();
      }}
    >
      <div>
        {!canDiscount && (
          <p className="text-xs font-semibold uppercase tracking-wide text-indigo-600">
            Autorización del dueño
          </p>
        )}
        <DialogTitle className="text-xl font-bold">{general ? "Descuento general" : "Descuento"}</DialogTitle>
        <p className="mt-1 text-sm text-slate-500">
          {general ? "Productos actuales" : line.name} · máximo {maxPct} %
        </p>
        {general && <p className="mt-2 text-sm">Reemplaza los descuentos manuales de los productos actuales. No incluye cargos adicionales ni domicilio. Usa 0 para quitar los descuentos.</p>}
        {!canDiscount && (
          <p className="mt-2 text-xs text-slate-600">
            Pídele al dueño que digite su PIN para aplicar este descuento.
          </p>
        )}
      </div>
      <label className="flex items-center gap-2 rounded-2xl border border-slate-200 px-4">
        <input
          type="number"
          min={0}
          max={maxPct}
          step="any"
          autoFocus
          value={pct}
          onChange={(e) => setPct(Number(e.target.value) || 0)}
          className="h-12 w-full bg-transparent text-lg font-semibold tabular-nums outline-none"
        />
        <span className="text-slate-400">%</span>
      </label>
      {needsPin && (
        <div className="space-y-1.5">
          <label className="text-xs font-semibold text-slate-700">PIN del dueño</label>
          <input
            type="password"
            inputMode="numeric"
            maxLength={6}
            value={ownerPin}
            onChange={(e) => setOwnerPin(e.target.value.replace(/\D/g, "").slice(0, 6))}
            placeholder="4 a 6 números"
            className="h-11 w-full rounded-2xl border border-slate-200 px-4 text-base font-semibold tracking-widest outline-none focus:border-indigo-600"
          />
          {!validPin && ownerPin.length > 0 && (
            <p className="text-xs text-rose-600">El PIN tiene entre 4 y 6 números.</p>
          )}
        </div>
      )}
      {!validPct && <p className="text-xs text-rose-600">El descuento supera el máximo permitido.</p>}
      <div className="flex justify-end gap-2">
        <button
          type="button"
          onClick={onClose}
          className="rounded-full border border-slate-200 px-4 py-2 text-sm font-medium hover:bg-slate-50"
        >
          Cancelar
        </button>
        <button
          type="submit"
          disabled={!valid}
          className="rounded-full bg-brand px-5 py-2 text-sm font-semibold text-white disabled:opacity-40"
        >
          Aplicar
        </button>
      </div>
    </form>
  );
}
