"use client";

import { useState } from "react";
import Link from "next/link";
import { NxIcon } from "@/components/nexa/nx";
import type { StockLevel } from "@/lib/api";
import { formatQty } from "@/lib/format";
import { useSession } from "@/lib/stores/session";

export type CountSessionRecord = {
  system: number;
  counted: number;
  adjusted: boolean;
};

type Filter = "TODOS" | "SIN_CONTAR" | "DIFERENCIA" | "CONCILIADO" | "AJUSTADO";

const withUnit = (qty: number | string, unit: string | null) => `${formatQty(qty)} ${(unit || "und").toLowerCase()}`;

export function CountOverview({
  items,
  records,
  loading,
  error,
  onRegister,
  onReview,
}: {
  items: StockLevel[];
  records: Record<string, CountSessionRecord>;
  loading: boolean;
  error: string | null;
  onRegister: () => void;
  onReview: (item: StockLevel) => void;
}) {
  const businessType = useSession((state) => state.businessType);
  const branch = useSession((state) => state.branches.find((item) => item.id === state.branchId));
  const food = businessType === "RESTAURANTE";
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("TODOS");
  const [selectedId, setSelectedId] = useState<string | null>(null);

  const categories = new Set(items.map((item) => item.category ?? "Sin categoría")).size;
  const low = items.filter((item) => item.status === "BAJO" || item.status === "AGOTADO").length;
  const counted = items.filter((item) => records[item.product_id]).length;
  const rows = items.filter((item) => {
    const record = records[item.product_id];
    const text = `${item.name} ${item.sku ?? ""} ${item.barcode ?? ""}`.toLowerCase();
    if (!text.includes(query.trim().toLowerCase())) return false;
    if (filter === "SIN_CONTAR") return !record;
    if (filter === "DIFERENCIA") return !!record && record.counted !== record.system;
    if (filter === "CONCILIADO") return !!record && record.counted === record.system;
    if (filter === "AJUSTADO") return !!record && record.adjusted;
    return true;
  });
  const selected = rows.find((item) => item.product_id === selectedId) ?? rows[0] ?? null;
  const selectedRecord = selected ? records[selected.product_id] : undefined;
  const selectedDiff = selectedRecord ? selectedRecord.counted - selectedRecord.system : null;

  return (
    <div className="cooverview">
      <nav className="cocrumb" aria-label="Ruta de navegación">
        <Link href="/inventario">{food ? "Restaurante" : "Negocio"} / Inventario</Link> / Conteo de inventario
      </nav>

      <header className="cohero">
        <span className="coheroicon"><NxIcon name="box" size={26} /></span>
        <div>
          <h1>{food ? "Inventario y recetas" : "Inventario"}</h1>
          <p>Existencias reales y control por sede.</p>
        </div>
        <span className="coherobranch">{branch?.name ?? "Sede actual"}</span>
      </header>

      <div className="cokpis" aria-label="Resumen de inventario">
        <div><span>Productos físicos</span><strong>{items.length}</strong><small>Disponibles para contar</small></div>
        <div><span>Categorías</span><strong>{categories}</strong><small>Partes del inventario</small></div>
        <div><span>Existencias bajas</span><strong>{low}</strong><small>Requieren atención</small></div>
        <div><span>Contados en esta sesión</span><strong>{counted}</strong><small>Registros de este recorrido</small></div>
      </div>

      <nav className="cotabs" aria-label="Vistas de inventario">
        <Link href="/inventario">Productos y existencias</Link>
        <Link href="/inventario/movimientos">Movimientos de inventario</Link>
        <Link href="/inventario/ajustes">Pérdidas y sobrantes</Link>
        <span aria-current="page">Conteo de inventario</span>
        <Link href="/inventario/vencimientos">Lotes y vencimientos</Link>
      </nav>

      <div className="cobody">
        <section className="cotablepanel" aria-label="Conteo de inventario">
          <div className="cosectionhead">
            <div>
              <h2>Conteo de inventario</h2>
              <p>Compará las cantidades físicas con el saldo del sistema.</p>
            </div>
            <button type="button" className="coprimary" onClick={onRegister} disabled={items.length === 0}>+ Registrar conteo</button>
          </div>
          <div className="cofilters">
            <input value={query} onChange={(event) => setQuery(event.target.value)} placeholder="Buscar en esta vista..." aria-label="Buscar artículo" />
            <select value={filter} onChange={(event) => setFilter(event.target.value as Filter)} aria-label="Filtrar estado">
              <option value="TODOS">Todas</option>
              <option value="SIN_CONTAR">Sin contar</option>
              <option value="DIFERENCIA">Con diferencia</option>
              <option value="CONCILIADO">Conciliados</option>
              <option value="AJUSTADO">Ajustados</option>
            </select>
          </div>
          {loading && items.length === 0 ? <p className="coempty">Cargando artículos…</p> : error ? <p className="coempty" role="alert">{error}</p> : (
            <div className="cotablescroll">
              <table>
                <thead><tr><th>Artículo</th><th>Sistema</th><th>Conteo físico</th><th>Diferencia</th><th>Estado</th></tr></thead>
                <tbody>
                  {rows.map((item) => {
                    const record = records[item.product_id];
                    const diff = record ? record.counted - record.system : null;
                    const status = !record ? "Sin contar" : diff === 0 ? "Conciliado" : record.adjusted ? "Ajustado" : "Por revisar";
                    return (
                      <tr key={item.product_id} className={selected?.product_id === item.product_id ? "selected" : undefined}>
                        <td><button type="button" onClick={() => setSelectedId(item.product_id)}>{item.name}</button></td>
                        <td>{withUnit(record?.system ?? item.on_hand, item.unit)}</td>
                        <td>{record ? withUnit(record.counted, item.unit) : "—"}</td>
                        <td>{diff == null ? "—" : `${diff > 0 ? "+" : ""}${withUnit(diff, item.unit)}`}</td>
                        <td><span className={`costatus ${!record ? "idle" : diff === 0 ? "ok" : record.adjusted ? "adjusted" : "review"}`}>{status}</span></td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
              {rows.length === 0 && <p className="coempty">No hay artículos con ese filtro.</p>}
            </div>
          )}
          <footer className="cotablefoot"><span>{rows.length} artículos</span><span>Seleccioná una fila para ver el detalle</span></footer>
        </section>

        <aside className="codetail" aria-label="Detalle seleccionado">
          <span className="codetaillabel">Detalle seleccionado</span>
          {selected ? (
            <>
              <h2>{selected.name}</h2>
              <dl>
                <div><dt>Sistema</dt><dd>{withUnit(selectedRecord?.system ?? selected.on_hand, selected.unit)}</dd></div>
                <div><dt>Conteo físico</dt><dd>{selectedRecord ? withUnit(selectedRecord.counted, selected.unit) : "Sin registrar"}</dd></div>
                <div><dt>Diferencia</dt><dd>{selectedDiff == null ? "—" : `${selectedDiff > 0 ? "+" : ""}${withUnit(selectedDiff, selected.unit)}`}</dd></div>
                <div><dt>Estado</dt><dd>{!selectedRecord ? "Sin contar" : selectedDiff === 0 ? "Conciliado" : selectedRecord.adjusted ? "Ajustado" : "Por revisar"}</dd></div>
              </dl>
              <p className="codetailnote">Los cambios de existencias se registran en Movimientos de inventario.</p>
              <button type="button" className="coreview" onClick={() => onReview(selected)}>{selectedRecord ? "Volver a contar" : "Contar este artículo"}</button>
            </>
          ) : <p className="coempty">Seleccioná un artículo para ver su detalle.</p>}
        </aside>
      </div>
    </div>
  );
}
