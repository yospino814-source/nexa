"use client";

import { useState } from "react";

import { NxIcon } from "@/components/nexa/nx";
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
 * Salón del POS (`pvSalon` del diseño): resumen de mesas y grilla para abrir
 * o continuar la comanda de cada una. Las zonas (Salón, Terraza…) salen de la mesa;
 * sin zona, la mesa va en la principal.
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
  /** Cuentas vivas de la sede (abiertas y reportadas como no pagadas). */
  accounts: AccountSummary[];
  loading: boolean;
  busyTableId: string | null;
  /** `pos:order`: abrir una mesa libre. */
  canOpen: boolean;
  onPick: (table: TableInfo) => void;
}) {
  const accountOf = (t: TableInfo) =>
    accounts.find((a) => (t.account_id && a.id === t.account_id) || a.table_id === t.id) ?? null;
  const zoneOf = (t: TableInfo) => t.zone?.trim() || "Salón";
  const zones = Array.from(new Set(tables.map(zoneOf)));
  const [zonePick, setZonePick] = useState<string | null>(null);
  // Si la zona elegida ya no existe, se vuelve a la primera.
  const zone = zonePick && zones.includes(zonePick) ? zonePick : (zones[0] ?? null);
  const shown = zones.length > 1 ? tables.filter((t) => zoneOf(t) === zone) : tables;
  const free = tables.filter((t) => t.status === "LIBRE").length;
  const busy = tables.length - free;
  const due = accounts
    .filter((a) => a.table_id && a.status === "ABIERTA")
    .reduce((s, a) => s + Number(a.total), 0);

  return (
    <section className="pvsalon" aria-label="Salón">
      <div className="pvsum">
        <div className="pvsumi libre">
          <i />
          <span>Libres</span>
          <b>{free}</b>
        </div>
        <div className="pvsumi ocupada">
          <i />
          <span>Ocupadas</span>
          <b>{busy}</b>
        </div>
        <div className="pvsumi money">
          <span>Por cobrar en mesas</span>
          <b>{formatCOP(due)}</b>
        </div>
      </div>

      {zones.length > 1 && (
        <div className="pvzones" role="tablist" aria-label="Zonas del salón">
          {zones.map((z) => {
            const list = tables.filter((t) => zoneOf(t) === z);
            return (
              <button key={z} type="button" role="tab" aria-selected={z === zone} className={z === zone ? "on" : ""} onClick={() => setZonePick(z)}>
                {z} <span>{list.filter((t) => t.status === "LIBRE").length}/{list.length}</span>
              </button>
            );
          })}
        </div>
      )}

      {loading && tables.length === 0 ? (
        <div className="pvempty">
          <b>Cargando el salón…</b>
        </div>
      ) : tables.length === 0 ? (
        <div className="pvempty">
          <NxIcon name="table" size={28} />
          <b>Todavía no hay mesas</b>
          <span>Creá las mesas de la sede en Configuración › Negocio para atenderlas desde aquí.</span>
        </div>
      ) : (
        <div className="pvtables">
          {shown.map((t) => {
            const acc = t.status === "OCUPADA" ? accountOf(t) : null;
            const unpaid = acc?.status === "NO_PAGO";
            const state = t.status === "LIBRE" ? "libre" : unpaid ? "pendiente" : "ocupada";
            const label = t.status === "LIBRE" ? "Libre" : unpaid ? "No pagó" : "Ocupada";
            const num = tableNumber(t.code);
            return (
              <button
                key={t.id}
                type="button"
                className={`pvtable ${state}`}
                disabled={busyTableId === t.id || (t.status === "LIBRE" && !canOpen)}
                onClick={() => onPick(t)}
                aria-label={`Mesa ${t.code}, ${label}${acc ? `, ${formatCOP(Number(acc.total))}` : ""}`}
              >
                <span className="pvtn">{num}</span>
                <span className="pvtst">{label}</span>
                {t.seats ? <span className="pvtseats">{t.seats} puestos</span> : null}
                {t.status === "LIBRE" ? (
                  <span className="pvtopen">
                    <NxIcon name="plus" size={14} /> {busyTableId === t.id ? "Abriendo…" : "Abrir mesa"}
                  </span>
                ) : acc ? (
                  <>
                    <b className="pvtamt">{formatCOP(Number(acc.total))}</b>
                    <span className="pvtinfo">
                      <NxIcon name="user" size={13} /> {initials(acc.opened_by_name)} · {minutesSince(acc.opened_at)}
                    </span>
                  </>
                ) : (
                  <span className="pvtinfo">Cuenta abierta</span>
                )}
              </button>
            );
          })}
        </div>
      )}

      {tables.length > 0 && (
        <p className="pvleg" aria-hidden>
          <span><i className="libre" />Libre ({free})</span>
          <span><i className="ocupada" />Ocupada ({tables.filter((t) => t.status === "OCUPADA" && accountOf(t)?.status !== "NO_PAGO").length})</span>
          <span><i className="pendiente" />No pagó ({tables.filter((t) => accountOf(t)?.status === "NO_PAGO").length})</span>
        </p>
      )}
    </section>
  );
}
