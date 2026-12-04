"use client";

import { useMemo, useRef, useState } from "react";
import Link from "next/link";

import { Nexi } from "@/components/nexa/nexi";
import { NxIcon, NxPage, NxPanel, NxTable } from "@/components/nexa/nx";
import { ProductArt } from "@/components/pos/product-art";
import { api, friendlyError, type StockLevel } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP } from "@/lib/format";
import { useCurrentBranch } from "@/lib/stores/session";

type Step = "pick" | "count" | "summary" | "done";

/**
 * Conteo de inventario con el celular (vista `inv6` del diseño): se elige una
 * categoría, se cuenta producto por producto "a ciegas" (sin ver cuántas dice
 * el sistema) y al final se revisan las diferencias antes de ajustar.
 */
export function CountScreen() {
  const branch = useCurrentBranch();
  const { data: stock, loading, error } = useApi(() => api.inventory.stock(branch.id), branch.id);
  const [step, setStep] = useState<Step>("pick");
  const [category, setCategory] = useState<string | null>(null);
  const [index, setIndex] = useState(0);
  const [qty, setQty] = useState("");
  const [counted, setCounted] = useState<Record<string, number>>({});
  const [scan, setScan] = useState("");
  const [scanMsg, setScanMsg] = useState<string | null>(null);
  const [sending, setSending] = useState(false);
  const [sendError, setSendError] = useState<string | null>(null);
  const [result, setResult] = useState<{ adjusted: number; value: number } | null>(null);
  const qtyRef = useRef<HTMLInputElement>(null);

  const countable = useMemo(
    () => (stock ?? []).filter((s) => !s.archived && (s.kind ?? "FISICO") === "FISICO"),
    [stock],
  );
  const categories = useMemo(() => {
    const map = new Map<string, number>();
    for (const s of countable) map.set(s.category ?? "Sin categoría", (map.get(s.category ?? "Sin categoría") ?? 0) + 1);
    return [...map.entries()].sort((a, b) => a[0].localeCompare(b[0], "es"));
  }, [countable]);
  const list = useMemo(
    () =>
      countable
        .filter((s) => category === null || (s.category ?? "Sin categoría") === category)
        .sort((a, b) => a.name.localeCompare(b.name, "es")),
    [countable, category],
  );

  const current: StockLevel | undefined = list[index];
  const doneIds = list.filter((s) => counted[s.product_id] !== undefined);
  const progress = list.length ? (doneIds.length / list.length) * 100 : 0;

  const diffs = list
    .filter((s) => counted[s.product_id] !== undefined)
    .map((s) => {
      const system = Number(s.on_hand);
      const c = counted[s.product_id];
      const unitCost = Number(s.cost_price ?? s.price ?? 0);
      return { s, system, c, delta: c - system, value: (c - system) * unitCost };
    });
  const withDiff = diffs.filter((d) => d.delta !== 0);
  const moneyDiff = withDiff.reduce((t, d) => t + d.value, 0);

  function start(cat: string | null) {
    setCategory(cat);
    setIndex(0);
    setCounted({});
    setQty("");
    setStep("count");
  }

  function goTo(i: number) {
    const next = list[i];
    setIndex(i);
    setQty(next && counted[next.product_id] !== undefined ? String(counted[next.product_id]) : "");
    setTimeout(() => qtyRef.current?.focus(), 0);
  }

  function saveAndNext() {
    if (!current || qty.trim() === "") return;
    const n = Math.max(0, Math.round(Number(qty)));
    const next = { ...counted, [current.product_id]: n };
    setCounted(next);
    const pending = list.findIndex((s, i) => i > index && next[s.product_id] === undefined);
    const firstPending = list.findIndex((s) => next[s.product_id] === undefined);
    const target = pending >= 0 ? pending : firstPending;
    if (target < 0) setStep("summary");
    else goTo(target);
  }

  function findByCode(e: React.FormEvent) {
    e.preventDefault();
    const code = scan.trim().toLowerCase();
    if (!code) return;
    const i = list.findIndex(
      (s) => s.barcode?.toLowerCase() === code || s.sku?.toLowerCase() === code || s.name.toLowerCase().includes(code),
    );
    if (i < 0) {
      setScanMsg(`No está en esta categoría: ${scan.trim()}`);
      return;
    }
    setScanMsg(null);
    setScan("");
    goTo(i);
  }

  async function send() {
    setSending(true);
    setSendError(null);
    try {
      for (const d of withDiff) {
        await api.inventory.count(branch.id, d.s.product_id, String(d.c), `Conteo físico${category ? ` · ${category}` : ""}`);
      }
      setResult({ adjusted: withDiff.length, value: moneyDiff });
      setStep("done");
    } catch (e) {
      setSendError(friendlyError(e));
    } finally {
      setSending(false);
    }
  }

  const addQty = (n: number) => setQty(String(Math.max(0, Number(qty || 0) + n)));

  return (
    <div className="cntscreen">
      <NxPage
        title={step === "pick" ? "Conteo físico" : (category ?? "Todo el inventario")}
        subtitle={
          step === "pick"
            ? "Contá por nevera o estante, sin mirar lo que dice el sistema."
            : `Conteo físico · ${doneIds.length} de ${list.length} contados`
        }
        actions={
          <Link href="/inventario" className="nxbtn">
            Salir del conteo
          </Link>
        }
      >
        {step !== "pick" && step !== "done" && (
          <div
            className="cntprogress"
            role="progressbar"
            aria-label="Avance del conteo"
            aria-valuemin={0}
            aria-valuemax={list.length}
            aria-valuenow={doneIds.length}
          >
            <span style={{ width: `${progress}%` }} />
          </div>
        )}

        {loading && !stock ? (
          <NxPanel>
            <p className="mxempty">Cargando productos…</p>
          </NxPanel>
        ) : error ? (
          <NxPanel>
            <p className="mxerror">{friendlyError(error)}</p>
          </NxPanel>
        ) : step === "pick" ? (
          <>
            <NxPanel title="¿Qué vas a contar?">
              <p className="cnthint">Elegí una parte. Es mejor contar por nevera o estante que todo de una.</p>
              <NxTable
                head={[<th key="c">Categoría</th>, <th key="n" className="num">Productos</th>, <th key="a" className="num" aria-label="Acción" />]}
                isEmpty={categories.length === 0}
                empty="Todavía no hay productos para contar."
              >
                {categories.map(([cat, n]) => (
                  <tr key={cat}>
                    <td>
                      <b>{cat}</b>
                    </td>
                    <td className="num">
                      {n} {n === 1 ? "producto" : "productos"}
                    </td>
                    <td className="num">
                      <button type="button" onClick={() => start(cat)}>
                        Contar
                      </button>
                    </td>
                  </tr>
                ))}
              </NxTable>
              {countable.length > 0 && (
                <div className="cntactions">
                  <button type="button" className="primary" onClick={() => start(null)}>
                    Contar todo el inventario ({countable.length})
                  </button>
                </div>
              )}
            </NxPanel>
            <NexiNote expr="happy">
              Contá sin mirar el sistema: no te mostramos cuántas debería haber, así el número es el real.
            </NexiNote>
          </>
        ) : step === "count" && current ? (
          <>
            <NxPanel className="cntcard">
              <div className="cntart">
                <ProductArt name={current.name} category={current.category} height={120} />
              </div>
              <h2>{current.name}</h2>
              <p className="cnthint">
                {[current.barcode && `Código ${current.barcode}`, current.unit && `se cuenta en ${current.unit.toLowerCase()}`]
                  .filter(Boolean)
                  .join(" · ") || "Contá las unidades"}
              </p>
              <div className="cntstepper">
                <button type="button" aria-label="Quitar una" onClick={() => addQty(-1)}>
                  <NxIcon name="minus" size={24} />
                </button>
                <label>
                  <span className="cntsr">Cantidad contada</span>
                  <input
                    ref={qtyRef}
                    autoFocus
                    inputMode="numeric"
                    value={qty}
                    onChange={(e) => setQty(e.target.value.replace(/\D/g, "").slice(0, 6))}
                    onKeyDown={(e) => e.key === "Enter" && saveAndNext()}
                    placeholder="0"
                  />
                </label>
                <button type="button" aria-label="Sumar una" onClick={() => addQty(1)}>
                  <NxIcon name="plus" size={24} />
                </button>
              </div>
              <div className="cntquick">
                <button type="button" onClick={() => addQty(6)}>
                  +6
                </button>
                <button type="button" onClick={() => addQty(24)}>
                  +24
                </button>
                <button type="button" onClick={() => setQty("0")}>
                  No hay
                </button>
              </div>
              <button type="button" className="cntlink" onClick={() => goTo(index + 1 < list.length ? index + 1 : 0)}>
                Saltar por ahora
              </button>
            </NxPanel>

            {doneIds.length > 0 && (
              <NxPanel title={`Ya contados (${doneIds.length})`}>
                <NxTable head={[<th key="p">Producto</th>, <th key="c" className="num">Contado</th>, <th key="a" className="num" aria-label="Acción" />]}>
                  {doneIds
                    .slice(-6)
                    .reverse()
                    .map((s) => (
                      <tr key={s.product_id}>
                        <td>{s.name}</td>
                        <td className="num">
                          <b>{counted[s.product_id]}</b>
                        </td>
                        <td className="num">
                          <button type="button" onClick={() => goTo(list.indexOf(s))}>
                            Corregir
                          </button>
                        </td>
                      </tr>
                    ))}
                </NxTable>
              </NxPanel>
            )}

            <div className="cntbar">
              <form onSubmit={findByCode} className="mxsearch">
                <input
                  value={scan}
                  onChange={(e) => setScan(e.target.value)}
                  placeholder="Escanear u otro producto"
                  aria-label="Buscar o escanear otro producto"
                />
                <button type="button" className="primary" onClick={saveAndNext} disabled={qty.trim() === ""}>
                  Guardar y siguiente
                </button>
              </form>
              {scanMsg && (
                <p className="mxerror" role="status">
                  {scanMsg}
                </p>
              )}
              {doneIds.length > 0 && (
                <button type="button" className="cntlink" onClick={() => setStep("summary")}>
                  Terminar y ver diferencias
                </button>
              )}
            </div>
          </>
        ) : step === "summary" ? (
          <>
            <div className="nxkpis">
              <div className={moneyDiff < 0 ? "nxkpi warn" : "nxkpi"}>
                <span>Diferencia en plata (a costo)</span>
                <b className={moneyDiff < 0 ? "cntneg" : moneyDiff > 0 ? "cntpos" : undefined}>
                  {moneyDiff < 0 ? "−" : moneyDiff > 0 ? "+" : ""}
                  {formatCOP(Math.abs(moneyDiff))}
                </b>
                <small>
                  {diffs.length} contados · {diffs.length - withDiff.length} cuadran · {withDiff.length} con diferencia
                </small>
              </div>
            </div>
            <NxPanel title="Diferencias">
              <NxTable
                cols={6}
                head={
                  <>
                    <th>Producto</th>
                    <th className="num">Sistema</th>
                    <th className="num">Contado</th>
                    <th className="num">Diferencia</th>
                    <th className="num">Valor</th>
                    <th className="num" aria-label="Acción" />
                  </>
                }
                isEmpty={withDiff.length === 0}
                empty="Todo cuadra. No hay nada que ajustar."
              >
                {withDiff.map((d) => (
                  <tr key={d.s.product_id}>
                    <td>
                      <b>{d.s.name}</b>
                    </td>
                    <td className="num">{d.system}</td>
                    <td className="num">{d.c}</td>
                    <td className="num">
                      <span className={d.delta < 0 ? "mxbadge bad" : "mxbadge ok"}>
                        {d.delta > 0 ? "+" : ""}
                        {d.delta} und
                      </span>
                    </td>
                    <td className="num">
                      {d.value < 0 ? "−" : "+"}
                      {formatCOP(Math.abs(d.value))}
                    </td>
                    <td className="num">
                      <button
                        type="button"
                        onClick={() => {
                          setStep("count");
                          goTo(list.indexOf(d.s));
                        }}
                      >
                        Volver a contar
                      </button>
                    </td>
                  </tr>
                ))}
              </NxTable>
            </NxPanel>
            <NexiNote expr={withDiff.length ? "think" : "happy"}>
              {withDiff.length
                ? "Antes de ajustar, volvé a contar los que más faltan: casi siempre aparecen en la bodega de atrás o en otra nevera."
                : "Todo cuadra. No hay nada que ajustar."}
            </NexiNote>
            {sendError && <p className="mxnotice bad">{sendError}</p>}
            <div className="cntbar">
              <button type="button" className="primary" onClick={withDiff.length ? send : () => setStep("done")} disabled={sending}>
                {sending ? "Ajustando…" : withDiff.length ? `Ajustar ${withDiff.length} productos` : "Terminar"}
              </button>
              <button type="button" onClick={() => setStep("count")} disabled={sending}>
                Seguir contando
              </button>
            </div>
          </>
        ) : (
          <NxPanel className="cntcard">
            <Nexi expr="love" size={88} />
            <h2>Conteo guardado</h2>
            <p className="cnthint">
              {result && result.adjusted > 0
                ? `Se ajustaron ${result.adjusted} productos. Quedó en el kardex con el motivo "Conteo físico".`
                : "No hubo diferencias."}
            </p>
            <div className="cntactions cntsplit">
              <button
                type="button"
                onClick={() => {
                  setStep("pick");
                  setResult(null);
                }}
              >
                Contar otra parte
              </button>
              <Link href="/inventario" className="nxbtn primary">
                Ir a inventario
              </Link>
            </div>
          </NxPanel>
        )}
      </NxPage>
    </div>
  );
}

function NexiNote({ expr, children }: { expr: "happy" | "think"; children: React.ReactNode }) {
  return (
    <div className="cntnexi">
      <Nexi expr={expr} size={40} label="" />
      <p>
        <b>Nexi · </b>
        {children}
      </p>
    </div>
  );
}
