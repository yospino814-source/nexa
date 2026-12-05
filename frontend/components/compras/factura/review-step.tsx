"use client";

import Link from "next/link";
import { useMemo, useRef, useState } from "react";

import {
  api,
  friendlyError,
  type ConfirmSupplierDocumentRequest,
  type ConfirmSupplierDocumentResponse,
  type SupplierDocumentDetail,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP, formatQty } from "@/lib/format";

import { DocThumb } from "./doc-thumb";
import { factorOf, isMissingProduct, isPending, lineTotalOf, makeDraft, unitsOf, type LineDraft } from "./draft";
import { formatIssueDate } from "./labels";
import { LineCard } from "./line-card";

type SupplierChoice =
  | { mode: "known" }
  | { mode: "existing"; supplierId: string }
  | { mode: "new"; name: string; nit: string; personType: "NATURAL" | "JURIDICA" };

/** NIT de empresa (8xx o 9xx de 9 dígitos) → jurídica; cédula → natural. */
function guessPersonType(nit: string | null): "NATURAL" | "JURIDICA" {
  const digits = (nit ?? "").replace(/\D/g, "");
  return /^[89]\d{8}/.test(digits) ? "JURIDICA" : "NATURAL";
}

const sameNit = (a: string | null | undefined, b: string | null | undefined) => {
  const clean = (s: string | null | undefined) => (s ?? "").split("-")[0].replace(/\D/g, "");
  return clean(a) !== "" && clean(a) === clean(b);
};

/** Paso 3: revisión de la factura leída, pensada primero para el celular. */
export function ReviewStep({
  doc,
  onConfirmed,
  onDiscard,
  discarding,
}: {
  doc: SupplierDocumentDetail;
  onConfirmed: (res: ConfirmSupplierDocumentResponse) => void;
  onDiscard: () => void;
  discarding: boolean;
}) {
  const canSeeCosts = doc.can_see_costs;
  const [drafts, setDrafts] = useState<LineDraft[]>(() => doc.lines.map(makeDraft));
  const [active, setActive] = useState<string | null>(null);
  const [confirmId] = useState(() => crypto.randomUUID());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const cards = useRef(new Map<string, HTMLElement>());

  const { data: suppliers } = useApi(() => api.suppliers.list(), doc.supplier_id ? "known" : "suppliers");
  const [supplier, setSupplier] = useState<SupplierChoice>(() =>
    doc.supplier_id
      ? { mode: "known" }
      : {
          mode: "new",
          name: doc.supplier_name ?? doc.supplier_name_raw ?? "",
          nit: doc.supplier_nit ?? "",
          personType: guessPersonType(doc.supplier_nit),
        },
  );
  // Si el NIT leído ya es de un proveedor guardado, se ofrece ese.
  const nitMatch = useMemo(
    () => (doc.supplier_id ? null : (suppliers ?? []).find((s) => sameNit(s.tax_id, doc.supplier_nit)) ?? null),
    [suppliers, doc.supplier_id, doc.supplier_nit],
  );

  const kept = drafts.filter((d) => !d.removed);
  const missing = drafts.filter(isMissingProduct).length;
  const pendingIds = drafts.filter((d) => isPending(d, canSeeCosts)).map((d) => d.line.id);
  const units = kept.reduce((s, d) => s + unitsOf(d), 0);

  const sum = canSeeCosts ? kept.reduce((s, d) => s + (lineTotalOf(d) ?? 0), 0) : null;
  const invoiceTotal = doc.total != null ? Number(doc.total) : null;
  const squared = sum != null && invoiceTotal != null ? Math.abs(sum - invoiceTotal) <= 100 : null;

  const supplierOk =
    supplier.mode === "known" ||
    (supplier.mode === "existing" && supplier.supplierId !== "") ||
    (supplier.mode === "new" && supplier.name.trim().length >= 2);
  const duplicatePurchase = doc.checks.duplicate_purchase_id;

  const blockers: string[] = [];
  if (missing > 0) blockers.push(missing === 1 ? "Falta elegir 1 producto." : `Faltan elegir ${missing} productos.`);
  if (kept.length === 0) blockers.push("Quitaste todas las líneas.");
  if (!supplierOk) blockers.push("Elegí el proveedor.");
  if (duplicatePurchase) blockers.push("Esta factura ya entró antes.");
  if (kept.some((d) => !(Number(d.qty) > 0))) blockers.push("Hay cantidades en cero.");

  function update(next: LineDraft) {
    setDrafts((prev) => prev.map((d) => (d.line.id === next.line.id ? next : d)));
  }

  function goNextPending() {
    if (pendingIds.length === 0) return;
    const from = active ? pendingIds.indexOf(active) : -1;
    const id = pendingIds[(from + 1) % pendingIds.length];
    setActive(id);
    const el = cards.current.get(id);
    el?.scrollIntoView({ behavior: "smooth", block: "center" });
    el?.focus({ preventScroll: true });
  }

  async function confirm() {
    setBusy(true);
    setError(null);
    const body: ConfirmSupplierDocumentRequest = {
      id: confirmId,
      supplier:
        supplier.mode === "known"
          ? { supplier_id: doc.supplier_id as string }
          : supplier.mode === "existing"
            ? { supplier_id: supplier.supplierId }
            : {
                new: {
                  name: supplier.name.trim(),
                  nit: supplier.nit.trim() || null,
                  person_type: supplier.personType,
                },
              },
      lines: kept.map((d) => ({
        line_id: d.line.id,
        product_id: d.product?.id ?? null,
        new_product: d.newProduct
          ? {
              name: d.newProduct.name,
              barcode: d.newProduct.barcode || null,
              sale_price: d.newProduct.sale_price ? `${d.newProduct.sale_price}.00` : null,
            }
          : null,
        qty: String(Number(d.qty)),
        pack_factor: String(factorOf(d)),
        unit_cost: canSeeCosts ? d.line.unit_cost : null,
        lot_code: d.lot.trim() || null,
        expires_at: d.expires || null,
      })),
    };
    try {
      onConfirmed(await api.purchases.documents.confirm(doc.id, body));
    } catch (e) {
      setError(friendlyError(e));
      setBusy(false);
    }
  }

  const issue = formatIssueDate(doc.issue_date);

  return (
    <div className="fcreview">
      {/* Cabecera de la factura */}
      <section className="mxpanel fchead">
        <DocThumb docId={doc.id} pages={doc.pages} />
        <div className="fcheadinfo">
          <div className="fcsupplier">
            <b>{doc.supplier_id ? doc.supplier_name : (doc.supplier_name ?? "Proveedor sin nombre")}</b>
            {!doc.supplier_id && <span className="nxtag violet">Nuevo</span>}
          </div>
          <small>
            {[
              doc.supplier_nit ? `NIT ${doc.supplier_nit}${doc.checks.nit_valid === false ? " (revisalo)" : ""}` : null,
              doc.invoice_number ? `Factura ${doc.invoice_number}` : null,
              issue,
            ]
              .filter(Boolean)
              .join(" · ")}
          </small>
          {doc.source === "XML" && <span className="nxtag green">Leída del XML de la DIAN</span>}
        </div>
        {canSeeCosts && sum != null && (
          <div className={`fcsquare${squared === false ? " bad" : squared ? " ok" : ""}`}>
            <span>
              Suma <b>{formatCOP(sum)}</b>
            </span>
            {invoiceTotal != null && (
              <span>
                Factura <b>{formatCOP(invoiceTotal)}</b>
              </span>
            )}
            {squared === false && invoiceTotal != null && (
              <small>No cuadra por {formatCOP(Math.abs(sum - invoiceTotal))}. Revisá cantidades.</small>
            )}
            {squared && <small>Cuadra con la factura.</small>}
          </div>
        )}
      </section>

      {/* Avisos */}
      {doc.duplicate_of && (
        <p className="mxnotice warn">Esta factura ya se había subido. Seguís con la misma, no se crea otra.</p>
      )}
      {duplicatePurchase && (
        <p className="mxnotice bad">
          <span>
            Ya hay una compra con este proveedor y este número de factura.
            <small>
              <Link className="mxlink" href={`/compras?detail=${duplicatePurchase}`}>
                Ver la compra
              </Link>
            </small>
          </span>
        </p>
      )}
      {doc.checks.date_ok === false && (
        <p className="mxnotice warn">La fecha de la factura es rara (futura o de hace más de 4 meses). Revisala.</p>
      )}
      {doc.warnings.map((w) => (
        <p key={w} className="mxnotice warn">
          {w}
        </p>
      ))}

      {/* Proveedor sin reconocer */}
      {!doc.supplier_id && (
        <section className="mxpanel">
          <h2>¿Quién es el proveedor?</h2>
          <div className="fcseg fcsegwide" role="radiogroup" aria-label="Proveedor">
            <button
              type="button"
              role="radio"
              aria-checked={supplier.mode === "new"}
              className={supplier.mode === "new" ? "on" : undefined}
              onClick={() =>
                setSupplier({
                  mode: "new",
                  name: doc.supplier_name ?? doc.supplier_name_raw ?? "",
                  nit: doc.supplier_nit ?? "",
                  personType: guessPersonType(doc.supplier_nit),
                })
              }
            >
              Crear proveedor nuevo
            </button>
            <button
              type="button"
              role="radio"
              aria-checked={supplier.mode === "existing"}
              className={supplier.mode === "existing" ? "on" : undefined}
              onClick={() => setSupplier({ mode: "existing", supplierId: nitMatch?.id ?? "" })}
            >
              Ya lo tengo guardado
            </button>
          </div>
          {nitMatch && supplier.mode === "new" && (
            <p className="mxnotice">
              <span>
                El NIT coincide con «{nitMatch.name}».{" "}
                <button
                  type="button"
                  className="mxlinkbtn"
                  onClick={() => setSupplier({ mode: "existing", supplierId: nitMatch.id })}
                >
                  Usar ese
                </button>
              </span>
            </p>
          )}
          {supplier.mode === "new" ? (
            <div className="fcqty">
              <label className="fcspan">
                <span>Nombre</span>
                <input value={supplier.name} onChange={(e) => setSupplier({ ...supplier, name: e.target.value })} />
              </label>
              <label>
                <span>NIT o cédula</span>
                <input value={supplier.nit} onChange={(e) => setSupplier({ ...supplier, nit: e.target.value })} />
              </label>
              <label>
                <span>Tipo de persona</span>
                <select
                  value={supplier.personType}
                  onChange={(e) =>
                    setSupplier({ ...supplier, personType: e.target.value as "NATURAL" | "JURIDICA" })
                  }
                >
                  <option value="JURIDICA">Empresa (jurídica)</option>
                  <option value="NATURAL">Persona natural</option>
                </select>
              </label>
            </div>
          ) : supplier.mode === "existing" ? (
            <div className="fcqty">
              <label className="fcspan">
                <span>Proveedor</span>
                <select
                  value={supplier.supplierId}
                  onChange={(e) => setSupplier({ mode: "existing", supplierId: e.target.value })}
                >
                  <option value="">Elegí un proveedor…</option>
                  {(suppliers ?? [])
                    .filter((s) => s.active)
                    .map((s) => (
                      <option key={s.id} value={s.id}>
                        {s.name}
                        {s.tax_id ? ` · ${s.tax_id}` : ""}
                      </option>
                    ))}
                </select>
              </label>
            </div>
          ) : null}
        </section>
      )}

      {/* Líneas */}
      <div className="fclisthead">
        <h2>
          {kept.length === 1 ? "1 producto" : `${kept.length} productos`} · {formatQty(units)} und
        </h2>
        {pendingIds.length > 0 && (
          <button type="button" className="nxbtn" onClick={goNextPending}>
            Siguiente pendiente ({pendingIds.length})
          </button>
        )}
      </div>
      <div className="fclines">
        {drafts.map((d) => (
          <LineCard
            key={d.line.id}
            ref={(el) => {
              if (el) cards.current.set(d.line.id, el);
              else cards.current.delete(d.line.id);
            }}
            draft={d}
            branchId={doc.branch_id}
            canSeeCosts={canSeeCosts}
            active={active === d.line.id}
            onChange={update}
          />
        ))}
      </div>

      {error && (
        <p className="mxnotice bad" role="alert">
          {error}
        </p>
      )}

      {/* Barra fija para confirmar */}
      <div className="stickySave fcbar">
        <span>{blockers.length > 0 ? blockers.join(" ") : `Van a entrar ${formatQty(units)} unidades al inventario.`}</span>
        <div className="setactions">
          <button type="button" className="mxdanger" onClick={onDiscard} disabled={busy || discarding}>
            {discarding ? "Descartando…" : "Descartar"}
          </button>
          <button type="button" className="primary" onClick={confirm} disabled={busy || blockers.length > 0}>
            {busy ? "Guardando…" : "Confirmar entrada"}
          </button>
        </div>
      </div>
    </div>
  );
}
