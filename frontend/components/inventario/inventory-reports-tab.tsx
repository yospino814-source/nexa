"use client";

import { useMemo, useState } from "react";

import { NxPanel, NxTable } from "@/components/nexa/nx";
import { formatIsoDisplay, localTodayIso } from "@/components/ventas/report-controls";
import { api, friendlyError, type ReportCsvSlug, type ReportQuery } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP, formatQty } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

/** Pestaña "Reportes" dentro de /inventario: valorización y rotación (F7.3 / S7). */
export function InventoryReportsTab() {
  const currentBranch = useCurrentBranch();
  const branches = useSession((s) => s.branches);

  const [today] = useState(localTodayIso);
  const [toDate, setToDate] = useState(today);
  const [allBranches, setAllBranches] = useState(false);
  const [search, setSearch] = useState("");

  const query = useMemo<ReportQuery>(
    () => ({
      branchId: allBranches && branches.length > 1 ? null : currentBranch.id,
      to: toDate || today,
    }),
    [allBranches, branches.length, currentBranch.id, toDate, today],
  );

  const queryKey = JSON.stringify(query);
  const { data, loading, error, reload } = useApi(async () => {
    const [valuation, rotation] = await Promise.all([
      api.reports.inventoryValuation(query),
      api.reports.inventoryRotation(query),
    ]);
    return { valuation, rotation };
  }, queryKey);

  const valuationRows = useMemo(() => {
    const q = search.trim().toLowerCase();
    const rows = data?.valuation.rows ?? [];
    if (!q) return rows;
    return rows.filter(
      (r) =>
        r.producto.toLowerCase().includes(q) ||
        r.ubicacion.toLowerCase().includes(q) ||
        r.sucursal.toLowerCase().includes(q),
    );
  }, [data, search]);

  const rotationRows = useMemo(() => {
    const q = search.trim().toLowerCase();
    const rows = data?.rotation.rows ?? [];
    if (!q) return rows;
    return rows.filter((r) => r.producto.toLowerCase().includes(q));
  }, [data, search]);

  if (error && !data) {
    return (
      <p className="mxflash bad">
        {friendlyError(error)}{" "}
        <button type="button" className="mxlinkbtn" onClick={reload}>
          Reintentar
        </button>
      </p>
    );
  }

  const showBranch = allBranches && branches.length > 1;
  const hasAvg = valuationRows.some((r) => r.costo_promedio !== null);
  const hasVal = valuationRows.some((r) => r.valor !== null);
  const valuationCols = 3 + (showBranch ? 1 : 0) + (hasAvg ? 1 : 0) + (hasVal ? 1 : 0);
  const pending = !data && loading;

  return (
    <>
      <div className="mxsearch">
        <input
          type="search"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Filtrar por producto o ubicación…"
          aria-label="Filtrar por producto o ubicación"
        />
        {branches.length > 1 && (
          <select
            aria-label="Alcance de sucursales"
            value={allBranches ? "ALL" : "CURRENT"}
            onChange={(e) => setAllBranches(e.target.value === "ALL")}
          >
            <option value="CURRENT">Sucursal actual ({currentBranch.name})</option>
            <option value="ALL">Todas las sucursales</option>
          </select>
        )}
        <label className="mxdate">
          <span>Corte de rotación</span>
          <input type="date" value={toDate} onChange={(e) => setToDate(e.target.value)} />
        </label>
      </div>
      {loading && data && <p className="mxmuted mxcount">Actualizando…</p>}

      {data && (
        <div className="nxkpis">
          {data.valuation.total_valor !== null && (
            <div className="nxkpi">
              <span>Valorización total</span>
              <b>{formatCOP(Number(data.valuation.total_valor))}</b>
              <small>{data.valuation.rows.length} registros con existencia distinta de cero</small>
            </div>
          )}
          <div className="nxkpi">
            <span>Productos evaluados (30 d)</span>
            <b>{data.rotation.rows.length}</b>
            <small>
              Del {formatIsoDisplay(data.rotation.period.from)} al {formatIsoDisplay(data.rotation.period.to)}
            </small>
          </div>
          <div className="nxkpi warn">
            <span>Sin ventas en 30 días</span>
            <b>{data.rotation.rows.filter((r) => Number(r.vendidas_30d) <= 0).length}</b>
            <small>Inventario sin rotación</small>
          </div>
        </div>
      )}

      <NxPanel
        title="Valorización de inventario"
        actions={
          <ExportButton
            slug="inventory-valuation"
            query={query}
            disabled={!data || data.valuation.rows.length === 0}
          />
        }
      >
        <p className="mxpanelsub">
          Existencias por producto y ubicación multiplicadas por su costo promedio ponderado.
        </p>
        <NxTable
          cols={valuationCols}
          head={
            <>
              {showBranch && <th>Sucursal</th>}
              <th>Producto</th>
              <th>Ubicación</th>
              <th className="num">Existencias</th>
              {hasAvg && <th className="num">Costo promedio</th>}
              {hasVal && <th className="num">Valor</th>}
            </>
          }
          isEmpty={pending || valuationRows.length === 0}
          empty={pending ? "Cargando…" : "No hay ubicaciones con existencias distintas de cero."}
        >
          {valuationRows.map((r) => (
            <tr key={`${r.product_id}-${r.location_id}`}>
              {showBranch && <td>{r.sucursal}</td>}
              <td>{r.producto}</td>
              <td>{r.ubicacion}</td>
              <td className="num">{formatQty(r.existencias)}</td>
              {hasAvg && <td className="num">{formatCOP(Number(r.costo_promedio))}</td>}
              {hasVal && (
                <td className="num">
                  <b>{formatCOP(Number(r.valor))}</b>
                </td>
              )}
            </tr>
          ))}
        </NxTable>
      </NxPanel>

      <NxPanel
        title="Rotación de inventario (30 días)"
        actions={
          <ExportButton
            slug="inventory-rotation"
            query={query}
            disabled={!data || data.rotation.rows.length === 0}
          />
        }
      >
        <p className="mxpanelsub">
          {data
            ? `Últimos 30 días (${formatIsoDisplay(data.rotation.period.from)} al ${formatIsoDisplay(data.rotation.period.to)}). Días = existencias / (vendidas en 30 días / 30).`
            : "Últimos 30 días hasta la fecha de corte."}
        </p>
        <NxTable
          cols={4}
          head={
            <>
              <th>Producto</th>
              <th className="num">Vendidas (30 d)</th>
              <th className="num">Existencias</th>
              <th className="num">Días de inventario</th>
            </>
          }
          isEmpty={pending || rotationRows.length === 0}
          empty={pending ? "Cargando…" : "Todavía no hay productos para mostrar en rotación."}
        >
          {rotationRows.map((r) => (
            <tr key={r.product_id}>
              <td>{r.producto}</td>
              <td className="num">{formatQty(r.vendidas_30d)}</td>
              <td className="num">{formatQty(r.existencias)}</td>
              <td className="num">
                <b>{r.dias_inventario != null ? `${Number(r.dias_inventario).toFixed(1)} días` : "—"}</b>
              </td>
            </tr>
          ))}
        </NxTable>
      </NxPanel>
    </>
  );
}

/** Descarga del CSV del reporte (misma llamada que el botón de Ventas, con el botón del diseño). */
function ExportButton({ slug, query, disabled }: { slug: ReportCsvSlug; query: ReportQuery; disabled?: boolean }) {
  const [downloading, setDownloading] = useState(false);
  const [downloadError, setDownloadError] = useState<string | null>(null);

  async function handleExport() {
    setDownloading(true);
    setDownloadError(null);
    try {
      await api.reports.exportCsv(slug, query);
    } catch (e) {
      setDownloadError(friendlyError(e));
    } finally {
      setDownloading(false);
    }
  }

  return (
    <>
      {downloadError && <span className="mxerror">{downloadError}</span>}
      <button type="button" onClick={handleExport} disabled={disabled || downloading}>
        {downloading ? "Descargando…" : "Exportar CSV"}
      </button>
    </>
  );
}
