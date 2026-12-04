"use client";

import { useState } from "react";

import { NxDialog } from "@/components/nexa/nx";
import { api, friendlyError, type AdjustmentReasonCode, type StockLevel } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatQty } from "@/lib/format";

export type StockMode = "CONTEO" | "DELTA" | "ENTRADA" | "MINIMO";

const MODES: { id: StockMode; label: string }[] = [
  { id: "CONTEO", label: "Conteo físico" },
  { id: "DELTA", label: "Sumar o restar" },
  { id: "ENTRADA", label: "Entrada de mercancía" },
  { id: "MINIMO", label: "Punto de reorden" },
];

type ReasonOption = {
  code: AdjustmentReasonCode;
  label: string;
};

const REASONS: Record<Exclude<StockMode, "MINIMO">, ReasonOption[]> = {
  CONTEO: [
    { code: "CONTEO", label: "Conteo de inventario" },
    { code: "CORRECCION", label: "Corrección" },
  ],
  DELTA: [
    { code: "DANO", label: "Daño / avería" },
    { code: "PERDIDA", label: "Pérdida / merma" },
    { code: "ROBO", label: "Robo / faltante" },
    { code: "VENCIMIENTO", label: "Vencimiento" },
    { code: "CORRECCION", label: "Corrección" },
    { code: "CARGA_INICIAL", label: "Carga inicial" },
  ],
  ENTRADA: [
    { code: "CORRECCION", label: "Producción propia / reposición" },
    { code: "CARGA_INICIAL", label: "Carga inicial" },
  ],
};

/** Ajuste de existencias de un producto, con motivo para el kardex. */
export function StockDialog({
  item,
  initialMode,
  branchId,
  onClose,
  onSaved,
}: {
  item: StockLevel | null;
  initialMode: StockMode;
  branchId: string;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const [mode, setMode] = useState<StockMode>(initialMode);
  const [value, setValue] = useState("");
  const [reasonCode, setReasonCode] = useState<AdjustmentReasonCode | "">("");
  const [reasonLabel, setReasonLabel] = useState("");
  const [selectedLotId, setSelectedLotId] = useState("");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const { data: expiringLots = [] } = useApi(
    () => (item?.track_lots ? api.inventory.expiring(branchId, 365) : Promise.resolve([])),
    `stock-dlg-lots-${item?.product_id}-${branchId}`,
  );
  const productLots = (expiringLots ?? []).filter((l) => l.product_id === item?.product_id);

  // Reinicio al abrir con otro producto o modo.
  const openKey = item ? `${item.product_id}:${initialMode}` : null;
  const [lastKey, setLastKey] = useState(openKey);
  if (openKey !== lastKey) {
    setLastKey(openKey);
    setMode(initialMode);
    setValue(initialMode === "MINIMO" && item ? formatQty(item.min_qty).replace(/\./g, "") : "");
    setReasonCode("");
    setReasonLabel("");
    setSelectedLotId("");
    setNotes("");
    setError(null);
  }

  if (!item) return null;

  const current = Number(item.on_hand);
  const n = Number(value.replace(",", "."));
  const valid = value.trim() !== "" && Number.isFinite(n);
  const next =
    mode === "CONTEO" ? n : mode === "DELTA" ? current + n : mode === "ENTRADA" ? current + n : current;
  const delta = next - current;
  const cause = [reasonLabel, notes.trim()].filter(Boolean).join(" — ");
  const lotValid = !item.track_lots || mode === "MINIMO" || !!selectedLotId;
  const canSave =
    valid &&
    !busy &&
    lotValid &&
    (mode === "MINIMO"
      ? n >= 0
      : !!reasonCode &&
        (mode === "CONTEO" ? n >= 0 && delta !== 0 : mode === "DELTA" ? n !== 0 && next >= Number(item.reserved) : n > 0));

  async function save() {
    if (!item) return;
    setBusy(true);
    setError(null);
    try {
      if (mode === "CONTEO") await api.inventory.count(branchId, item.product_id, String(n), cause);
      if (mode === "DELTA") {
        const adj = await api.inventory.adjust({
          branch_id: branchId,
          product_id: item.product_id,
          qty_delta: String(n),
          reason_code: (reasonCode as AdjustmentReasonCode) || (n > 0 ? "CORRECCION" : "PERDIDA"),
          notes: cause,
          lot_id: selectedLotId || null,
        });
        if (adj.status === "PENDIENTE") {
          onSaved(`Ajuste de ${item.name} registrado como PENDIENTE por superar el umbral de aprobación.`);
          onClose();
          return;
        }
      }
      if (mode === "ENTRADA") await api.inventory.replenish(branchId, item.product_id, String(n), cause);
      if (mode === "MINIMO") await api.inventory.setMinQty(branchId, item.product_id, String(n));
      onSaved(
        mode === "MINIMO"
          ? `Punto de reorden de ${item.name}: ${formatQty(n)}`
          : `${item.name}: ${formatQty(current)} → ${formatQty(next)}`,
      );
      onClose();
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <NxDialog
      open
      title="Ajustar inventario"
      onClose={onClose}
      onSubmit={() => {
        if (canSave) void save();
      }}
      busy={busy}
      submitDisabled={!canSave}
      submitLabel={mode === "MINIMO" ? "Guardar punto de reorden" : "Confirmar y registrar"}
    >
      <p>Todo cambio queda en el kardex con su motivo.</p>
      <div className="mxsummary">
        <span>
          <b>{item.name}</b>
          <small>{item.sku ?? "Sin SKU"}</small>
        </span>
        <span className="mxbadge">En sistema: {formatQty(item.on_hand)}</span>
      </div>

      <div className="mxchips" role="group" aria-label="Tipo de ajuste">
        {MODES.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            className={mode === id ? "on" : undefined}
            aria-pressed={mode === id}
            onClick={() => {
              setMode(id);
              setValue(id === "MINIMO" ? formatQty(item.min_qty).replace(/\./g, "") : "");
              setReasonCode("");
              setReasonLabel("");
            }}
          >
            {label}
          </button>
        ))}
      </div>

      <label>
        {mode === "CONTEO" && "Unidades contadas en estante"}
        {mode === "DELTA" && "Unidades a sumar (usá − para restar)"}
        {mode === "ENTRADA" && "Unidades que entran"}
        {mode === "MINIMO" && "Avisar cuando queden (unidades)"}
        <input
          name="qty"
          autoFocus
          inputMode="decimal"
          value={value}
          onChange={(e) => setValue(e.target.value.replace(/[^\d,.-]/g, ""))}
          placeholder={mode === "DELTA" ? "-3" : "0"}
          className="mxbigqty"
        />
      </label>

      {mode !== "MINIMO" && valid && (
        <div className="mxsummary">
          <span>
            Actual: <b>{formatQty(current)}</b> → Nuevo: <b>{formatQty(next)}</b>
          </span>
          <span className={delta < 0 ? "mxbadge bad" : delta > 0 ? "mxbadge ok" : "mxbadge"}>
            {delta === 0
              ? "Sin diferencia: no se registra movimiento"
              : `Kardex: ${delta > 0 ? "+" : ""}${formatQty(delta)} (${mode === "ENTRADA" ? "reposición" : delta > 0 ? "ajuste de entrada" : "ajuste de salida"})`}
          </span>
        </div>
      )}

      {mode !== "MINIMO" && (
        <>
          <p>
            <b>Motivo</b> (obligatorio)
          </p>
          <div className="mxchips" role="group" aria-label="Motivo">
            {REASONS[mode].map((r) => (
              <button
                key={r.code}
                type="button"
                className={reasonCode === r.code ? "on" : undefined}
                aria-pressed={reasonCode === r.code}
                onClick={() => {
                  setReasonCode(r.code);
                  setReasonLabel(r.label);
                }}
              >
                {r.label}
              </button>
            ))}
          </div>

          {item.track_lots &&
            (productLots.length > 0 ? (
              <label>
                Lote del producto (obligatorio)
                <select name="lot" value={selectedLotId} onChange={(e) => setSelectedLotId(e.target.value)}>
                  <option value="">Elegí un lote…</option>
                  {productLots.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.code} (vence: {l.expires_at} · disp.: {formatQty(l.qty)})
                    </option>
                  ))}
                </select>
              </label>
            ) : (
              <p className="mxflash warn">No hay lotes activos de este producto en la bodega.</p>
            ))}

          <label>
            Notas (opcional)
            <textarea
              rows={2}
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="Factura, proveedor, qué pasó…"
            />
          </label>
        </>
      )}

      {error && <p className="mxerror">{error}</p>}
    </NxDialog>
  );
}
