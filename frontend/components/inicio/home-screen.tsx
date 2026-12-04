"use client";

import { useState } from "react";
import Link from "next/link";

import { NxEmpty, NxIcon, NxPage, type NxIconName } from "@/components/nexa/nx";
import { api, type PaymentMethod } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP, formatQty } from "@/lib/format";
import { canOpen } from "@/lib/route-permissions";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

const METHOD: Record<PaymentMethod, string> = {
  EFECTIVO: "Efectivo",
  DATAFONO: "Datáfono",
  QR: "Nequi / QR",
  TRANSFERENCIA: "Transferencia",
  CREDITO: "Fiado",
};

/** Minutos que un pedido puede esperar antes de verse como demorado. */
const LATE_MIN = 20;

function todayIso(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

const hour = (iso: string) => new Date(iso).toLocaleTimeString("es-CO", { hour: "2-digit", minute: "2-digit" });
const minutesSince = (iso: string) => Math.max(0, Math.round((Date.now() - new Date(iso).getTime()) / 60000));
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

type Alert = { tone: "red" | "amber" | "violet" | "blue"; title: string; detail: string; href: string; action: string };

/** Inicio del diseño definitivo: lo del día, accesos rápidos y lo que requiere atención. */
export function HomeScreen() {
  const branch = useCurrentBranch();
  const { can, usesTables, features } = useSession();
  const [today] = useState(todayIso);
  const ctx = { usesCredit: features.uses_credit, usesWarehouses: features.uses_warehouses };
  const may = (href: string) => canOpen(href, can, ctx);

  const dash = useApi(() => api.reports.dashboard({ branchId: branch.id, from: today, to: today }), `home-dash-${branch.id}-${today}`);
  const sales = useApi(
    () =>
      may("/ordenes")
        ? api.sales.history({ branch_id: branch.id, from: today, to: today, status: "COBRADA", page_size: 6 })
        : Promise.resolve(null),
    `home-sales-${branch.id}-${today}`,
  );
  const orders = useApi(
    () => (may("/pedidos") ? api.whatsappOrders.list(branch.id) : Promise.resolve([])),
    `home-orders-${branch.id}`,
  );
  const tabs = useApi(
    () => (usesTables && may("/cuentas") ? api.accounts.list(branch.id) : Promise.resolve([])),
    `home-tabs-${branch.id}-${usesTables}`,
  );
  const refunds = useApi(
    () => (can("pos:refund") ? api.refunds.list(branch.id, "PENDIENTE") : Promise.resolve([])),
    `home-refunds-${branch.id}`,
  );
  const adjustments = useApi(
    () =>
      can("inventory:adjust_approve") ? api.inventory.adjustments.list({ branch_id: branch.id }) : Promise.resolve([]),
    `home-adjust-${branch.id}`,
  );

  const k = dash.data?.kpis;
  const revenue = Number(k?.gross_sale ?? 0);
  const count = k?.sales_count ?? 0;
  const low = dash.data?.low_stock ?? [];
  const active = (orders.data ?? []).filter((o) => o.status !== "ENTREGADO" && o.status !== "CANCELADO");
  const late = active.filter((o) => o.status !== "EN_CAMINO" && minutesSince(o.created_at) > LATE_MIN);
  const openTabs = (tabs.data ?? []).filter((t) => t.status === "ABIERTA" || t.status === "NO_PAGO");
  const openDue = openTabs.reduce((s, t) => s + Number(t.total), 0);
  const pendingAdjust = (adjustments.data ?? []).filter((a) => a.status === "PENDIENTE" && a.branch_id === branch.id);
  const overdue = dash.data?.overdue_receivables;

  const kpis: { title: string; value: string; detail: string; warn?: boolean }[] = [
    {
      title: "Ventas de hoy",
      value: formatCOP(revenue),
      detail: count
        ? `${plural(count, "venta", "ventas")} · ticket promedio ${formatCOP(Number(k?.avg_ticket ?? 0))}`
        : "Aún no hay ventas cobradas",
    },
    ...(usesTables
      ? [
          {
            title: "Mesas ocupadas",
            value: String(openTabs.length),
            detail: openTabs.length ? `${formatCOP(openDue)} por cobrar` : "Salón disponible",
          },
        ]
      : []),
    {
      title: "Pedidos activos",
      value: String(active.length),
      detail: late.length ? `${late.length} con más de ${LATE_MIN} min` : "Sin demoras",
    },
    {
      title: "Existencias bajas",
      value: String(low.length),
      detail: low.length
        ? low
            .slice(0, 2)
            .map((p) => p.name)
            .join(", ") + (low.length > 2 ? "…" : "")
        : "Todo en orden",
      warn: low.length > 0,
    },
  ];

  type Quick = { href: string; icon: NxIconName; title: string; detail: string; primary?: boolean };
  const quick = (
    [
      { href: "/pos", icon: "bag", title: "Nueva venta", detail: "Mostrador o para llevar", primary: true },
      ...(usesTables ? [{ href: "/cuentas", icon: "table", title: "Abrir mesa", detail: "Ver el salón" } as Quick] : []),
      { href: "/pedidos", icon: "truck", title: "Domicilios", detail: "Pedidos por entregar" },
      { href: "/ordenes", icon: "receipt", title: "Cobros del día", detail: "Ventas y documentos" },
    ] satisfies Quick[]
  ).filter((q) => may(q.href));

  const alerts: Alert[] = [
    ...openTabs
      .filter((t) => t.status === "NO_PAGO")
      .map((t) => ({
        tone: "violet" as const,
        title: `${t.table_code ? `Mesa ${t.table_code}` : (t.account_name ?? "Cuenta")} quedó sin pagar`,
        detail: `${formatCOP(Number(t.total))} · ${t.reported_by_name ?? t.opened_by_name}`,
        href: "/cuentas",
        action: "Resolver",
      })),
    ...late.map((o) => ({
      tone: "red" as const,
      title: `${o.code} lleva ${minutesSince(o.created_at)} min`,
      detail: `${o.pickup ? "Recogida" : "Domicilio"} · ${o.contact_name ?? o.contact_phone ?? o.wa_phone ?? "Cliente"}`,
      href: "/pedidos",
      action: "Ver",
    })),
    ...(refunds.data?.length
      ? [
          {
            tone: "blue" as const,
            title: plural(refunds.data.length, "devolución por aprobar", "devoluciones por aprobar"),
            detail: "Esperan tu autorización",
            href: "/ordenes/devoluciones",
            action: "Revisar",
          },
        ]
      : []),
    ...(pendingAdjust.length
      ? [
          {
            tone: "blue" as const,
            title: plural(pendingAdjust.length, "ajuste de inventario por aprobar", "ajustes de inventario por aprobar"),
            detail: "Pérdidas y sobrantes reportados",
            href: "/inventario/ajustes",
            action: "Revisar",
          },
        ]
      : []),
    ...(overdue && overdue.count > 0 && may("/cartera")
      ? [
          {
            tone: "amber" as const,
            title: plural(overdue.count, "fiado vencido", "fiados vencidos"),
            detail: `${formatCOP(Number(overdue.amount))} por cobrar`,
            href: "/cartera",
            action: "Ver",
          },
        ]
      : []),
    ...low.map((p) => {
      const out = Number(p.on_hand) <= 0;
      return {
        tone: out ? ("red" as const) : ("amber" as const),
        title: out ? `${p.name} agotado` : `Quedan ${formatQty(p.on_hand)} de ${p.name}`,
        detail: p.location_name,
        href: "/inventario",
        action: "Revisar",
      };
    }),
  ].filter((a) => may(a.href));

  const date = new Date().toLocaleDateString("es-CO", { weekday: "long", day: "numeric", month: "long" });
  const salesRows = sales.data?.items ?? [];

  return (
    <NxPage title="Inicio" subtitle={`${branch.name} · ${date}`}>
      <div className="nxkpis">
        {kpis.map((x) => (
          <div key={x.title} className={`nxkpi${x.warn ? " warn" : ""}`}>
            <span>{x.title}</span>
            <b>{dash.loading && !dash.data ? "—" : x.value}</b>
            <small>{x.detail}</small>
          </div>
        ))}
      </div>

      <div className="nxquick">
        {quick.map((q) => (
          <Link key={q.href} href={q.href} className={`nxq${q.primary ? " primary" : ""}`}>
            <i>
              <NxIcon name={q.icon} size={20} />
            </i>
            <span>
              <b>{q.title}</b>
              <small>{q.detail}</small>
            </span>
          </Link>
        ))}
      </div>

      <div className="nxcols">
        <div>
          {usesTables && may("/cuentas") && (
            <section className="nxpanel">
              <div className="nxph">
                <div>
                  <h2>Mesas abiertas</h2>
                  <p>
                    {openTabs.length
                      ? plural(openTabs.length, "cuenta abierta", "cuentas abiertas")
                      : "No hay cuentas abiertas"}
                  </p>
                </div>
                <Link href="/cuentas" className="nxlink">
                  Ver salón
                </Link>
              </div>
              {openTabs.length ? (
                <ul className="nxlist">
                  {openTabs.map((t) => (
                    <li key={t.id}>
                      <Link href="/cuentas" className="nxrow">
                        <div>
                          <b>{t.table_code ? `Mesa ${t.table_code}` : (t.account_name ?? "Cuenta")}</b>{" "}
                          <span className={`nxtag ${t.status === "NO_PAGO" ? "violet" : "blue"}`}>
                            {t.status === "NO_PAGO" ? "Sin pagar" : "Ocupada"}
                          </span>
                          <small>
                            {t.opened_by_name} · desde las {hour(t.opened_at)}
                          </small>
                        </div>
                        <span className="amt">{formatCOP(Number(t.total))}</span>
                      </Link>
                    </li>
                  ))}
                </ul>
              ) : (
                <NxEmpty icon="table" title="Salón libre" text="Abrí una mesa desde el salón." />
              )}
            </section>
          )}

          {may("/ordenes") && (
            <section className="nxpanel">
              <div className="nxph">
                <div>
                  <h2>Últimas ventas</h2>
                  <p>Cobradas hoy en esta sede</p>
                </div>
                <Link href="/ordenes" className="nxlink">
                  Ver todas
                </Link>
              </div>
              {salesRows.length ? (
                <ul className="nxlist">
                  {salesRows.map((s) => (
                    <li key={s.id}>
                      <Link href="/ordenes" className="nxrow">
                        <div>
                          <b>{s.receipt_number}</b>
                          <small>
                            {hour(s.created_at)} · {s.customer_label} · {s.methods.map((m) => METHOD[m] ?? m).join(" + ")}
                          </small>
                        </div>
                        <span className="amt">{formatCOP(Number(s.total))}</span>
                      </Link>
                    </li>
                  ))}
                </ul>
              ) : (
                <NxEmpty icon="receipt" title="Sin ventas todavía" text="Las ventas cobradas aparecerán aquí." />
              )}
            </section>
          )}
        </div>

        <div>
          <section className="nxpanel">
            <div className="nxph">
              <div>
                <h2>Requiere atención</h2>
                <p>{alerts.length ? plural(alerts.length, "pendiente", "pendientes") : "Nada pendiente"}</p>
              </div>
            </div>
            {alerts.length ? (
              alerts.slice(0, 7).map((a, i) => (
                <div key={i} className="nxalert">
                  <i className={a.tone} />
                  <div>
                    <b>{a.title}</b>
                    <small>{a.detail}</small>
                  </div>
                  <Link href={a.href} className="nxbtn">
                    {a.action}
                  </Link>
                </div>
              ))
            ) : (
              <NxEmpty icon="eye" title="Todo al día" text="Sin cuentas pendientes, demoras ni existencias bajas." />
            )}
          </section>
        </div>
      </div>
    </NxPage>
  );
}
