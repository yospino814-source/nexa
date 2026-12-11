"use client";

import { useState } from "react";
import Link from "next/link";
import { Coins, Plus, User, UtensilsCrossed } from "lucide-react";

import type { AccountSummary, TableInfo } from "@/lib/api";
import { formatCOP } from "@/lib/format";

/** Número de mesa como en el diseño: "1" → "01"; los códigos con letras quedan igual. */
export const tableNumber = (code: string) => (/^\d+$/.test(code) ? code.padStart(2, "0") : code);

/** Tiempo desde que se abrió la cuenta: "12 min" o "1 h 5 min". */
export function minutesSince(iso: string): string {
  const m = Math.max(1, Math.round((Date.now() - new Date(iso).getTime()) / 60000));
  return m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

const initials = (name: string) =>
  name
    .split(" ")
    .filter(Boolean)
    .map((w) => w[0])
    .join("")
    .slice(0, 2)
    .toUpperCase();

/**
 * Salón del POS: 3 tarjetas KPI (Libres, Ocupadas, Por cobrar en mesas),
 * pestañas por zona, grilla de mesas y leyenda de estados.
 */
export function SalonPanel({
  tables,
  accounts,
  loading,
  busyTableId,
  canOpen,
  onPick,
}: {
  tables: TableInfo[];
  accounts: AccountSummary[];
  loading: boolean;
  busyTableId: string | null;
  canOpen: boolean;
  onPick: (table: TableInfo) => void;
}) {
  const accountOf = (t: TableInfo) =>
    accounts.find((a) => (t.account_id && a.id === t.account_id) || a.table_id === t.id) ?? null;
  const zoneOf = (t: TableInfo) => t.zone?.trim() || "Salón";
  const zones = Array.from(new Set(tables.map(zoneOf)));
  const [zonePick, setZonePick] = useState<string | null>(null);
  const zone = zonePick && zones.includes(zonePick) ? zonePick : (zones[0] ?? null);
  const shown = zones.length > 1 ? tables.filter((t) => zoneOf(t) === zone) : tables;

  const free = tables.filter((t) => t.status === "LIBRE").length;
  const unpaidCount = tables.filter((t) => accountOf(t)?.status === "NO_PAGO").length;
  const occupiedCount = tables.filter(
    (t) => t.status === "OCUPADA" && accountOf(t)?.status !== "NO_PAGO",
  ).length;
  const busy = tables.length - free;
  const freePct = tables.length > 0 ? Math.round((free / tables.length) * 100) : 100;
  const due = accounts
    .filter((a) => a.table_id && a.status === "ABIERTA")
    .reduce((s, a) => s + Number(a.total), 0);

  return (
    <section className="space-y-4" aria-label="Salón">
      {/* 3 tarjetas KPI */}
      <div className="grid gap-4 sm:grid-cols-3">
        <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <div className="flex items-center gap-3.5">
            <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-emerald-50 text-emerald-600">
              <UtensilsCrossed className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium text-slate-500">Libres</p>
              <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                {free}
              </p>
            </div>
          </div>
          <span className="rounded-full bg-emerald-50 px-2.5 py-0.5 text-[11px] font-semibold text-emerald-700">
            ↑ {freePct}%
          </span>
        </div>

        <div className="flex items-center gap-3.5 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
            <UtensilsCrossed className="size-5" />
          </span>
          <div>
            <p className="text-xs font-medium text-slate-500">Ocupadas</p>
            <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
              {busy}
            </p>
          </div>
        </div>

        <div className="flex items-center gap-3.5 rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-blue-50 text-blue-600">
            <Coins className="size-5" />
          </span>
          <div>
            <p className="text-xs font-medium text-slate-500">Por cobrar en mesas</p>
            <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
              {formatCOP(due)}
            </p>
          </div>
        </div>
      </div>

      {/* Zonas si hay más de una */}
      {zones.length > 1 && (
        <div className="flex flex-wrap gap-2" role="tablist" aria-label="Zonas del salón">
          {zones.map((z) => {
            const list = tables.filter((t) => zoneOf(t) === z);
            const active = z === zone;
            return (
              <button
                key={z}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setZonePick(z)}
                className={`rounded-full border px-4 py-1.5 text-xs font-semibold transition ${
                  active
                    ? "border-slate-900 bg-slate-900 text-white"
                    : "border-slate-200 bg-white text-slate-600 hover:bg-slate-50"
                }`}
              >
                {z}{" "}
                <span className="ml-1 opacity-75">
                  {list.filter((t) => t.status === "LIBRE").length}/{list.length}
                </span>
              </button>
            );
          })}
        </div>
      )}

      {/* Grilla de mesas */}
      {loading && tables.length === 0 ? (
        <div className="rounded-2xl border border-slate-200/80 bg-white p-10 text-center text-sm text-slate-500">
          Cargando el salón…
        </div>
      ) : tables.length === 0 ? (
        <div className="flex flex-col items-center gap-2 rounded-2xl border border-slate-200/80 bg-white p-10 text-center">
          <span className="grid size-12 place-items-center rounded-full bg-indigo-50 text-indigo-500">
            <UtensilsCrossed className="size-6" />
          </span>
          <p className="text-sm font-semibold text-slate-900">Todavía no hay mesas</p>
          <p className="text-xs text-slate-500">
            Cree las mesas de esta sede en <strong>Salón y atención › Mesas del salón</strong>.
          </p>
          <Link
            href="/salon"
            className="mt-2 inline-flex items-center gap-1.5 rounded-xl bg-indigo-50 px-4 py-2 text-xs font-semibold text-indigo-700 hover:bg-indigo-100"
          >
            <Plus className="size-3.5" />
            Crear mesas
          </Link>
        </div>
      ) : (
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-6">
          {shown.map((t) => {
            const acc = t.status === "OCUPADA" ? accountOf(t) : null;
            const unpaid = acc?.status === "NO_PAGO";
            const isFree = t.status === "LIBRE";
            const label = isFree ? "Libre" : unpaid ? "No pagó" : "Ocupada";
            const num = tableNumber(t.code);

            return (
              <div
                key={t.id}
                onClick={() => {
                  if (busyTableId === t.id || (isFree && !canOpen)) return;
                  onPick(t);
                }}
                role="button"
                tabIndex={0}
                onKeyDown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    if (busyTableId === t.id || (isFree && !canOpen)) return;
                    onPick(t);
                  }
                }}
                aria-label={`Mesa ${t.code}, ${label}${acc ? `, ${formatCOP(Number(acc.total))}` : ""}`}
                className={`flex flex-col justify-between gap-3 rounded-2xl border p-4 text-left shadow-2xs transition ${
                  isFree
                    ? "border-slate-200/80 bg-white hover:border-indigo-300 hover:shadow-sm"
                    : unpaid
                      ? "border-amber-200 bg-amber-50/40 hover:border-amber-300"
                      : "border-indigo-200 bg-indigo-50/40 hover:border-indigo-300"
                } ${busyTableId === t.id || (isFree && !canOpen) ? "cursor-not-allowed opacity-60" : "cursor-pointer"}`}
              >
                <div className="space-y-1.5">
                  <div className="text-xl font-bold tracking-tight text-slate-900 tabular-nums">
                    {num}
                  </div>
                  <span
                    className={`inline-block rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                      isFree
                        ? "bg-emerald-50 text-emerald-700"
                        : unpaid
                          ? "bg-amber-100 text-amber-800"
                          : "bg-indigo-100 text-indigo-700"
                    }`}
                  >
                    {label}
                  </span>
                  <p className="text-xs text-slate-500">{t.seats ?? 4} puestos</p>
                </div>

                {isFree ? (
                  <div className="flex w-full items-center justify-center gap-1.5 rounded-xl bg-indigo-50 px-3 py-2 text-xs font-semibold text-indigo-700 transition hover:bg-indigo-100">
                    <Plus className="size-3.5" />
                    {busyTableId === t.id ? "Abriendo…" : "Abrir mesa"}
                  </div>
                ) : acc ? (
                  <div className="space-y-1 border-t border-slate-200/60 pt-2">
                    <p className="text-base font-bold text-slate-900 tabular-nums">
                      {formatCOP(Number(acc.total))}
                    </p>
                    <p className="flex items-center gap-1 text-[11px] text-slate-500">
                      <User className="size-3" />
                      {initials(acc.opened_by_name)} · {minutesSince(acc.opened_at)}
                    </p>
                  </div>
                ) : (
                  <p className="text-xs font-medium text-indigo-700">Cuenta abierta</p>
                )}
              </div>
            );
          })}
        </div>
      )}

      {/* Leyenda centrada */}
      {tables.length > 0 && (
        <div className="flex flex-wrap items-center justify-center gap-5 pt-2 text-xs font-medium text-slate-600">
          <span className="inline-flex items-center gap-2">
            <span className="size-3 rounded bg-emerald-100 ring-1 ring-emerald-300" />
            Libre ({free})
          </span>
          <span className="inline-flex items-center gap-2">
            <span className="size-3 rounded bg-indigo-100 ring-1 ring-indigo-300" />
            Ocupada ({occupiedCount})
          </span>
          <span className="inline-flex items-center gap-2">
            <span className="size-3 rounded bg-amber-100 ring-1 ring-amber-300" />
            No pagó ({unpaidCount})
          </span>
        </div>
      )}
    </section>
  );
}
