"use client";

import { useMemo, useState } from "react";

import { NxDialog, NxPage, NxPanel, NxTable } from "@/components/nexa/nx";
import { api, friendlyError, type ExpiringLot } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

type ExpiryTab = "vencidos" | "7d" | "15d" | "30d";

const isLotExpired = (lot: ExpiringLot) => lot.is_expired || lot.days_until_expiry < 0;

/** Lotes y vencimientos (vista `lots` del diseño), con baja por vencimiento. */
export function ExpiringLotsScreen() {
  const currentBranch = useCurrentBranch();
  const branchId = currentBranch?.id;
  const canAdjust = useSession((s) => s.can("inventory:adjust"));

  const [activeTab, setActiveTab] = useState<ExpiryTab>("vencidos");
  const [searchTerm, setSearchTerm] = useState("");
  const [selectedLotForDiscard, setSelectedLotForDiscard] = useState<ExpiringLot | null>(null);
  const [isDiscarding, setIsDiscarding] = useState(false);
  const [discardSuccess, setDiscardSuccess] = useState<string | null>(null);
  const [discardError, setDiscardError] = useState<string | null>(null);

  // Carga de lotes por vencer hasta 30 días
  const {
    data: lots = [],
    loading,
    error,
    reload,
  } = useApi(() => api.inventory.expiring(branchId, 30), `expiring-${branchId}`);

  // Filtrado y cómputos
  const counts = useMemo(() => {
    let expired = 0;
    let in7 = 0;
    let in15 = 0;
    let in30 = 0;
    let totalRiskQty = 0;

    for (const lot of lots ?? []) {
      totalRiskQty += Number(lot.qty);
      if (isLotExpired(lot)) {
        expired += 1;
      } else if (lot.days_until_expiry <= 7) {
        in7 += 1;
      } else if (lot.days_until_expiry <= 15) {
        in15 += 1;
      } else {
        in30 += 1;
      }
    }

    return {
      expired,
      in7,
      in15,
      in30: expired + in7 + in15 + in30,
      totalRiskQty,
    };
  }, [lots]);

  const filteredLots = useMemo(() => {
    return (lots ?? []).filter((lot) => {
      // Filtro de pestaña
      if (activeTab === "vencidos") {
        if (!isLotExpired(lot)) return false;
      } else if (activeTab === "7d") {
        if (isLotExpired(lot) || lot.days_until_expiry > 7) return false;
      } else if (activeTab === "15d") {
        if (isLotExpired(lot) || lot.days_until_expiry > 15) return false;
      }
      // Pestaña "30d" muestra todos

      // Filtro de búsqueda
      if (searchTerm.trim()) {
        const q = searchTerm.toLowerCase();
        return (
          lot.product_name.toLowerCase().includes(q) ||
          (lot.sku?.toLowerCase().includes(q) ?? false) ||
          lot.code.toLowerCase().includes(q) ||
          lot.location_name.toLowerCase().includes(q)
        );
      }

      return true;
    });
  }, [lots, activeTab, searchTerm]);

  // Manejo de dar de baja
  async function handleConfirmDiscard() {
    if (!selectedLotForDiscard || !branchId) return;
    setIsDiscarding(true);
    setDiscardError(null);
    try {
      await api.inventory.adjust(
        branchId,
        selectedLotForDiscard.product_id,
        (-Number(selectedLotForDiscard.qty)).toFixed(4),
        `Baja por VENCIMIENTO de lote ${selectedLotForDiscard.code}`,
      );
      setDiscardSuccess(
        `Se dio de baja el lote ${selectedLotForDiscard.code} (${selectedLotForDiscard.qty} unidades).`,
      );
      setSelectedLotForDiscard(null);
      await reload();
      setTimeout(() => setDiscardSuccess(null), 5000);
    } catch (err) {
      setDiscardError(friendlyError(err));
    } finally {
      setIsDiscarding(false);
    }
  }

  const tabs: { id: ExpiryTab; label: string; count: number }[] = [
    { id: "vencidos", label: "Vencidos", count: counts.expired },
    { id: "7d", label: "7 días", count: counts.in7 },
    { id: "15d", label: "15 días", count: counts.in15 },
    { id: "30d", label: "30 días", count: counts.in30 },
  ];

  const cols = canAdjust ? 7 : 6;

  return (
    <NxPage
      title="Lotes y vencimientos"
      subtitle="Lotes con fecha de vencimiento: vendé primero lo que vence antes."
      actions={
        <button type="button" onClick={() => reload()} disabled={loading}>
          {loading ? "Actualizando…" : "Actualizar"}
        </button>
      }
    >
      {discardSuccess && (
        <p className="mxnotice ok" role="status">
          {discardSuccess}
        </p>
      )}
      {discardError && !selectedLotForDiscard && (
        <p className="mxnotice bad" role="alert">
          {discardError}
        </p>
      )}

      <div className="nxkpis">
        <div className={`nxkpi${counts.expired > 0 ? " warn" : ""}`}>
          <span>Lotes vencidos</span>
          <b>{counts.expired}</b>
          <small>Exige retiro o baja inmediata</small>
        </div>
        <div className="nxkpi">
          <span>Vencen en 7 días o menos</span>
          <b>{counts.in7}</b>
          <small>Vendelos primero</small>
        </div>
        <div className="nxkpi">
          <span>Vencen en 30 días o menos</span>
          <b>{counts.in30}</b>
          <small>Vigilá su rotación</small>
        </div>
        <div className="nxkpi">
          <span>Unidades en riesgo</span>
          <b>{counts.totalRiskQty.toLocaleString("es-CO")}</b>
          <small>Suma de existencias de estos lotes</small>
        </div>
      </div>

      <NxPanel title="Lotes y vencimientos">
        <div className="mxchips" role="tablist">
          {tabs.map((t) => (
            <button
              key={t.id}
              type="button"
              role="tab"
              aria-selected={activeTab === t.id}
              className={activeTab === t.id ? "on" : undefined}
              onClick={() => setActiveTab(t.id)}
            >
              {t.label}
              {(t.count > 0 || t.id === "30d") && ` (${t.count})`}
            </button>
          ))}
        </div>
        <div className="mxsearch">
          <input
            type="search"
            aria-label="Buscar lotes"
            placeholder="Buscar producto, lote o bodega…"
            value={searchTerm}
            onChange={(e) => setSearchTerm(e.target.value)}
          />
        </div>

        <NxTable
          cols={cols}
          head={
            <>
              <th>Producto</th>
              <th>Lote</th>
              <th className="num">Cantidad</th>
              <th>Vence</th>
              <th>Bodega</th>
              <th>Estado</th>
              {canAdjust && <th aria-label="Acciones" />}
            </>
          }
          isEmpty={loading || !!error || filteredLots.length === 0}
          empty={
            loading ? (
              "Cargando lotes…"
            ) : error ? (
              <span className="mxerror">
                No se pudieron cargar los lotes: {friendlyError(error)}{" "}
                <button type="button" onClick={() => reload()}>
                  Reintentar
                </button>
              </span>
            ) : (
              "No hay lotes con existencias en riesgo para este filtro."
            )
          }
        >
          {filteredLots.map((lot) => {
            const expired = isLotExpired(lot);
            const critical = !expired && lot.days_until_expiry <= 7;
            return (
              <tr key={lot.id}>
                <td>
                  <b>{lot.product_name}</b>
                  {lot.sku && <div className="mxmuted">SKU: {lot.sku}</div>}
                </td>
                <td>
                  <span className="mxcode">{lot.code}</span>
                </td>
                <td className="num">{Number(lot.qty).toLocaleString("es-CO")}</td>
                <td>{lot.expires_at}</td>
                <td>{lot.location_name}</td>
                <td>
                  {expired ? (
                    <span className="mxbadge bad">Vencido ({Math.abs(lot.days_until_expiry)} d)</span>
                  ) : critical ? (
                    <span className="mxbadge warn">En {lot.days_until_expiry} días</span>
                  ) : (
                    <span className="mxbadge">En {lot.days_until_expiry} días</span>
                  )}
                </td>
                {canAdjust && (
                  <td>
                    <div className="mxrowactions">
                      <button
                        type="button"
                        onClick={() => {
                          setDiscardError(null);
                          setSelectedLotForDiscard(lot);
                        }}
                      >
                        Dar de baja
                      </button>
                    </div>
                  </td>
                )}
              </tr>
            );
          })}
        </NxTable>
      </NxPanel>

      {/* Confirmación: dar de baja */}
      <NxDialog
        open={!!selectedLotForDiscard}
        title="Dar de baja lote vencido"
        onClose={() => setSelectedLotForDiscard(null)}
        busy={isDiscarding}
        footer={
          <>
            <button type="button" onClick={() => setSelectedLotForDiscard(null)} disabled={isDiscarding}>
              Cancelar
            </button>
            <button type="button" className="danger" onClick={handleConfirmDiscard} disabled={isDiscarding}>
              {isDiscarding ? "Dando de baja…" : "Confirmar baja"}
            </button>
          </>
        }
      >
        {selectedLotForDiscard && (
          <>
            <p>
              Se registrará un ajuste de inventario por <b>vencimiento</b> que descuenta todo el lote.
            </p>
            <dl className="mxfacts">
              <dt>Producto</dt>
              <dd>{selectedLotForDiscard.product_name}</dd>
              <dt>Lote</dt>
              <dd>
                <span className="mxcode">{selectedLotForDiscard.code}</span>
              </dd>
              <dt>Bodega</dt>
              <dd>{selectedLotForDiscard.location_name}</dd>
              <dt>Cantidad a dar de baja</dt>
              <dd className="bad">{selectedLotForDiscard.qty} unidades</dd>
              <dt>Vence</dt>
              <dd>{selectedLotForDiscard.expires_at}</dd>
            </dl>
            {discardError && (
              <p className="mxerror" role="alert">
                {discardError}
              </p>
            )}
          </>
        )}
      </NxDialog>
    </NxPage>
  );
}
