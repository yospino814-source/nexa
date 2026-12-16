"use client";

import { useMemo, useState } from "react";

import { NxDialog, NxPage, NxPanel, NxTable, NxTabs } from "@/components/nexa/nx";
import {
  api,
  friendlyError,
  type AdjustmentReasonCode,
  type InventoryAdjustment,
  type StockLevel,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP, formatDateTime, formatQty } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

type StatusTab = "TODOS" | "PENDIENTE" | "APLICADO" | "RECHAZADO";

const REASON_LABELS: Record<string, string> = {
  DANO: "Daño / avería",
  PERDIDA: "Pérdida / merma",
  ROBO: "Robo / faltante",
  VENCIMIENTO: "Vencimiento",
  CONTEO: "Conteo físico",
  CORRECCION: "Corrección",
  CARGA_INICIAL: "Carga inicial",
};

const STATUS: Record<InventoryAdjustment["status"], { label: string; tone: string }> = {
  PENDIENTE: { label: "Pendiente", tone: "mxbadge warn" },
  APLICADO: { label: "Aplicado", tone: "mxbadge ok" },
  RECHAZADO: { label: "Rechazado", tone: "mxbadge bad" },
};

/** Tipos del diálogo «Registrar movimiento» del diseño. */
type MoveType = "ENTRADA" | "SALIDA" | "CONTEO" | "PERDIDA";

const MOVE_TYPES: { id: MoveType; label: string }[] = [
  { id: "ENTRADA", label: "Entrada" },
  { id: "SALIDA", label: "Salida" },
  { id: "CONTEO", label: "Conteo físico" },
  { id: "PERDIDA", label: "Pérdida" },
];

const MOVE_REASONS: Record<MoveType, { code: AdjustmentReasonCode; label: string }[]> = {
  ENTRADA: [
    { code: "CORRECCION", label: "Sobrante / corrección" },
    { code: "CARGA_INICIAL", label: "Carga inicial" },
  ],
  SALIDA: [
    { code: "DANO", label: "Daño / avería" },
    { code: "VENCIMIENTO", label: "Vencimiento" },
    { code: "CORRECCION", label: "Corrección" },
  ],
  CONTEO: [
    { code: "CONTEO", label: "Conteo de inventario" },
    { code: "CORRECCION", label: "Corrección" },
  ],
  PERDIDA: [
    { code: "PERDIDA", label: "Pérdida / merma" },
    { code: "ROBO", label: "Robo / faltante" },
    { code: "DANO", label: "Daño / avería" },
    { code: "VENCIMIENTO", label: "Vencimiento" },
  ],
};

/** Tipo que se muestra en la tabla, con el mismo vocabulario del diálogo. */
function kindOf(a: InventoryAdjustment): string {
  if (a.reason_code === "CONTEO") return "Conteo físico";
  if (Number(a.qty_delta) > 0) return "Entrada";
  if (a.reason_code === "PERDIDA" || a.reason_code === "ROBO") return "Pérdida";
  return "Salida";
}

export function AdjustmentsScreen() {
  const currentBranch = useCurrentBranch();
  const branchId = currentBranch?.id;

  const [activeTab, setActiveTab] = useState<StatusTab>("TODOS");
  const [searchTerm, setSearchTerm] = useState("");
  const [selectedForApprove, setSelectedForApprove] = useState<InventoryAdjustment | null>(null);
  const [selectedForReject, setSelectedForReject] = useState<InventoryAdjustment | null>(null);
  const [rejectReason, setRejectReason] = useState("");
  const [isProcessing, setIsProcessing] = useState(false);
  const [actionSuccess, setActionSuccess] = useState<string | null>(null);
  const [actionError, setActionError] = useState<string | null>(null);
  const [moveOpen, setMoveOpen] = useState(false);

  const canAdjust = useSession((s) => s.can("inventory:adjust"));
  const canApprove = useSession(
    (s) =>
      s.can("inventory:adjust_approve") ||
      ["DUENO", "ADMIN_CAJA"].includes(s.branches.find((b) => b.id === s.branchId)?.role ?? ""),
  );

  const {
    data: adjustments = [],
    loading,
    error,
    reload,
  } = useApi(() => api.inventory.adjustments.list({ branch_id: branchId }), `adjustments-${branchId}`);

  const safeAdjustments = useMemo(() => adjustments ?? [], [adjustments]);

  // Conteos y métricas
  const stats = useMemo(() => {
    let pending = 0;
    let applied = 0;
    let rejected = 0;
    let pendingValue = 0;
    const hasValue = safeAdjustments.some((a) => a.value !== null);

    for (const a of safeAdjustments) {
      if (a.status === "PENDIENTE") {
        pending++;
        if (a.value !== null) pendingValue += Number(a.value);
      } else if (a.status === "APLICADO") {
        applied++;
      } else if (a.status === "RECHAZADO") {
        rejected++;
      }
    }

    return { pending, applied, rejected, pendingValue, hasValue };
  }, [safeAdjustments]);

  // Filtrado de lista
  const filteredAdjustments = useMemo(() => {
    return safeAdjustments.filter((a) => {
      if (activeTab !== "TODOS" && a.status !== activeTab) return false;
      if (!searchTerm) return true;
      const term = searchTerm.toLowerCase();
      const matchProd = (a.product_name ?? "").toLowerCase().includes(term);
      const matchSku = (a.sku ?? "").toLowerCase().includes(term);
      const matchReason = (REASON_LABELS[a.reason_code] ?? a.reason_code).toLowerCase().includes(term);
      const matchRequester = (a.requester_name ?? "").toLowerCase().includes(term);
      return matchProd || matchSku || matchReason || matchRequester;
    });
  }, [safeAdjustments, activeTab, searchTerm]);

  function flash(message: string) {
    setActionSuccess(message);
    setTimeout(() => setActionSuccess(null), 5000);
  }

  // Manejador Aprobar
  async function handleApprove() {
    if (!selectedForApprove) return;
    setIsProcessing(true);
    setActionError(null);
    try {
      await api.inventory.adjustments.approve(selectedForApprove.id);
      setSelectedForApprove(null);
      await reload();
      flash(`Ajuste de ${selectedForApprove.product_name} aprobado. Las existencias quedaron actualizadas.`);
    } catch (err) {
      setActionError(friendlyError(err));
    } finally {
      setIsProcessing(false);
    }
  }

  // Manejador Rechazar
  async function handleReject() {
    if (!selectedForReject) return;
    if (!rejectReason.trim()) {
      setActionError("Escribe el motivo del rechazo.");
      return;
    }
    setIsProcessing(true);
    setActionError(null);
    try {
      await api.inventory.adjustments.reject(selectedForReject.id, rejectReason.trim());
      setSelectedForReject(null);
      setRejectReason("");
      await reload();
      flash(`Ajuste de ${selectedForReject.product_name} rechazado.`);
    } catch (err) {
      setActionError(friendlyError(err));
    } finally {
      setIsProcessing(false);
    }
  }

  const tabs = [
    { id: "TODOS" as const, label: `Todos (${safeAdjustments.length})` },
    { id: "PENDIENTE" as const, label: `Pendientes (${stats.pending})` },
    { id: "APLICADO" as const, label: `Aplicados (${stats.applied})` },
    { id: "RECHAZADO" as const, label: `Rechazados (${stats.rejected})` },
  ];

  const cols = 8 + (stats.hasValue ? 1 : 0);

  return (
    <NxPage
      title="Pérdidas y sobrantes"
      subtitle="Daños, robos, vencimientos y correcciones de existencias, con su aprobación."
      actions={
        <>
          <button type="button" onClick={() => reload()} disabled={loading}>
            {loading ? "Actualizando…" : "Actualizar"}
          </button>
          {canAdjust && (
            <button type="button" className="primary" onClick={() => setMoveOpen(true)}>
              Registrar movimiento
            </button>
          )}
        </>
      }
    >
      {actionSuccess && (
        <p className="mxnotice ok" role="status">
          {actionSuccess}
        </p>
      )}
      {actionError && !selectedForApprove && !selectedForReject && (
        <p className="mxnotice bad" role="alert">
          {actionError}
        </p>
      )}

      <div className="nxkpis">
        <div className={stats.pending > 0 ? "nxkpi warn" : "nxkpi"}>
          <span>Pendientes por aprobar</span>
          <b>{stats.pending}</b>
          <small>Superan el umbral establecido</small>
        </div>
        {stats.hasValue && (
          <div className={stats.pendingValue > 0 ? "nxkpi warn" : "nxkpi"}>
            <span>Valor pendiente</span>
            <b>{formatCOP(stats.pendingValue)}</b>
            <small>Monto en espera de aprobación</small>
          </div>
        )}
        <div className="nxkpi">
          <span>Aplicados</span>
          <b>{stats.applied}</b>
          <small>Ya movieron el kardex</small>
        </div>
        <div className="nxkpi">
          <span>Rechazados</span>
          <b>{stats.rejected}</b>
          <small>No tocaron las existencias</small>
        </div>
      </div>

      <NxPanel title="Pérdidas y sobrantes">
        <NxTabs tabs={tabs} value={activeTab} onChange={setActiveTab} />
        <div className="mxsearch">
          <input
            type="search"
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
            placeholder="Buscar producto, SKU, motivo o persona…"
            aria-label="Buscar ajustes"
          />
        </div>
        <NxTable
          cols={cols}
          head={
            <>
              <th>Producto</th>
              <th>Tipo</th>
              <th className="num">Cantidad</th>
              <th>Motivo</th>
              {stats.hasValue && <th className="num">Valor estimado</th>}
              <th>Estado</th>
              <th>Solicitado por</th>
              <th>Fecha</th>
              <th className="num">Acciones</th>
            </>
          }
          isEmpty={loading || !!error || filteredAdjustments.length === 0}
          empty={
            loading ? (
              "Cargando ajustes…"
            ) : error ? (
              <span className="mxerror">No se pudieron cargar los ajustes: {friendlyError(error)}</span>
            ) : searchTerm ? (
              "Nada coincide con la búsqueda. Prueba con otra palabra."
            ) : (
              "Todavía no hay ajustes en este estado."
            )
          }
        >
          {filteredAdjustments.map((a) => {
            const deltaNum = Number(a.qty_delta);
            const status = STATUS[a.status];
            return (
              <tr key={a.id}>
                <td>
                  <b>{a.product_name ?? "Sin nombre"}</b>
                  <small className="adjsub">
                    {[a.sku ?? "Sin SKU", a.location_name ?? "Bodega principal", a.lot_code ? `Lote ${a.lot_code}` : null]
                      .filter(Boolean)
                      .join(" · ")}
                  </small>
                </td>
                <td>{kindOf(a)}</td>
                <td className="num">
                  <span className={deltaNum < 0 ? "mxbadge bad" : "mxbadge ok"}>
                    {deltaNum > 0 ? "+" : ""}
                    {formatQty(a.qty_delta)}
                  </span>
                </td>
                <td>
                  {REASON_LABELS[a.reason_code] ?? a.reason_code}
                  {a.notes && (
                    <small className="adjsub adjclip" title={a.notes}>
                      {a.notes}
                    </small>
                  )}
                </td>
                {stats.hasValue && <td className="num">{a.value !== null ? formatCOP(Number(a.value)) : "—"}</td>}
                <td>
                  <span className={status.tone}>{status.label}</span>
                  {a.reject_reason && (
                    <small className="adjsub adjclip adjbad" title={a.reject_reason}>
                      Motivo: {a.reject_reason}
                    </small>
                  )}
                </td>
                <td>
                  {a.requester_name ?? "Usuario"}
                  {a.decider_name && <small className="adjsub">Decidió: {a.decider_name}</small>}
                </td>
                <td className="adjdate">{formatDateTime(a.created_at)}</td>
                <td className="num">
                  {a.status === "PENDIENTE" && canApprove ? (
                    <div className="mxrowactions">
                      <button
                        type="button"
                        onClick={() => {
                          setActionError(null);
                          setSelectedForApprove(a);
                        }}
                      >
                        Aprobar
                      </button>
                      <button
                        type="button"
                        onClick={() => {
                          setActionError(null);
                          setSelectedForReject(a);
                          setRejectReason("");
                        }}
                      >
                        Rechazar
                      </button>
                    </div>
                  ) : (
                    <span className="mxmuted">—</span>
                  )}
                </td>
              </tr>
            );
          })}
        </NxTable>
      </NxPanel>

      {/* Aprobación */}
      <NxDialog
        open={!!selectedForApprove}
        title="Aprobar ajuste"
        onClose={() => setSelectedForApprove(null)}
        busy={isProcessing}
        footer={
          <>
            <button type="button" onClick={() => setSelectedForApprove(null)} disabled={isProcessing}>
              Cancelar
            </button>
            <button type="button" className="primary" onClick={handleApprove} disabled={isProcessing}>
              {isProcessing ? "Aprobando…" : "Confirmar aprobación"}
            </button>
          </>
        }
      >
        <p>Al aprobarlo, el movimiento entra al kardex y se actualizan las existencias.</p>
        {selectedForApprove && (
          <div className="adjsum">
            <div>
              <span>Producto</span>
              <b>{selectedForApprove.product_name}</b>
            </div>
            <div>
              <span>Cantidad</span>
              <b>
                {Number(selectedForApprove.qty_delta) > 0 ? "+" : ""}
                {formatQty(selectedForApprove.qty_delta)}
              </b>
            </div>
            {selectedForApprove.value !== null && (
              <div>
                <span>Valor estimado</span>
                <b>{formatCOP(Number(selectedForApprove.value))}</b>
              </div>
            )}
            <div>
              <span>Motivo</span>
              <b>{REASON_LABELS[selectedForApprove.reason_code] ?? selectedForApprove.reason_code}</b>
            </div>
          </div>
        )}
        {actionError && <p className="mxerror">{actionError}</p>}
      </NxDialog>

      {/* Rechazo */}
      <NxDialog
        open={!!selectedForReject}
        title="Rechazar ajuste"
        onClose={() => setSelectedForReject(null)}
        onSubmit={handleReject}
        busy={isProcessing}
        submitLabel="Rechazar ajuste"
        submitDisabled={!rejectReason.trim()}
      >
        <p>
          El ajuste de {selectedForReject?.product_name ?? "este producto"} queda rechazado y no cambia las
          existencias.
        </p>
        <label>
          Motivo del rechazo
          <textarea
            rows={3}
            required
            autoFocus
            value={rejectReason}
            onChange={(e) => setRejectReason(e.target.value)}
            placeholder="Cuenta por qué no se aprueba este ajuste…"
          />
        </label>
        {actionError && <p className="mxerror">{actionError}</p>}
      </NxDialog>

      {branchId && (
        <MoveDialog
          open={moveOpen}
          branchId={branchId}
          onClose={() => setMoveOpen(false)}
          onSaved={async (message) => {
            setMoveOpen(false);
            await reload();
            flash(message);
          }}
        />
      )}
    </NxPage>
  );
}

/**
 * «Registrar movimiento» del diseño (`mxAdjust`): Producto, Tipo, Cantidad y
 * Motivo. Entradas, salidas y pérdidas van como ajuste formal (pueden quedar
 * pendientes de aprobación); el conteo físico fija las unidades contadas.
 */
function MoveDialog({
  open,
  branchId,
  onClose,
  onSaved,
}: {
  open: boolean;
  branchId: string;
  onClose: () => void;
  onSaved: (message: string) => void | Promise<void>;
}) {
  const { data: stock } = useApi(
    () => (open ? api.inventory.stock(branchId) : Promise.resolve(null)),
    `adj-move-stock-${branchId}-${open}`,
  );
  const products = useMemo(
    () =>
      (stock ?? [])
        .filter((s) => !s.archived && (s.kind ?? "FISICO") === "FISICO")
        .sort((a, b) => a.name.localeCompare(b.name, "es")),
    [stock],
  );

  const [productId, setProductId] = useState("");
  const [type, setType] = useState<MoveType>("PERDIDA");
  const [qty, setQty] = useState("1");
  const [reason, setReason] = useState<AdjustmentReasonCode>("PERDIDA");
  const [lotId, setLotId] = useState("");
  const [notes, setNotes] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Idempotencia: un UUID por intento; un reintento tras un error reusa el mismo.
  const [opId, setOpId] = useState(() => crypto.randomUUID());

  // Reinicio al abrir.
  const [wasOpen, setWasOpen] = useState(open);
  if (open !== wasOpen) {
    setWasOpen(open);
    if (open) {
      setProductId("");
      setType("PERDIDA");
      setQty("1");
      setReason("PERDIDA");
      setLotId("");
      setNotes("");
      setError(null);
      setOpId(crypto.randomUUID());
    }
  }

  const item: StockLevel | undefined = products.find((p) => p.product_id === productId) ?? products[0];

  const { data: lots } = useApi(
    () => (open && item?.track_lots ? api.inventory.expiring(branchId, 365) : Promise.resolve([])),
    `adj-move-lots-${branchId}-${item?.product_id}-${open}`,
  );
  const productLots = (lots ?? []).filter((l) => l.product_id === item?.product_id);

  const n = Number(qty.replace(",", "."));
  const valid = qty.trim() !== "" && Number.isFinite(n);
  const current = item ? Number(item.on_hand) : 0;
  const delta = type === "CONTEO" ? n - current : type === "ENTRADA" ? n : -n;
  const next = current + delta;
  const needsLot = !!item?.track_lots && type !== "CONTEO";
  const reasonLabel = MOVE_REASONS[type].find((r) => r.code === reason)?.label ?? "";
  const cause = [reasonLabel, notes.trim()].filter(Boolean).join(" — ");

  let problem: string | null = null;
  if (!item) problem = "Elige un producto.";
  else if (!valid) problem = "Escribe una cantidad.";
  else if (type === "CONTEO" ? n < 0 : n <= 0) problem = "La cantidad tiene que ser mayor que cero.";
  else if (type === "CONTEO" && delta === 0) problem = "Sin diferencia: no hay nada que registrar.";
  else if (delta < 0 && next < Number(item.reserved))
    problem = `No puedes dejar menos de ${formatQty(item.reserved)} (unidades apartadas).`;
  else if (needsLot && !lotId) problem = productLots.length ? "Elige el lote." : "Este producto no tiene lotes activos.";

  async function save() {
    if (!item || problem) return;
    setBusy(true);
    setError(null);
    try {
      if (type === "CONTEO") {
        await api.inventory.count(branchId, item.product_id, String(n), cause);
        setOpId(crypto.randomUUID());
        await onSaved(`${item.name}: ${formatQty(current)} → ${formatQty(n)} por conteo físico.`);
        return;
      }
      const adj = await api.inventory.adjust({
        id: opId,
        branch_id: branchId,
        product_id: item.product_id,
        qty_delta: String(delta),
        reason_code: reason,
        notes: cause,
        lot_id: needsLot ? lotId : null,
      });
      setOpId(crypto.randomUUID());
      await onSaved(
        adj.status === "PENDIENTE"
          ? `Ajuste de ${item.name} registrado como pendiente: supera el umbral y necesita aprobación.`
          : `${item.name}: ${formatQty(current)} → ${formatQty(next)}`,
      );
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <NxDialog
      open={open}
      title="Registrar movimiento"
      onClose={onClose}
      onSubmit={save}
      busy={busy}
      submitDisabled={!!problem}
    >
      <label>
        Producto
        <select
          name="name"
          value={item?.product_id ?? ""}
          onChange={(e) => {
            setProductId(e.target.value);
            setLotId("");
          }}
          required
        >
          {!stock && <option value="">Cargando productos…</option>}
          {stock && products.length === 0 && <option value="">Todavía no hay productos</option>}
          {products.map((p) => (
            <option key={p.product_id} value={p.product_id}>
              {p.name}
            </option>
          ))}
        </select>
      </label>
      <label>
        Tipo
        <select
          name="type"
          value={type}
          onChange={(e) => {
            const t = e.target.value as MoveType;
            setType(t);
            setReason(MOVE_REASONS[t][0].code);
          }}
        >
          {MOVE_TYPES.map((t) => (
            <option key={t.id} value={t.id}>
              {t.label}
            </option>
          ))}
        </select>
      </label>
      <label>
        {type === "CONTEO" ? "Unidades contadas" : "Cantidad"}
        <input
          name="qty"
          inputMode="decimal"
          value={qty}
          onChange={(e) => setQty(e.target.value.replace(/[^\d,.]/g, ""))}
          required
        />
      </label>
      <label>
        Motivo
        <select name="reason" value={reason} onChange={(e) => setReason(e.target.value as AdjustmentReasonCode)}>
          {MOVE_REASONS[type].map((r) => (
            <option key={r.code} value={r.code}>
              {r.label}
            </option>
          ))}
        </select>
      </label>
      {needsLot && (
        <label className="mxwide">
          Lote
          <select value={lotId} onChange={(e) => setLotId(e.target.value)} required>
            <option value="">{productLots.length ? "Elige un lote…" : "Sin lotes activos"}</option>
            {productLots.map((l) => (
              <option key={l.id} value={l.id}>
                {l.code} · vence {l.expires_at} · quedan {formatQty(l.qty)}
              </option>
            ))}
          </select>
        </label>
      )}
      <label>
        Detalle (opcional)
        <textarea
          rows={2}
          value={notes}
          onChange={(e) => setNotes(e.target.value)}
          placeholder="Factura, proveedor, qué pasó…"
        />
      </label>
      {item && valid && (
        <p>
          En sistema: <b>{formatQty(current)}</b> → queda en <b>{formatQty(next)}</b>
          {delta !== 0 && ` (${delta > 0 ? "+" : ""}${formatQty(delta)})`}. Queda en el kardex con su motivo.
        </p>
      )}
      {problem && valid && item && <p className="mxerror">{problem}</p>}
      {error && <p className="mxerror">{error}</p>}
    </NxDialog>
  );
}
