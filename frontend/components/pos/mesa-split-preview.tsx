"use client";

import { useState } from "react";
import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import type { AccountDetail, CatalogItem } from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { proportionalCents, splitCents } from "./mesa-split";
import { tableNumber } from "./salon-panel";

type Person = { id: string; name: string };

const MAX_PEOPLE = 20;

/** Vista interactiva del diseño de cuentas separadas. Solo se muestra en modo demo. */
export function MesaSplitPreview({ account, catalog }: { account: AccountDetail; catalog: CatalogItem[] }) {
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<"general" | "personas">("personas");
  const [people, setPeople] = useState<Person[]>([
    { id: "p1", name: "Persona 1" },
    { id: "p2", name: "Persona 2" },
  ]);
  const [owners, setOwners] = useState<Record<string, string[]>>(() =>
    Object.fromEntries(account.lines.map((line, index) => [line.id, [`p${(index % 2) + 1}`]])),
  );
  const [paid, setPaid] = useState<string[]>([]);
  const [adding, setAdding] = useState(false);
  const [newName, setNewName] = useState("");

  const totalCents = Math.round(Number(account.total) * 100);
  const weights = account.lines.map((line) => {
    const product = catalog.find((item) => item.product_id === line.product_id);
    return Math.round(Number(product?.price ?? 0) * Number(line.qty) * 100);
  });
  const lineCents = proportionalCents(totalCents, weights);
  const personTotals = Object.fromEntries(people.map((person) => [person.id, 0])) as Record<string, number>;
  let unassigned = 0;
  account.lines.forEach((line, index) => {
    const activeOwners = (owners[line.id] ?? []).filter((id) => people.some((person) => person.id === id));
    const amounts = splitCents(lineCents[index], activeOwners);
    unassigned += amounts.unassigned ?? 0;
    for (const person of people) personTotals[person.id] += amounts[person.id] ?? 0;
  });
  const paidCents = people.reduce((sum, person) => sum + (paid.includes(person.id) ? personTotals[person.id] : 0), 0);

  function toggleOwner(lineId: string, personId: string) {
    setOwners((previous) => {
      const current = previous[lineId] ?? [];
      return {
        ...previous,
        [lineId]: current.includes(personId) ? current.filter((id) => id !== personId) : [...current, personId],
      };
    });
    setPaid([]);
  }

  function addPerson() {
    if (people.length >= MAX_PEOPLE) return;
    const name = newName.trim();
    if (!name) return;
    const next = Math.max(0, ...people.map((person) => Number(person.id.slice(1)))) + 1;
    setPeople((previous) => [...previous, { id: `p${next}`, name }]);
    setNewName("");
    setAdding(false);
  }

  return (
    <>
      <button type="button" className="min-h-11 rounded-xl border border-indigo-200 bg-indigo-50 px-4 text-sm font-semibold text-indigo-800 hover:bg-indigo-100" onClick={() => setOpen(true)}>
        Ver cuentas por persona
      </button>
      <Dialog open={open} onOpenChange={setOpen}>
        <DialogContent className="max-h-[92dvh] overflow-y-auto sm:max-w-[980px] p-0 gap-0">
          <DialogHeader className="border-b border-slate-200 px-5 py-4 sm:px-7">
            <DialogTitle className="text-xl font-bold text-slate-900">
              Mesa {tableNumber(account.table_code ?? "")} · Cuenta por personas
            </DialogTitle>
            <p className="text-sm text-slate-600">
              {account.lines.length} productos pedidos · Total de la mesa {formatCOP(totalCents / 100)}
            </p>
          </DialogHeader>
          <div className="border-b border-amber-200 bg-amber-50 px-5 py-2.5 text-xs font-medium text-amber-900 sm:px-7" role="note">
            Vista de prueba: las asignaciones y pagos simulados no se guardan en caja.
          </div>
          <div className="grid gap-0 md:grid-cols-[minmax(0,1.15fr)_minmax(300px,0.85fr)]">
            <section className="px-5 py-5 sm:px-7" aria-label="Pedido de la mesa">
              <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h3 className="text-base font-bold text-slate-900">Lo que pidieron</h3>
                  <p className="text-xs text-slate-500">Un producto puede pertenecer a varias personas.</p>
                </div>
                <span className="rounded-full bg-indigo-50 px-3 py-1 text-xs font-semibold text-indigo-700">
                  {account.lines.length} líneas
                </span>
              </div>
              <div className="space-y-3">
                {account.lines.map((line, index) => {
                  const assigned = owners[line.id] ?? [];
                  return (
                    <div key={line.id} className="rounded-xl border border-slate-200 bg-white p-4">
                      <div className="flex justify-between gap-3">
                        <div>
                          <p className="font-semibold text-slate-900">{Number(line.qty)} × {line.product_name}</p>
                          <p className="mt-0.5 text-xs text-slate-500">Registró: {line.added_by_name}</p>
                          {line.notes && <p className="mt-1 text-xs text-slate-600">{line.notes}</p>}
                        </div>
                        <strong className="shrink-0 text-sm tabular-nums text-slate-900">
                          {formatCOP(lineCents[index] / 100)}
                        </strong>
                      </div>
                      {mode === "personas" && (
                        <div className="mt-3 flex flex-wrap gap-2" aria-label={`Quién paga ${line.product_name}`}>
                          {people.map((person) => (
                            <label
                              key={person.id}
                              className={`flex min-h-9 cursor-pointer items-center gap-1.5 rounded-lg border px-2.5 py-1 text-xs font-semibold ${
                                assigned.includes(person.id)
                                  ? "border-indigo-500 bg-indigo-50 text-indigo-800"
                                  : "border-slate-200 text-slate-600"
                              }`}
                            >
                              <input
                                type="checkbox"
                                checked={assigned.includes(person.id)}
                                onChange={() => toggleOwner(line.id, person.id)}
                                className="accent-indigo-600"
                              />
                              {person.name}
                            </label>
                          ))}
                        </div>
                      )}
                      {mode === "personas" && assigned.length > 1 && (
                        <p className="mt-2 text-xs text-indigo-700">
                          Compartido entre {assigned.length}: se reparte el precio del producto.
                        </p>
                      )}
                    </div>
                  );
                })}
              </div>
            </section>
            <section className="border-t border-slate-200 bg-slate-50 px-5 py-5 md:border-l md:border-t-0 sm:px-7" aria-label="Cuentas de la mesa">
              <h3 className="text-base font-bold text-slate-900">¿Cómo van a pagar?</h3>
              <div className="mt-3 flex rounded-xl border border-slate-200 bg-white p-1" role="group" aria-label="Forma de dividir la cuenta">
                <button
                  type="button"
                  aria-pressed={mode === "general"}
                  onClick={() => setMode("general")}
                  className={`min-h-10 flex-1 rounded-lg text-sm font-semibold ${mode === "general" ? "bg-indigo-600 text-white" : "text-slate-600"}`}
                >
                  Cuenta general
                </button>
                <button
                  type="button"
                  aria-pressed={mode === "personas"}
                  onClick={() => setMode("personas")}
                  className={`min-h-10 flex-1 rounded-lg text-sm font-semibold ${mode === "personas" ? "bg-indigo-600 text-white" : "text-slate-600"}`}
                >
                  Por personas
                </button>
              </div>
              {mode === "general" ? (
                <div className="mt-4 rounded-xl border border-slate-200 bg-white p-4">
                  <p className="text-sm font-semibold text-slate-900">Una sola cuenta para la mesa</p>
                  <p className="mt-2 text-2xl font-bold tabular-nums text-slate-900">{formatCOP(totalCents / 100)}</p>
                  <p className="mt-2 text-xs text-slate-500">Vuelve a «Por personas» para ver y ajustar cada parte.</p>
                </div>
              ) : (
                <>
                  <div className="mt-4 flex items-center justify-between gap-2">
                    <span className="text-sm font-semibold text-slate-800">Personas de la mesa ({people.length})</span>
                    <button type="button" onClick={() => setAdding(true)} disabled={adding || people.length >= MAX_PEOPLE} className="text-sm font-semibold text-indigo-700 disabled:opacity-50">
                      + Agregar persona
                    </button>
                  </div>
                  {adding && (
                    <form
                      className="mt-2 flex items-center gap-2 rounded-xl border border-indigo-200 bg-white p-2"
                      onSubmit={(event) => { event.preventDefault(); addPerson(); }}
                    >
                      <label className="min-w-0 flex-1">
                        <span className="sr-only">Nombre de la persona</span>
                        <input
                          autoFocus
                          value={newName}
                          onChange={(event) => setNewName(event.target.value)}
                          onKeyDown={(event) => { if (event.key === "Escape") { setAdding(false); setNewName(""); } }}
                          maxLength={30}
                          placeholder="¿Cómo se llama?"
                          className="min-h-9 w-full rounded-lg border border-slate-200 px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none"
                        />
                      </label>
                      <button type="submit" disabled={!newName.trim()} className="min-h-9 rounded-lg bg-indigo-600 px-3 text-sm font-semibold text-white disabled:opacity-50">
                        Agregar
                      </button>
                      <button type="button" onClick={() => { setAdding(false); setNewName(""); }} className="min-h-9 rounded-lg border border-slate-300 px-3 text-sm font-semibold text-slate-700">
                        Cancelar
                      </button>
                    </form>
                  )}
                  <div className="mt-2 space-y-2">
                    {people.map((person) => {
                      const personPaid = paid.includes(person.id);
                      return (
                        <div key={person.id} className="rounded-xl border border-slate-200 bg-white p-3">
                          <div className="flex items-start justify-between gap-2">
                            <label className="min-w-0 flex-1">
                              <span className="sr-only">Nombre de {person.name}</span>
                              <input
                                value={person.name}
                                onChange={(event) => setPeople((previous) => previous.map((item) => item.id === person.id ? { ...item, name: event.target.value } : item))}
                                maxLength={30}
                                className="w-full border-b border-transparent bg-transparent text-sm font-semibold text-slate-900 focus:border-indigo-500 focus:outline-none"
                              />
                            </label>
                            <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${personPaid ? "bg-emerald-100 text-emerald-800" : "bg-amber-100 text-amber-800"}`}>
                              {personPaid ? "Pagada" : "Pendiente"}
                            </span>
                          </div>
                          <div className="mt-2 flex items-end justify-between gap-2">
                            <strong className="text-lg tabular-nums text-slate-900">{formatCOP(personTotals[person.id] / 100)}</strong>
                            <button
                              type="button"
                              disabled={personTotals[person.id] === 0}
                              onClick={() => setPaid((previous) => personPaid ? previous.filter((id) => id !== person.id) : [...previous, person.id])}
                              className="min-h-9 rounded-lg border border-slate-300 px-3 text-xs font-semibold text-slate-700 disabled:opacity-50"
                            >
                              {personPaid ? "Desmarcar" : "Simular pago"}
                            </button>
                          </div>
                        </div>
                      );
                    })}
                  </div>
                  {unassigned > 0 && <p className="mt-3 rounded-lg bg-amber-100 p-3 text-xs font-semibold text-amber-900">Sin asignar: {formatCOP(unassigned / 100)}</p>}
                  <div className="mt-4 space-y-1 border-t border-slate-200 pt-4 text-sm text-slate-700">
                    <div className="flex justify-between"><span>Total de la mesa</span><strong>{formatCOP(totalCents / 100)}</strong></div>
                    <div className="flex justify-between"><span>Pagado en esta simulación</span><strong>{formatCOP(paidCents / 100)}</strong></div>
                    <div className="flex justify-between text-base font-bold text-slate-900"><span>Pendiente</span><strong>{formatCOP((totalCents - paidCents) / 100)}</strong></div>
                  </div>
                </>
              )}
            </section>
          </div>
        </DialogContent>
      </Dialog>
    </>
  );
}
