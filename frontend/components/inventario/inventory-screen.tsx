"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";

import { NxDialog, NxPage, NxPanel, NxTable, NxTabs } from "@/components/nexa/nx";
import { api, type StockAlert, type StockLevel, type StockStatus } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { formatCOP, formatQty } from "@/lib/format";

import { ProductFormDialog } from "./product-form-dialog";
import { StockDialog, type StockMode } from "./stock-dialog";
import { TransferDialog } from "./transfer-dialog";
import { TierPricesDialog } from "./tier-prices-dialog";
import { InventoryReportsTab } from "./inventory-reports-tab";

const ADMIN_ROLES = ["DUENO", "ADMIN_CAJA"];

const STATUS: Record<StockStatus, { label: string; badge: string }> = {
  OK: { label: "OK", badge: "mxbadge ok" },
  BAJO: { label: "Stock bajo", badge: "mxbadge warn" },
  AGOTADO: { label: "Agotado", badge: "mxbadge bad" },
};

type View = "CATALOGO" | "EXISTENCIAS" | "REPORTES";
type ArchiveFilter = "ACTIVOS" | "ARCHIVADOS" | "TODOS";

/** Cantidad con su unidad, como en el diseño: «24 und», «25 kg». */
function qtyWithUnit(qty: string | number, unit: string | null) {
  return `${formatQty(qty)} ${(unit || "und").toLowerCase()}`;
}

/**
 * Inventario: «Productos y códigos» (vista `catalog` del diseño),
 * «Existencias» (vista `inv0`) y, con permiso, los reportes de valorización
 * y rotación.
 */
export function InventoryScreen() {
  const router = useRouter();
  const branch = useCurrentBranch();
  const branches = useSession((s) => s.branches);
  const selectBranch = useSession((s) => s.selectBranch);
  const businessType = useSession((s) => s.businessType);
  const can = useSession((s) => s.can);
  const canReadReports = can("reports:read");
  const food = businessType === "RESTAURANTE";
  const { data, loading, error, reload } = useApi(() => api.inventory.stock(branch.id), branch.id);
  const { data: alertsData, reload: reloadAlerts } = useApi(() => api.inventory.alerts(branch.id), branch.id);
  const alerts: StockAlert[] = useMemo(() => alertsData ?? [], [alertsData]);

  const [view, setView] = useState<View>("CATALOGO");
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState("");
  const [status, setStatus] = useState<StockStatus | "">("");
  const [usageFilter, setUsageFilter] = useState<string>("");
  const [archiveFilter, setArchiveFilter] = useState<ArchiveFilter>("ACTIVOS");
  const [editing, setEditing] = useState<{ item: StockLevel; mode: StockMode } | null>(null);
  const [moving, setMoving] = useState<StockLevel | null>(null);
  const [tierPricingItem, setTierPricingItem] = useState<StockLevel | null>(null);
  const [productModal, setProductModal] = useState<{ open: boolean; product?: StockLevel | null }>({
    open: false,
    product: null,
  });
  const [showAlerts, setShowAlerts] = useState(false);
  const [toast, setToast] = useState<string | null>(null);

  const items = useMemo(() => data ?? [], [data]);
  const categories = useMemo(
    () => [...new Set(items.map((i) => i.category).filter((c): c is string => !!c))].sort(),
    [items],
  );
  const rows = items.filter((i) => {
    const q = query.trim().toLowerCase();
    const matches = !q || [i.name, i.sku, i.barcode].some((v) => v?.toLowerCase().includes(q));
    const matchesUsage = !usageFilter || (i.usage ?? "VENTA") === usageFilter;
    const matchesArchived =
      archiveFilter === "TODOS" ? true : archiveFilter === "ARCHIVADOS" ? Boolean(i.archived) : !i.archived;
    return (
      matches &&
      (!category || i.category === category) &&
      (!status || i.status === status) &&
      matchesUsage &&
      matchesArchived
    );
  });

  const showReports = canReadReports && view === "REPORTES";
  const catalogTitle = food ? "Platos y menú" : "Productos y catálogo";
  const title = showReports ? "Reportes de inventario" : view === "EXISTENCIAS" ? "Existencias" : catalogTitle;
  const subtitle = showReports
    ? `Valorización y rotación del inventario de ${branch.name}.`
    : view === "EXISTENCIAS"
      ? `Disponibilidad, alertas de reorden y valor del inventario en ${branch.name}.`
      : "Una sola ficha por artículo; el catálogo web usa los mismos precios.";

  if (!ADMIN_ROLES.includes(branch.role)) {
    return (
      <NxPage title={catalogTitle}>
        <p className="mxflash warn">Solo el dueño o el administrador pueden ver el inventario de esta sucursal.</p>
      </NxPage>
    );
  }

  const hasCost = items.some((i) => i.cost_price !== null);
  const valued = hasCost ? items.reduce((s, i) => s + Number(i.on_hand) * Number(i.cost_price ?? 0), 0) : null;
  const low = items.filter((i) => i.status === "BAJO");
  const out = items.filter((i) => i.status === "AGOTADO");
  const destinations = branches.filter((b) => b.id !== branch.id && ADMIN_ROLES.includes(b.role));

  function saved(message: string) {
    setToast(message);
    reload();
    reloadAlerts();
    setTimeout(() => setToast(null), 4000);
  }

  const tabs = [
    { id: "CATALOGO" as const, label: food ? "Platos y menú" : "Productos y códigos" },
    { id: "EXISTENCIAS" as const, label: "Existencias" },
    ...(canReadReports ? [{ id: "REPORTES" as const, label: "Reportes" }] : []),
  ];

  const actions = (
    <>
      {alerts.length > 0 && (
        <button type="button" onClick={() => setShowAlerts(true)}>
          {alerts.length} {alerts.length === 1 ? "alerta" : "alertas"}
        </button>
      )}
      <Link href="/inventario/importar" className="nxbtn">
        Importar
      </Link>
      <button type="button" onClick={() => exportCsv(rows, branch.name)} disabled={!rows.length}>
        Exportar Excel
      </button>
      <button type="button" className="primary" onClick={() => setProductModal({ open: true, product: null })}>
        Nuevo producto
      </button>
    </>
  );

  /** Búsqueda y filtros comunes a las dos vistas. */
  const filters = (
    <div className="mxsearch">
      <input
        type="search"
        value={query}
        onChange={(e) => setQuery(e.target.value)}
        placeholder="Buscar por nombre, SKU o código de barras…"
        aria-label="Buscar productos"
      />
      {branches.length > 1 && (
        <select aria-label="Sucursal" value={branch.id} onChange={(e) => selectBranch(e.target.value)}>
          {branches.map((b) => (
            <option key={b.id} value={b.id}>
              {b.name}
            </option>
          ))}
        </select>
      )}
      <select aria-label="Uso" value={usageFilter} onChange={(e) => setUsageFilter(e.target.value)}>
        <option value="">Todos los usos</option>
        <option value="VENTA">Venta</option>
        <option value="INSUMO">Insumo</option>
        <option value="INTERNO">Uso interno</option>
      </select>
      <select
        aria-label="Mostrar"
        value={archiveFilter}
        onChange={(e) => setArchiveFilter(e.target.value as ArchiveFilter)}
      >
        <option value="ACTIVOS">Activos</option>
        <option value="ARCHIVADOS">Archivados</option>
        <option value="TODOS">Activos y archivados</option>
      </select>
    </div>
  );

  const categoryChips = categories.length > 0 && (
    <div className="mxchips" role="group" aria-label="Categoría">
      <button
        type="button"
        className={!category ? "on" : undefined}
        aria-pressed={!category}
        onClick={() => setCategory("")}
      >
        Todas
      </button>
      {categories.map((c) => (
        <button
          key={c}
          type="button"
          className={category === c ? "on" : undefined}
          aria-pressed={category === c}
          onClick={() => setCategory(c)}
        >
          {c}
        </button>
      ))}
    </div>
  );

  const count = data && (
    <p className="mxmuted mxcount">
      Mostrando <b>{rows.length}</b> de <b>{items.length}</b> productos
    </p>
  );

  const emptyText = loading && !data
    ? "Cargando productos…"
    : items.length
      ? "Ningún producto coincide con los filtros."
      : "Esta sucursal todavía no tiene productos.";

  return (
    <NxPage title={title} subtitle={subtitle} actions={actions}>
      <NxTabs tabs={tabs} value={showReports ? "REPORTES" : view === "REPORTES" ? "CATALOGO" : view} onChange={setView} />

      {toast && <p className="mxflash ok">{toast}</p>}
      {error && !showReports && (
        <p className="mxflash bad">
          No se pudo cargar el inventario.{" "}
          <button type="button" className="mxlinkbtn" onClick={reload}>
            Reintentar
          </button>
        </p>
      )}

      {showReports ? (
        <InventoryReportsTab />
      ) : view === "EXISTENCIAS" ? (
        <>
          {(out.length > 0 || low.length > 0) && (
            <p className="mxflash warn">
              <span>
                {out.length > 0 && (
                  <>
                    <b>{out.length === 1 ? out[0].name : `${out.length} productos`}</b>{" "}
                    {out.length === 1 ? "está agotado" : "están agotados"}
                    {low.length > 0 ? " y " : ". "}
                  </>
                )}
                {low.length > 0 && <>{low.length} más están por agotarse. </>}
                En Compras te armo el pedido con lo que falta.
              </span>
              <Link href="/compras" className="nxbtn">
                Ver pedido sugerido
              </Link>
            </p>
          )}

          {data && (
            <div className="nxkpis">
              <div className="nxkpi">
                <span>Productos activos</span>
                <b>{items.length}</b>
                {valued !== null && <small>Valorizado a costo en {formatCOP(valued)}</small>}
              </div>
              <div className={low.length ? "nxkpi warn" : "nxkpi"}>
                <span>Con stock bajo</span>
                <b>{low.length}</b>
                <small>{low.length ? "Requieren pedido al proveedor" : "Todo por encima del mínimo"}</small>
              </div>
              <div className={out.length ? "nxkpi warn" : "nxkpi"}>
                <span>Agotados</span>
                <b>{out.length}</b>
                <small>{out.length ? "No se pueden vender hasta reponerlos" : "Nada agotado"}</small>
              </div>
            </div>
          )}

          <NxPanel
            title="Existencias por producto"
            actions={
              <>
                <Link href="/conteo" className="nxbtn">
                  Contar con el celular
                </Link>
                <Link href="/inventario/movimientos" className="nxbtn">
                  Movimientos
                </Link>
                {can("inventory:adjust") && (
                  <Link href="/inventario/ajustes" className="nxbtn">
                    Pérdidas y sobrantes
                  </Link>
                )}
              </>
            }
          >
            {filters}
            {categoryChips}
            <div className="mxchips" role="group" aria-label="Estado">
              {(
                [
                  ["", "Todos"],
                  ["BAJO", "Stock bajo"],
                  ["AGOTADO", "Agotados"],
                  ["OK", "OK"],
                ] as const
              ).map(([v, l]) => (
                <button
                  key={v || "todos"}
                  type="button"
                  className={status === v ? "on" : undefined}
                  aria-pressed={status === v}
                  onClick={() => setStatus(v)}
                >
                  {l}
                </button>
              ))}
            </div>
            <NxTable
              cols={7}
              head={
                <>
                  <th>Producto</th>
                  <th>Código</th>
                  <th className="num">Disponible</th>
                  <th className="num">Mínimo</th>
                  <th>Estado</th>
                  {hasCost && <th className="num">Valor a costo</th>}
                  <th />
                </>
              }
              isEmpty={rows.length === 0}
              empty={emptyText}
            >
              {rows.map((i) => {
                const st = STATUS[i.status];
                return (
                  <tr key={i.product_id}>
                    <td>
                      <Link href={`/inventario/producto/${i.product_id}`} className="mxname">
                        {i.name}
                      </Link>
                      {i.category && <small className="mxsub">{i.category}</small>}
                    </td>
                    <td>{i.barcode ?? i.sku ?? "—"}</td>
                    <td className="num">
                      {qtyWithUnit(i.available, i.unit)}
                      {Number(i.reserved) > 0 && <small className="mxsub">{formatQty(i.reserved)} reservadas</small>}
                    </td>
                    <td className="num">
                      <button
                        type="button"
                        className="mxlinkbtn"
                        onClick={() => setEditing({ item: i, mode: "MINIMO" })}
                        title="Cambiar punto de reorden"
                      >
                        {formatQty(i.min_qty)}
                      </button>
                    </td>
                    <td>
                      <span className={st.badge}>{st.label}</span>
                    </td>
                    {hasCost && (
                      <td className="num">
                        {i.cost_price ? formatCOP(Number(i.on_hand) * Number(i.cost_price)) : "—"}
                      </td>
                    )}
                    <td>
                      <div className="mxrowactions">
                        <button type="button" onClick={() => setEditing({ item: i, mode: "CONTEO" })}>
                          Ajustar
                        </button>
                        <button
                          type="button"
                          className={i.status !== "OK" ? "primary" : undefined}
                          onClick={() => setEditing({ item: i, mode: "ENTRADA" })}
                        >
                          Entrada
                        </button>
                        <button type="button" onClick={() => setMoving(i)} disabled={Number(i.available) <= 0}>
                          Trasladar
                        </button>
                        <button
                          type="button"
                          onClick={() => router.push(`/inventario/movimientos?producto=${i.product_id}`)}
                        >
                          Kardex
                        </button>
                      </div>
                    </td>
                  </tr>
                );
              })}
            </NxTable>
            {count}
          </NxPanel>
        </>
      ) : (
        <NxPanel title={food ? "Platos del menú" : "Catálogo de productos"}>
          {filters}
          {categoryChips}
          <NxTable
            cols={6}
            head={
              <>
                <th>Producto</th>
                <th>Código</th>
                <th>Existencias</th>
                <th>Costo</th>
                <th>Precio</th>
                <th />
              </>
            }
            isEmpty={rows.length === 0}
            empty={emptyText}
          >
            {rows.map((i) => (
              <tr key={i.product_id}>
                <td>
                  <Link href={`/inventario/producto/${i.product_id}`} className="mxname">
                    {i.name}
                  </Link>
                  {i.archived && (
                    <>
                      {" "}
                      <span className="mxbadge">Archivado</span>
                    </>
                  )}
                  {i.kind && i.kind !== "FISICO" && (
                    <>
                      {" "}
                      <span className="mxbadge">{i.kind === "SERVICIO" ? "Servicio" : "Preparado"}</span>
                    </>
                  )}
                  {i.usage && i.usage !== "VENTA" && (
                    <>
                      {" "}
                      <span className="mxbadge">{i.usage === "INSUMO" ? "Insumo" : "Uso interno"}</span>
                    </>
                  )}
                </td>
                <td>{i.barcode ?? i.sku ?? "—"}</td>
                <td className={i.status === "OK" ? undefined : i.status === "AGOTADO" ? "mxstock bad" : "mxstock warn"}>
                  {qtyWithUnit(i.available, i.unit)}
                </td>
                <td>{i.cost_price ? formatCOP(Number(i.cost_price)) : "—"}</td>
                <td>{i.price ? formatCOP(Number(i.price)) : "—"}</td>
                <td>
                  <div className="mxrowactions">
                    <button type="button" onClick={() => setProductModal({ open: true, product: i })}>
                      Editar
                    </button>
                    <button type="button" onClick={() => setTierPricingItem(i)} title="Precios por tarifa y presentación">
                      Tarifas
                    </button>
                  </div>
                </td>
              </tr>
            ))}
          </NxTable>
          {count}
        </NxPanel>
      )}

      <StockDialog
        item={editing?.item ?? null}
        initialMode={editing?.mode ?? "CONTEO"}
        branchId={branch.id}
        onClose={() => setEditing(null)}
        onSaved={saved}
      />
      <TransferDialog
        item={moving}
        from={branch}
        destinations={destinations}
        onClose={() => setMoving(null)}
        onSaved={saved}
      />
      <TierPricesDialog item={tierPricingItem} onClose={() => setTierPricingItem(null)} onSaved={saved} />

      <NxDialog
        open={showAlerts}
        title={`Alertas de inventario (${alerts.length})`}
        onClose={() => setShowAlerts(false)}
        wide
        footer={
          <button type="button" className="primary" onClick={() => setShowAlerts(false)}>
            Cerrar
          </button>
        }
      >
        <div className="mxtable mxwide">
          <table>
            <thead>
              <tr>
                <th>Producto</th>
                <th>Bodega</th>
                <th>Alerta</th>
                <th className="num">Cantidad</th>
              </tr>
            </thead>
            <tbody>
              {alerts.length === 0 ? (
                <tr>
                  <td colSpan={4} className="mxempty">
                    No hay alertas abiertas.
                  </td>
                </tr>
              ) : (
                alerts.map((alert) => (
                  <tr key={alert.id}>
                    <td>
                      {alert.product_name}
                      {alert.sku && <small className="mxsub">SKU: {alert.sku}</small>}
                    </td>
                    <td>{alert.location_name}</td>
                    <td>
                      <span className={alert.kind === "NEGATIVO" ? "mxbadge bad" : "mxbadge warn"}>
                        {alert.kind === "NEGATIVO" ? "Stock negativo" : "Stock bajo"}
                      </span>
                    </td>
                    <td className="num">{formatQty(alert.qty)}</td>
                  </tr>
                ))
              )}
            </tbody>
          </table>
        </div>
      </NxDialog>

      <ProductFormDialog
        open={productModal.open}
        onOpenChange={(open) => setProductModal((prev) => ({ ...prev, open }))}
        product={productModal.product}
        branchId={branch.id}
        onSaved={saved}
      />
    </NxPage>
  );
}

/** CSV con BOM y punto y coma: Excel en español lo abre con columnas y tildes bien. */
function exportCsv(rows: StockLevel[], branchName: string) {
  const hasCost = rows.some((r) => r.cost_price !== null);
  const header = [
    "Producto",
    "SKU",
    "Código de barras",
    "Categoría",
    "Precio venta",
    ...(hasCost ? ["Costo"] : []),
    "Existencia",
    "Reservado",
    "Disponible",
    "Mínimo",
    "Estado",
    ...(hasCost ? ["Valor a costo"] : []),
  ];
  const esc = (v: string | number | null) => `"${String(v ?? "").replace(/"/g, '""')}"`;
  const num = (v: string | number | null) => String(Number(v ?? 0)).replace(".", ",");
  const lines = rows.map((r) =>
    [
      esc(r.name),
      esc(r.sku),
      esc(r.barcode),
      esc(r.category),
      num(r.price),
      ...(hasCost ? [num(r.cost_price)] : []),
      num(r.on_hand),
      num(r.reserved),
      num(r.available),
      num(r.min_qty),
      esc(STATUS[r.status].label),
      ...(hasCost ? [num(Number(r.on_hand) * Number(r.cost_price ?? 0))] : []),
    ].join(";"),
  );
  const blob = new Blob(["﻿" + [header.map(esc).join(";"), ...lines].join("\r\n")], {
    type: "text/csv;charset=utf-8",
  });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = `inventario-${branchName.toLowerCase().replace(/\s+/g, "-")}-${new Date().toISOString().slice(0, 10)}.csv`;
  a.click();
  URL.revokeObjectURL(url);
}
