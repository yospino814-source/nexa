"use client";

import { useState } from "react";
import { ChevronUp, Pencil, Plus, Trash2 } from "lucide-react";

import { api, friendlyError, type Courier } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

const VEHICLE: Record<Courier["vehicle"], string> = { MOTO: "Moto", BICICLETA: "Bicicleta", CARRO: "Carro", A_PIE: "A pie" };
const KIND: Record<Courier["kind"], string> = { EMPLEADO: "Empleado", INDEPENDIENTE: "Independiente" };
const EMPTY = { name: "", phone: "", document_last4: "", vehicle: "MOTO", kind: "EMPLEADO", available: true } as const;

const initials = (name: string) =>
  name.split(" ").filter(Boolean).map((w) => w[0]).join("").slice(0, 2).toUpperCase();

/** Domiciliarios de la sede. Sin app propia: el encargado los administra. */
export function CouriersPanel() {
  const branch = useCurrentBranch();
  const { can } = useSession();
  const canEdit = can("settings:write");
  const [round, setRound] = useState(0);
  const { data } = useApi(() => api.couriers.list(branch.id), `${branch.id}:${round}`);
  const [open, setOpen] = useState(true);
  const [editing, setEditing] = useState<{ id: string | null; form: Omit<Courier, "id"> } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const list = data ?? [];
  const available = list.filter((c) => c.available).length;

  async function save() {
    if (!editing) return;
    setBusy(true);
    setError(null);
    try {
      if (editing.id) await api.couriers.update(editing.id, editing.form);
      else await api.couriers.create(branch.id, editing.form);
      setEditing(null);
      setRound((r) => r + 1);
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }

  async function remove(id: string) {
    setError(null);
    try {
      await api.couriers.remove(id);
      setRound((r) => r + 1);
    } catch (err) {
      setError(friendlyError(err));
    }
  }

  const field = "h-10 w-full rounded-xl border border-slate-300 bg-white px-3 text-sm outline-none focus:border-indigo-600";

  return (
    <section className="rounded-2xl border border-slate-200 bg-white" aria-label="Domiciliarios">
      <button type="button" onClick={() => setOpen((o) => !o)} aria-expanded={open} className="flex w-full items-center justify-between gap-3 px-5 py-4 text-left">
        <span>
          <b className="block text-base">Domiciliarios</b>
          <span className="text-sm text-slate-600">{list.length} registrados · {available} disponibles</span>
        </span>
        <ChevronUp className={cn("size-5 text-slate-500 transition-transform", !open && "rotate-180")} aria-hidden />
      </button>
      {open && (
        <div className="border-t border-slate-200 px-5 pb-5">
          {error && <p role="alert" className="mt-3 rounded-xl bg-rose-50 p-3 text-sm text-rose-700">{error}</p>}
          <ul className="divide-y divide-slate-100">
            {list.map((c) => (
              <li key={c.id} className="flex flex-wrap items-center gap-3 py-3">
                <span className="grid size-10 place-items-center rounded-full bg-indigo-50 text-sm font-bold text-indigo-700">{initials(c.name)}</span>
                <div className="min-w-0 flex-1">
                  <b className="block text-[15px]">{c.name}</b>
                  <span className="text-[13px] text-slate-600">{c.phone} · CC ••••{c.document_last4} · {VEHICLE[c.vehicle]} · {KIND[c.kind]}</span>
                </div>
                <span className={cn("rounded-full px-2.5 py-0.5 text-xs font-semibold", c.available ? "bg-emerald-100 text-emerald-800" : "bg-slate-100 text-slate-600")}>
                  {c.available ? "Disponible" : "No disponible"}
                </span>
                {canEdit && (
                  <>
                    <button type="button" onClick={() => setEditing({ id: c.id, form: { ...c } })} className="flex h-9 items-center gap-1.5 rounded-xl border border-slate-300 px-3 text-sm font-semibold hover:bg-slate-50">
                      <Pencil className="size-4" aria-hidden /> Editar
                    </button>
                    <button type="button" aria-label={`Quitar a ${c.name}`} onClick={() => remove(c.id)} className="grid size-9 place-items-center rounded-xl border border-slate-300 text-rose-700 hover:bg-rose-50">
                      <Trash2 className="size-4" aria-hidden />
                    </button>
                  </>
                )}
              </li>
            ))}
            {list.length === 0 && <li className="py-4 text-sm text-slate-500">Todavía no hay domiciliarios.</li>}
          </ul>

          {canEdit && !editing && (
            <button type="button" onClick={() => setEditing({ id: null, form: { ...EMPTY } })} className="mt-2 flex h-11 items-center gap-2 rounded-xl bg-indigo-600 px-4 text-sm font-semibold text-white hover:bg-indigo-700">
              <Plus className="size-4" aria-hidden /> Agregar domiciliario
            </button>
          )}

          {editing && (
            <form
              className="mt-3 grid gap-3 rounded-xl border border-indigo-200 bg-[#F8F9FF] p-4 sm:grid-cols-2"
              onSubmit={(e) => { e.preventDefault(); void save(); }}
            >
              <label className="text-sm font-semibold">Nombre
                <input className={cn(field, "mt-1 font-normal")} value={editing.form.name} maxLength={60} autoFocus onChange={(e) => setEditing({ ...editing, form: { ...editing.form, name: e.target.value } })} />
              </label>
              <label className="text-sm font-semibold">Celular
                <input className={cn(field, "mt-1 font-normal")} value={editing.form.phone} inputMode="numeric" maxLength={12} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, phone: e.target.value.replace(/\D/g, "") } })} />
              </label>
              <label className="text-sm font-semibold">Últimos 4 de la cédula
                <input className={cn(field, "mt-1 font-normal")} value={editing.form.document_last4} inputMode="numeric" maxLength={4} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, document_last4: e.target.value.replace(/\D/g, "") } })} />
              </label>
              <label className="text-sm font-semibold">Vehículo
                <select className={cn(field, "mt-1 font-normal")} value={editing.form.vehicle} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, vehicle: e.target.value as Courier["vehicle"] } })}>
                  {Object.entries(VEHICLE).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                </select>
              </label>
              <label className="text-sm font-semibold">Vinculación
                <select className={cn(field, "mt-1 font-normal")} value={editing.form.kind} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, kind: e.target.value as Courier["kind"] } })}>
                  {Object.entries(KIND).map(([k, v]) => <option key={k} value={k}>{v}</option>)}
                </select>
              </label>
              <label className="flex items-center gap-2 self-end pb-2 text-sm font-semibold">
                <input type="checkbox" className="size-4 accent-indigo-600" checked={editing.form.available} onChange={(e) => setEditing({ ...editing, form: { ...editing.form, available: e.target.checked } })} />
                Disponible para domicilios
              </label>
              <div className="flex gap-2 sm:col-span-2">
                <button type="submit" disabled={busy || !editing.form.name.trim()} className="h-10 rounded-xl bg-indigo-600 px-5 text-sm font-semibold text-white disabled:opacity-50">{busy ? "Guardando…" : "Guardar"}</button>
                <button type="button" onClick={() => { setEditing(null); setError(null); }} className="h-10 rounded-xl border border-slate-300 px-5 text-sm font-semibold">Cancelar</button>
              </div>
            </form>
          )}
        </div>
      )}
    </section>
  );
}
