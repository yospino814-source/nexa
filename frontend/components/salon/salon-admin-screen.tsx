"use client";

import Link from "next/link";
import { useMemo, useState } from "react";
import { Loader2, Minus, Plus, Trash2, X } from "lucide-react";

import { api, friendlyError, type TableInfo } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

const tableNumber = (code: string) => (/^\d+$/.test(code) ? code.padStart(2, "0") : code);
const zoneOf = (t: TableInfo) => t.zone?.trim() || "Salón";

/**
 * Mesas del salón: zonas, puestos por mesa, agregar y quitar mesas, y quién
 * está libre u ocupada. Tomar pedidos y cobrar se hace en el punto de venta.
 */
export function SalonAdminScreen() {
  const branch = useCurrentBranch();
  const { can } = useSession();
  const canEdit = can("settings:write");
  const [round, setRound] = useState(0);
  const tablesQ = useApi(() => api.tables.list(branch.id), `${branch.id}:${round}`);
  const zonesQ = useApi(() => api.salon.zones(branch.id), `${branch.id}:${round}:z`);
  const accountsQ = useApi(() => api.accounts.list(branch.id), `${branch.id}:${round}:a`);
  const [pick, setPick] = useState<string | null>(null);
  const [newZone, setNewZone] = useState<string | null>(null);
  const [confirmZone, setConfirmZone] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const tables = useMemo(() => tablesQ.data ?? [], [tablesQ.data]);
  const zones = useMemo(() => {
    const all = [...(zonesQ.data ?? [])];
    for (const t of tables) if (!all.includes(zoneOf(t))) all.push(zoneOf(t));
    return all.length ? all : ["Salón"];
  }, [zonesQ.data, tables]);
  const zone = pick && zones.includes(pick) ? pick : zones[0];
  const inZone = tables.filter((t) => zoneOf(t) === zone);
  const seats = tables.reduce((s, t) => s + (t.seats ?? 0), 0);
  const accountOf = (t: TableInfo) => (accountsQ.data ?? []).find((a) => a.id === t.account_id || a.table_id === t.id);

  async function run(key: string, fn: () => Promise<unknown>) {
    setBusy(key);
    setError(null);
    try {
      await fn();
      setRound((r) => r + 1);
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setBusy(null);
    }
  }

  function nextCode(): string {
    const nums = tables.map((t) => Number(t.code)).filter((n) => Number.isFinite(n));
    return String((nums.length ? Math.max(...nums) : 0) + 1);
  }

  return (
    <div className="mx-auto flex w-full max-w-[1280px] flex-col gap-6 px-6 pt-7 pb-14 lg:px-10">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-sm text-slate-600">
            {tables.length} {tables.length === 1 ? "mesa" : "mesas"} · {seats} puestos en {zones.length} {zones.length === 1 ? "zona" : "zonas"}. Para tomar pedidos y cobrar usá el punto de venta.
          </p>
        </div>
        <Link href="/pos" className="flex h-11 items-center rounded-xl border border-slate-300 bg-white px-5 text-sm font-semibold hover:bg-slate-50">
          Ir al punto de venta
        </Link>
      </header>

      {error && <p role="alert" className="rounded-xl bg-rose-50 p-3 text-sm text-rose-700">{error}</p>}

      <div className="flex flex-wrap items-center gap-2" role="tablist" aria-label="Zonas">
        {zones.map((z) => {
          const list = tables.filter((t) => zoneOf(t) === z);
          return (
            <button
              key={z}
              type="button"
              role="tab"
              aria-selected={z === zone}
              onClick={() => { setPick(z); setConfirmZone(false); }}
              className={cn(
                "h-10 rounded-full border px-4 text-sm font-semibold",
                z === zone ? "border-carbon bg-carbon text-white" : "border-slate-300 bg-white text-slate-700 hover:bg-slate-50",
              )}
            >
              {z} <span className="ml-1 font-medium opacity-70">{list.length}</span>
            </button>
          );
        })}
        {canEdit &&
          (newZone === null ? (
            <button type="button" onClick={() => setNewZone("")} className="flex h-10 items-center gap-1.5 rounded-full border border-slate-300 bg-white px-4 text-sm font-semibold hover:bg-slate-50">
              <Plus className="size-4" aria-hidden /> Nueva zona
            </button>
          ) : (
            <form
              className="flex items-center gap-2"
              onSubmit={(e) => {
                e.preventDefault();
                const name = newZone.trim();
                if (!name) return;
                void run("zone", async () => {
                  await api.salon.createZone(branch.id, name);
                  setPick(name);
                  setNewZone(null);
                });
              }}
            >
              <input
                autoFocus
                value={newZone}
                onChange={(e) => setNewZone(e.target.value)}
                onKeyDown={(e) => e.key === "Escape" && setNewZone(null)}
                maxLength={30}
                placeholder="Nombre de la zona"
                aria-label="Nombre de la zona"
                className="h-10 rounded-full border border-indigo-300 px-4 text-sm outline-none focus:border-indigo-600"
              />
              <button type="submit" disabled={!newZone.trim() || busy === "zone"} className="h-10 rounded-full bg-indigo-600 px-4 text-sm font-semibold text-white disabled:opacity-50">
                Crear
              </button>
              <button type="button" onClick={() => setNewZone(null)} className="h-10 rounded-full border border-slate-300 px-4 text-sm font-semibold">
                Cancelar
              </button>
            </form>
          ))}
      </div>

      {canEdit && zones.length > 1 && (
        <div className="flex flex-wrap items-center gap-3 text-sm">
          {!confirmZone ? (
            <button
              type="button"
              onClick={() => { setConfirmZone(true); setError(null); }}
              className="flex h-9 items-center gap-1.5 rounded-xl border border-slate-300 bg-white px-3 font-semibold text-rose-700 hover:bg-rose-50"
            >
              <X className="size-4" aria-hidden /> Eliminar la zona {zone}
            </button>
          ) : inZone.length > 0 ? (
            <>
              <span className="text-slate-700">La zona {zone} tiene {inZone.length} {inZone.length === 1 ? "mesa" : "mesas"}. Quitalas antes de eliminarla.</span>
              <button type="button" onClick={() => setConfirmZone(false)} className="h-9 rounded-xl border border-slate-300 px-3 font-semibold">Entendido</button>
            </>
          ) : (
            <>
              <span className="text-slate-700">¿Eliminar la zona {zone}?</span>
              <button
                type="button"
                disabled={busy === "zone-del"}
                onClick={() => run("zone-del", async () => { await api.salon.removeZone(branch.id, zone); setPick(null); setConfirmZone(false); })}
                className="h-9 rounded-xl bg-rose-600 px-3 font-semibold text-white disabled:opacity-50"
              >
                Sí, eliminar
              </button>
              <button type="button" onClick={() => setConfirmZone(false)} className="h-9 rounded-xl border border-slate-300 px-3 font-semibold">Cancelar</button>
            </>
          )}
        </div>
      )}

      {tablesQ.loading && !tablesQ.data ? (
        <div className="h-40 animate-pulse rounded-2xl bg-slate-200/60" />
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(210px,1fr))] gap-4">
          {inZone.map((t) => {
            const occupied = t.status === "OCUPADA";
            const acc = occupied ? accountOf(t) : undefined;
            const seatsN = t.seats ?? 4;
            return (
              <article
                key={t.id}
                className={cn(
                  "flex flex-col gap-3 rounded-2xl border bg-white p-4",
                  occupied ? "border-indigo-200 bg-[#F4F6FF]" : "border-slate-200",
                )}
              >
                <div className="flex items-start justify-between">
                  <b className="text-3xl font-bold tabular-nums">{tableNumber(t.code)}</b>
                  <span className={cn("rounded-full px-2.5 py-0.5 text-xs font-semibold", occupied ? "bg-indigo-100 text-indigo-800" : "bg-emerald-100 text-emerald-800")}>
                    {occupied ? "Ocupada" : "Libre"}
                  </span>
                </div>
                <div className="flex items-center justify-between text-sm text-slate-600">
                  <span>Puestos</span>
                  {canEdit ? (
                    <div className="inline-flex items-center overflow-hidden rounded-xl border border-slate-300 bg-white">
                      <button
                        type="button"
                        aria-label={`Un puesto menos en la mesa ${t.code}`}
                        disabled={seatsN <= 1 || busy === t.id}
                        onClick={() => run(t.id, () => api.salon.update(t.id, { seats: seatsN - 1 }))}
                        className="grid size-9 place-items-center hover:bg-slate-50 disabled:opacity-40"
                      >
                        <Minus className="size-4" aria-hidden />
                      </button>
                      <b className="w-8 text-center tabular-nums text-slate-900">{seatsN}</b>
                      <button
                        type="button"
                        aria-label={`Un puesto más en la mesa ${t.code}`}
                        disabled={seatsN >= 30 || busy === t.id}
                        onClick={() => run(t.id, () => api.salon.update(t.id, { seats: seatsN + 1 }))}
                        className="grid size-9 place-items-center hover:bg-slate-50 disabled:opacity-40"
                      >
                        <Plus className="size-4" aria-hidden />
                      </button>
                    </div>
                  ) : (
                    <b className="text-slate-900">{seatsN}</b>
                  )}
                </div>
                {occupied ? (
                  <Link href="/pos" className="flex h-10 items-center justify-center rounded-xl border border-slate-300 bg-white text-sm font-semibold hover:bg-slate-50">
                    Ver cuenta{acc ? ` · ${formatCOP(Number(acc.total))}` : ""}
                  </Link>
                ) : canEdit ? (
                  <button
                    type="button"
                    disabled={busy === t.id}
                    onClick={() => run(t.id, () => api.salon.remove(t.id))}
                    className="flex h-10 items-center justify-center gap-2 rounded-xl border border-slate-300 bg-white text-sm font-semibold text-rose-700 hover:bg-rose-50 disabled:opacity-50"
                  >
                    {busy === t.id ? <Loader2 className="size-4 animate-spin" aria-hidden /> : <Trash2 className="size-4" aria-hidden />} Quitar mesa
                  </button>
                ) : null}
              </article>
            );
          })}
          {canEdit && (
            <button
              type="button"
              disabled={busy === "new"}
              onClick={() => run("new", () => api.salon.createTable(branch.id, nextCode(), { zone, seats: 4 }))}
              className="flex min-h-[172px] flex-col items-center justify-center gap-1 rounded-2xl border-2 border-dashed border-slate-300 text-indigo-700 hover:bg-indigo-50 disabled:opacity-50"
            >
              <Plus className="size-6" aria-hidden />
              <b className="text-base">Agregar mesa</b>
              <span className="text-sm text-slate-500">en {zone}</span>
            </button>
          )}
        </div>
      )}

      <p className="text-sm text-slate-500">
        Una mesa con cuenta abierta no se puede quitar hasta que se cobre o se transfiera.
        {!canEdit && " Para cambiar mesas y puestos pedile permiso al dueño."}
      </p>
    </div>
  );
}
