"use client";

import { forwardRef, useEffect, useState } from "react";

import { NxIcon } from "@/components/nexa/nx";
import { api, type ProductRow } from "@/lib/api";
import { formatCOP, formatQty } from "@/lib/format";

import {
  chipOf,
  factorOf,
  isPending,
  lineTotalOf,
  niceName,
  openDoubts,
  packWords,
  unitsOf,
  type LineDraft,
} from "./draft";
import { roundPct } from "./labels";

/** Buscador de productos del catálogo para asignar o cambiar el de una línea. */
function ProductSearch({
  branchId,
  initial,
  onPick,
  onCancel,
}: {
  branchId: string;
  initial: string;
  onPick: (p: { id: string; name: string }) => void;
  onCancel?: () => void;
}) {
  const [q, setQ] = useState(initial);
  const [rows, setRows] = useState<ProductRow[] | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    const term = q.trim();
    if (term.length < 2) return;
    let alive = true;
    const t = setTimeout(() => {
      api.products
        .list({ branch_id: branchId, q: term, page_size: 8, archived: false })
        .then((res) => {
          if (!alive) return;
          // El filtro local cubre el modo demo, que devuelve todo el catálogo.
          const needle = term.toLowerCase();
          const words = needle.split(/\s+/).filter((w) => w.length > 1);
          const hits = res.items.filter((p) => {
            const hay = `${p.name} ${p.sku ?? ""} ${p.barcode ?? ""}`.toLowerCase();
            return hay.includes(needle) || words.every((w) => hay.includes(w));
          });
          setRows(hits.slice(0, 8));
          setFailed(false);
        })
        .catch(() => alive && setFailed(true));
    }, 250);
    return () => {
      alive = false;
      clearTimeout(t);
    };
  }, [q, branchId]);

  const short = q.trim().length < 2;

  return (
    <div className="fcsearch">
      <div className="mxsearch">
        <input
          type="search"
          autoFocus
          aria-label="Buscar producto"
          placeholder="Busca por nombre, código o barras…"
          value={q}
          onChange={(e) => setQ(e.target.value)}
        />
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Cancelar
          </button>
        )}
      </div>
      {failed && <p className="mxerror">No se pudo buscar. Prueba de nuevo.</p>}
      {!short && rows && rows.length === 0 && <p className="fcmuted">No hay productos con «{q.trim()}».</p>}
      {!short && rows && rows.length > 0 && (
        <ul className="fcresults">
          {rows.map((p) => (
            <li key={p.id}>
              <button type="button" onClick={() => onPick({ id: p.id, name: p.name })}>
                <b>{p.name}</b>
                <small>{[p.sku, p.barcode].filter(Boolean).join(" · ")}</small>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

type Props = {
  draft: LineDraft;
  branchId: string;
  canSeeCosts: boolean;
  active: boolean;
  onChange: (next: LineDraft) => void;
};

/** Tarjeta de una línea de la factura: producto, cantidad, presentación y costos. */
export const LineCard = forwardRef<HTMLElement, Props>(function LineCard(
  { draft, branchId, canSeeCosts, active, onChange },
  ref,
) {
  const { line } = draft;
  const [mode, setMode] = useState<"view" | "search" | "create">(
    !line.product_id && line.suggestions.length === 0 ? "create" : "view",
  );
  const [more, setMore] = useState(false);
  const chip = chipOf(draft, canSeeCosts);
  const doubts = openDoubts(draft, canSeeCosts);
  const pending = isPending(draft, canSeeCosts);
  const [one, many] = packWords(line.unit_raw);
  const qtyN = Number(draft.qty) || 0;
  const total = lineTotalOf(draft);
  const doubt = (f: string) => (doubts.includes(f) ? " fcdoubt" : "");

  const set = (patch: Partial<LineDraft>) => onChange({ ...draft, ...patch });
  const resolve = (...fields: string[]) => [...new Set([...draft.resolved, ...fields])];

  if (draft.removed) {
    return (
      <article ref={ref} className="fcline removed" data-line={line.id}>
        <div className="fclinehead">
          <span className="fcraw">{line.raw_description}</span>
          <button type="button" className="mxlinkbtn" onClick={() => set({ removed: false })}>
            Volver a poner
          </button>
        </div>
        <p className="fcmuted">Quitada: no va a entrar al inventario.</p>
      </article>
    );
  }

  const alert = canSeeCosts ? line.cost_alert : null;
  const alertPct = roundPct(alert?.change_pct ?? null);
  const alertMargin = roundPct(alert?.new_margin_pct ?? null);

  return (
    <article
      ref={ref}
      className={`fcline${pending ? " pending" : ""}${active ? " active" : ""}`}
      data-line={line.id}
      tabIndex={-1}
    >
      <div className="fclinehead">
        {chip && <span className={`nxtag ${chip.tone}`}>{chip.label}</span>}
        <span className={`fcraw${doubt("raw_description")}`} title="Lo que dice la factura">
          {line.raw_description}
        </span>
        <button
          type="button"
          className="fcicon"
          aria-label="Quitar esta línea"
          title="Quitar esta línea"
          onClick={() => set({ removed: true })}
        >
          <NxIcon name="trash" size={16} />
        </button>
      </div>

      {/* Producto asignado */}
      <div className="fcprod">
        {draft.product && mode === "view" && (
          <div className="fcassigned">
            <span>
              <b>{draft.product.name}</b>
              {line.raw_barcode && <small>Barras {line.raw_barcode}</small>}
            </span>
            <button type="button" className="mxlinkbtn" onClick={() => setMode("search")}>
              Cambiar
            </button>
          </div>
        )}
        {draft.newProduct && mode === "view" && (
          <div className="fcassigned">
            <span>
              <b>{draft.newProduct.name}</b>
              <small>Producto nuevo{draft.newProduct.barcode ? ` · barras ${draft.newProduct.barcode}` : ""}</small>
            </span>
            <button type="button" className="mxlinkbtn" onClick={() => setMode("create")}>
              Editar
            </button>
          </div>
        )}
        {!draft.product && !draft.newProduct && mode === "view" && (
          <>
            {line.suggestions.length > 0 && (
              <>
                <p className="fcask">¿Es alguno de estos?</p>
                <div className="fcsugs">
                  {line.suggestions.map((s) => (
                    <button
                      key={s.product_id}
                      type="button"
                      onClick={() => set({ product: { id: s.product_id, name: s.name }, manual: true, newProduct: null })}
                    >
                      {s.name}
                    </button>
                  ))}
                </div>
              </>
            )}
            <div className="fcrow">
              <button type="button" className="nxbtn" onClick={() => setMode("search")}>
                Buscar producto
              </button>
              <button type="button" className="nxbtn" onClick={() => setMode("create")}>
                Crear producto
              </button>
            </div>
          </>
        )}
        {mode === "search" && (
          <ProductSearch
            branchId={branchId}
            initial={draft.product?.name ?? niceName(line.raw_description).split(" ").slice(0, 2).join(" ")}
            onPick={(p) => {
              set({ product: p, manual: true, newProduct: null, resolved: resolve("product", "raw_description") });
              setMode("view");
            }}
            onCancel={() => setMode("view")}
          />
        )}
        {mode === "create" && (
          <NewProductForm
            initial={
              draft.newProduct ?? { name: niceName(line.raw_description), barcode: line.raw_barcode ?? "", sale_price: "" }
            }
            onSave={(np) => {
              set({ newProduct: np, product: null, manual: false, resolved: resolve("product", "raw_description") });
              setMode("view");
            }}
            onSearch={() => setMode("search")}
            onCancel={draft.newProduct || line.suggestions.length > 0 ? () => setMode("view") : undefined}
          />
        )}
      </div>

      {/* Cantidad y presentación */}
      <div className="fcqty">
        <label className={doubt("qty").trim()}>
          <span>Cantidad</span>
          <input
            type="number"
            inputMode="decimal"
            min="0"
            step="any"
            value={draft.qty}
            onChange={(e) => set({ qty: e.target.value, resolved: resolve("qty") })}
          />
        </label>
        <div className={`fcpack${doubt("pack_factor")}${doubt("unit_raw")}`} role="group" aria-label="Presentación">
          <span>Viene por</span>
          <div className="fcseg">
            <button
              type="button"
              className={draft.packMode === "CAJA" ? "on" : undefined}
              aria-pressed={draft.packMode === "CAJA"}
              onClick={() => set({ packMode: "CAJA", resolved: resolve("pack_factor", "unit_raw") })}
            >
              {one[0].toUpperCase() + one.slice(1)} ×
            </button>
            <input
              type="number"
              inputMode="numeric"
              min="1"
              aria-label={`Unidades por ${one}`}
              value={draft.packMode === "CAJA" ? draft.packFactor : ""}
              placeholder="12"
              onFocus={() => draft.packMode !== "CAJA" && set({ packMode: "CAJA" })}
              onChange={(e) =>
                set({ packMode: "CAJA", packFactor: e.target.value, resolved: resolve("pack_factor", "unit_raw") })
              }
            />
            <button
              type="button"
              className={draft.packMode === "UNIDAD" ? "on" : undefined}
              aria-pressed={draft.packMode === "UNIDAD"}
              onClick={() => set({ packMode: "UNIDAD", resolved: resolve("pack_factor", "unit_raw") })}
            >
              Unidad
            </button>
          </div>
        </div>
      </div>
      <p className="fcunits">
        {draft.packMode === "CAJA"
          ? `${formatQty(qtyN)} ${qtyN === 1 ? one : many} × ${formatQty(factorOf(draft))} = `
          : ""}
        <b>{formatQty(unitsOf(draft))} und</b>
      </p>

      {/* Costos: solo con costs:read */}
      {canSeeCosts && line.unit_cost != null && (
        <div className={`fccost${doubt("unit_cost")}${doubt("line_total")}`}>
          <span>
            Costo {draft.packMode === "CAJA" ? one : "unidad"} <b>{formatCOP(Number(line.unit_cost))}</b>
            {draft.packMode === "CAJA" && (
              <small> · {formatCOP(Number(line.unit_cost) / factorOf(draft))} c/u</small>
            )}
          </span>
          {total != null && (
            <span>
              Total <b>{formatCOP(total)}</b>
            </span>
          )}
        </div>
      )}
      {alert && alertPct && (
        <p className={`fcalert${Number(alert.new_margin_pct ?? 100) < 15 ? " bad" : ""}`}>
          {Number(alert.change_pct) >= 0 ? "Subió" : "Bajó"} {Math.abs(Number(alertPct))} %
          {alertMargin != null ? `: margen queda en ${alertMargin} %` : ""}
          {alert.avg_cost && (
            <small>
              Antes {formatCOP(Number(alert.avg_cost))} c/u, ahora {formatCOP(Number(alert.new_unit_cost))}
              {alert.sale_price ? ` · lo vendes a ${formatCOP(Number(alert.sale_price))} sin IVA` : ""}
            </small>
          )}
        </p>
      )}

      {doubts.length > 0 && (
        <div className="fcdoubtbar">
          <span>Lo amarillo se leyó con dudas. Comparalo con la factura.</span>
          <button type="button" className="mxlinkbtn" onClick={() => set({ resolved: resolve(...doubts) })}>
            Está bien
          </button>
        </div>
      )}

      {/* Lote y vencimiento, plegados */}
      <details className="fcmore" open={more} onToggle={(e) => setMore((e.target as HTMLDetailsElement).open)}>
        <summary>Lote y vencimiento {draft.lot || draft.expires ? "· listo" : "(opcional)"}</summary>
        <div className="fcqty">
          <label>
            <span>Lote</span>
            <input value={draft.lot} onChange={(e) => set({ lot: e.target.value })} placeholder="Ej. L2389" />
          </label>
          <label>
            <span>Vence</span>
            <input type="date" value={draft.expires} onChange={(e) => set({ expires: e.target.value })} />
          </label>
        </div>
      </details>
    </article>
  );
});

function NewProductForm({
  initial,
  onSave,
  onSearch,
  onCancel,
}: {
  initial: { name: string; barcode: string; sale_price: string };
  onSave: (p: { name: string; barcode: string; sale_price: string }) => void;
  onSearch: () => void;
  onCancel?: () => void;
}) {
  const [name, setName] = useState(initial.name);
  const [barcode, setBarcode] = useState(initial.barcode);
  const [price, setPrice] = useState(initial.sale_price);

  return (
    <div className="fcnew">
      <p className="fcask">No está en tu inventario. Crealo aquí:</p>
      <div className="fcqty">
        <label className="fcspan">
          <span>Nombre</span>
          <input value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label>
          <span>Código de barras</span>
          <input inputMode="numeric" value={barcode} onChange={(e) => setBarcode(e.target.value)} />
        </label>
        <label>
          <span>Precio de venta sin IVA (opcional)</span>
          <input inputMode="numeric" value={price} onChange={(e) => setPrice(e.target.value.replace(/[^\d]/g, ""))} />
        </label>
      </div>
      <div className="fcrow">
        <button
          type="button"
          className="nxbtn primary"
          disabled={name.trim().length < 2}
          onClick={() => onSave({ name: name.trim(), barcode: barcode.trim(), sale_price: price })}
        >
          Usar este producto
        </button>
        <button type="button" className="nxbtn" onClick={onSearch}>
          Ya lo tengo: buscar
        </button>
        {onCancel && (
          <button type="button" className="mxlinkbtn" onClick={onCancel}>
            Cancelar
          </button>
        )}
      </div>
    </div>
  );
}
