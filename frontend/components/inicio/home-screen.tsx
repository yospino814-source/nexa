"use client";

import { useEffect, useMemo, useRef, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  AlertTriangle,
  ArrowRight,
  Banknote,
  BarChart3,
  Calendar,
  Check,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  ClipboardList,
  CreditCard,
  Package,
  PlusCircle,
  ReceiptText,
  TrendingUp,
  Truck,
  Upload,
  User,
  UtensilsCrossed,
} from "lucide-react";

import { ExecTopbar } from "@/components/nexa/exec-topbar";
import { api, type PaymentMethod } from "@/lib/api";
import { deliveryApi } from "@/lib/api/delivery";
import { useApi } from "@/lib/api/use-api";
import { BUSINESS_LABEL } from "@/lib/design-nav";
import { formatCOP, formatQty } from "@/lib/format";
import { canOpen } from "@/lib/route-permissions";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

import { RetailHomeContent } from "./retail-home-content";

const METHOD_META: Record<
  PaymentMethod,
  { label: string; badgeClass: string; icon: "cash" | "card" }
> = {
  EFECTIVO: {
    label: "Efectivo",
    badgeClass: "bg-emerald-50 text-emerald-700 ring-1 ring-emerald-200/70",
    icon: "cash",
  },
  DATAFONO: {
    label: "Tarjeta",
    badgeClass: "bg-blue-50 text-blue-700 ring-1 ring-blue-200/70",
    icon: "card",
  },
  QR: {
    label: "Nequi / QR",
    badgeClass: "bg-violet-50 text-violet-700 ring-1 ring-violet-200/70",
    icon: "card",
  },
  TRANSFERENCIA: {
    label: "Transferencia",
    badgeClass: "bg-indigo-50 text-indigo-700 ring-1 ring-indigo-200/70",
    icon: "card",
  },
  CREDITO: {
    label: "Fiado",
    badgeClass: "bg-amber-50 text-amber-800 ring-1 ring-amber-200/70",
    icon: "cash",
  },
};

const LATE_MIN = 20;

type DateRangeKey = "today" | "yesterday" | "week";

function isoDateOffset(daysAgo: number): string {
  const d = new Date();
  d.setDate(d.getDate() - daysAgo);
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

const formatHour = (iso: string) =>
  new Date(iso).toLocaleTimeString("es-CO", { hour: "numeric", minute: "2-digit" });

const minutesSince = (iso: string) =>
  Math.max(0, Math.round((Date.now() - new Date(iso).getTime()) / 60000));

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

type AlertItem = {
  tone: "red" | "amber" | "violet" | "blue";
  title: string;
  detail: string;
  href: string;
  action: string;
};

/** Ilustración de mesa con dos sillas y lámpara para estado "Salón libre". */
function TableIllustration() {
  return (
    <div className="mx-auto grid size-24 place-items-center rounded-full bg-indigo-50/90">
      <svg viewBox="0 0 80 80" className="size-16 text-indigo-400" fill="none" aria-hidden>
        <line x1="40" y1="8" x2="40" y2="20" stroke="currentColor" strokeWidth="1.6" />
        <path d="M32 27c0-4.4 3.6-7 8-7s8 2.6 8 7H32Z" fill="#6366F1" fillOpacity="0.85" />
        <path
          d="M17 44v18M17 53h9v9M17 47h7"
          stroke="#64748B"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <path
          d="M63 44v18M63 53h-9v9M63 47h-7"
          stroke="#64748B"
          strokeWidth="2.2"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
        <rect x="27" y="47" width="26" height="3.5" rx="1.75" fill="#475569" />
        <line x1="40" y1="50.5" x2="40" y2="62" stroke="#475569" strokeWidth="2.5" strokeLinecap="round" />
        <line x1="33" y1="62" x2="47" y2="62" stroke="#475569" strokeWidth="2.5" strokeLinecap="round" />
      </svg>
    </div>
  );
}

/**
 * Inicio adaptable en tiempo real:
 * - Con mesas activas (`usesTables = true`): vista operativa con Mesas abiertas, Pedidos y Ventas.
 * - Sin mesas (`usesTables = false`): vista retail con Ventas del día, Top productos, Alertas, Resumen de caja y Actividad.
 */
export function HomeScreen() {
  const router = useRouter();
  const branch = useCurrentBranch();
  const { can, usesTables, features, businessType } = useSession();

  const [range, setRange] = useState<DateRangeKey>("today");
  const [liveTick, setLiveTick] = useState(0);
  const alertsRef = useRef<HTMLElement | null>(null);

  const todayIso = isoDateOffset(0);
  const yesterdayIso = isoDateOffset(1);
  const monthAgoIso = isoDateOffset(30);

  const { from, to, periodLabel } = useMemo(() => {
    if (range === "yesterday") {
      const d = new Date();
      d.setDate(d.getDate() - 1);
      return {
        from: yesterdayIso,
        to: yesterdayIso,
        periodLabel: `Ayer, ${d.toLocaleDateString("es-CO", { day: "numeric", month: "long" })}`,
      };
    }
    if (range === "week") {
      return {
        from: isoDateOffset(6),
        to: todayIso,
        periodLabel: "Últimos 7 días",
      };
    }
    return {
      from: todayIso,
      to: todayIso,
      periodLabel: `Hoy, ${new Date().toLocaleDateString("es-CO", { day: "numeric", month: "long" })}`,
    };
  }, [range, todayIso, yesterdayIso]);

  // Refresco automático en tiempo real cada 15 s (solo pestaña visible) y al volver al foco.
  useEffect(() => {
    const refresh = () => {
      if (document.visibilityState === "visible") {
        setLiveTick((t) => t + 1);
      }
    };
    const id = window.setInterval(refresh, 15_000);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(id);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, []);

  const ctx = { usesCredit: features.uses_credit, usesWarehouses: features.uses_warehouses };
  const may = (href: string) => canOpen(href, can, ctx);

  const dash = useApi(
    () => api.reports.dashboard({ branchId: branch.id, from, to }),
    `home-dash-${branch.id}-${from}-${to}-${liveTick}`,
  );
  const todaySales = useApi(
    () =>
      may("/ordenes")
        ? api.sales.history({ branch_id: branch.id, from, to, status: "COBRADA", page_size: 5 })
        : Promise.resolve(null),
    `home-sales-today-${branch.id}-${from}-${to}-${liveTick}`,
  );
  const recentSales = useApi(
    () =>
      may("/ordenes")
        ? api.sales.history({
            branch_id: branch.id,
            from: monthAgoIso,
            to: todayIso,
            status: "COBRADA",
            page_size: 5,
          })
        : Promise.resolve(null),
    `home-sales-recent-${branch.id}-${todayIso}-${liveTick}`,
  );
  const cashCurrent = useApi(
    () => (!usesTables && may("/caja") ? api.cash.current(branch.id).catch(() => null) : Promise.resolve(null)),
    `home-cash-${branch.id}-${usesTables}-${liveTick}`,
  );
  const waOrders = useApi(
    () => (usesTables && may("/pedidos") ? api.whatsappOrders.list(branch.id) : Promise.resolve([])),
    `home-wa-orders-${branch.id}-${usesTables}-${liveTick}`,
  );
  const deliveryJobs = useApi(
    () =>
      usesTables && (can("delivery:read") || can("delivery:dispatch"))
        ? deliveryApi.listJobs(branch.id).catch(() => [])
        : Promise.resolve([]),
    `home-delivery-jobs-${branch.id}-${usesTables}-${liveTick}`,
  );
  const tabs = useApi(
    () => (usesTables && may("/cuentas") ? api.accounts.list(branch.id) : Promise.resolve([])),
    `home-tabs-${branch.id}-${usesTables}-${liveTick}`,
  );
  const refunds = useApi(
    () => (can("pos:refund") ? api.refunds.list(branch.id, "PENDIENTE") : Promise.resolve([])),
    `home-refunds-${branch.id}-${liveTick}`,
  );
  const adjustments = useApi(
    () =>
      can("inventory:adjust_approve")
        ? api.inventory.adjustments.list({ branch_id: branch.id })
        : Promise.resolve([]),
    `home-adjust-${branch.id}-${liveTick}`,
  );

  const k = dash.data?.kpis;
  const kp = dash.data?.kpis_previous;
  const revenue = Number(k?.gross_sale ?? 0);
  const prevRevenue = Number(kp?.gross_sale ?? 0);
  const deltaPct =
    prevRevenue > 0 ? Math.round(((revenue - prevRevenue) / prevRevenue) * 100) : 0;

  const salesCount = k?.sales_count ?? 0;
  const low = dash.data?.low_stock ?? [];

  const activeWa = (waOrders.data ?? []).filter(
    (o) => o.status !== "ENTREGADO" && o.status !== "CANCELADO",
  );
  const activeDelivery = (deliveryJobs.data ?? []).filter(
    (j) => !["DELIVERED", "CANCELLED", "RETURNED_TO_STORE"].includes(j.status),
  );
  const activeOrdersCount = activeWa.length + activeDelivery.length;
  const lateWa = activeWa.filter(
    (o) => o.status !== "EN_CAMINO" && minutesSince(o.created_at) > LATE_MIN,
  );

  const openTabs = (tabs.data ?? []).filter(
    (t) => t.status === "ABIERTA" || t.status === "NO_PAGO",
  );
  const openDue = openTabs.reduce((s, t) => s + Number(t.total), 0);
  const pendingAdjust = (adjustments.data ?? []).filter(
    (a) => a.status === "PENDIENTE" && a.branch_id === branch.id,
  );
  const overdue = dash.data?.overdue_receivables;

  const alerts: AlertItem[] = [
    ...openTabs
      .filter((t) => t.status === "NO_PAGO")
      .map((t) => ({
        tone: "violet" as const,
        title: `${t.table_code ? `Mesa ${t.table_code}` : (t.account_name ?? "Cuenta")} quedó sin pagar`,
        detail: `${formatCOP(Number(t.total))} · ${t.reported_by_name ?? t.opened_by_name}`,
        href: "/cuentas",
        action: "Resolver",
      })),
    ...lateWa.map((o) => ({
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
            detail: "Esperan su autorización",
            href: "/ordenes/devoluciones",
            action: "Revisar",
          },
        ]
      : []),
    ...(pendingAdjust.length
      ? [
          {
            tone: "blue" as const,
            title: plural(
              pendingAdjust.length,
              "ajuste de inventario por aprobar",
              "ajustes de inventario por aprobar",
            ),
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

  const todayRows = todaySales.data?.items ?? [];
  const recentRows = recentSales.data?.items ?? [];
  const fullDate = new Date().toLocaleDateString("es-CO", {
    weekday: "long",
    day: "numeric",
    month: "long",
  });

  return (
    <div className="flex min-h-screen flex-col bg-[#F5F7FB] text-slate-900">
      <ExecTopbar
        hasAlerts={alerts.length > 0}
        onBellClick={() => alertsRef.current?.scrollIntoView({ behavior: "smooth", block: "center" })}
      />

      {/* Contenido principal ajustado a pantalla completa */}
      <div className="flex w-full flex-1 flex-col gap-3.5 px-5 py-4">
        {/* Encabezado + selector de fecha */}
        <div className="flex flex-wrap items-end justify-between gap-3">
          <div>
            <p className="text-xs font-medium text-slate-500">
              {branch.name} / {BUSINESS_LABEL[businessType]}
            </p>
            <h1 className="text-2xl font-bold tracking-tight text-slate-900">Inicio</h1>
            <p className="text-xs text-slate-500">
              {fullDate}
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2">
          {may("/inventario") && (
            <Link href="/inventario" className="inline-flex min-h-10 items-center gap-2 rounded-xl border border-slate-200 bg-white px-3 text-sm font-medium text-slate-700 hover:bg-slate-50">
              <Package className="size-4" /> Productos
            </Link>
          )}
          {may("/inventario/importar") && (
            <Link href="/inventario/importar" className="inline-flex min-h-10 items-center gap-2 rounded-xl bg-indigo-50 px-3 text-sm font-semibold text-indigo-700 hover:bg-indigo-100">
              <Upload className="size-4" /> Importar Excel o CSV
            </Link>
          )}
          <DropdownMenu>
            <DropdownMenuTrigger className="inline-flex h-10 items-center gap-2 rounded-xl border border-slate-200 bg-white px-3.5 text-sm font-medium text-slate-700 shadow-2xs transition hover:bg-slate-50">
              <Calendar className="size-4 text-slate-500" />
              <span>{periodLabel}</span>
              <ChevronDown className="size-3.5 text-slate-400" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onClick={() => setRange("today")}>Hoy</DropdownMenuItem>
              <DropdownMenuItem onClick={() => setRange("yesterday")}>Ayer</DropdownMenuItem>
              <DropdownMenuItem onClick={() => setRange("week")}>Últimos 7 días</DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
          </div>
        </div>

        {!usesTables ? (
          <RetailHomeContent
            dash={dash.data ?? null}
            loading={dash.loading}
            cash={cashCurrent.data ?? null}
            recentSales={recentRows}
            pendingAdjustCount={pendingAdjust.length}
            pendingRefundsCount={refunds.data?.length ?? 0}
            may={may}
          />
        ) : (
          <>
            {/* Fila 1: 4 KPIs (modo con mesas) */}
            <div className="grid gap-3.5 sm:grid-cols-2 xl:grid-cols-4">
              <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
                <div className="flex items-start gap-3.5">
                  <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                    <BarChart3 className="size-5" />
                  </span>
                  <div>
                    <p className="text-xs font-medium text-slate-500">Ventas de hoy</p>
                    <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                      {dash.loading && !dash.data ? "—" : formatCOP(revenue)}
                    </p>
                    <p className="mt-0.5 text-xs text-slate-500">
                      {salesCount
                        ? `${plural(salesCount, "venta", "ventas")} · prom. ${formatCOP(Number(k?.avg_ticket ?? 0))}`
                        : "Aún no hay ventas cobradas"}
                    </p>
                  </div>
                </div>
                <span
                  className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                    deltaPct >= 0
                      ? "bg-emerald-50 text-emerald-700"
                      : "bg-rose-50 text-rose-700"
                  }`}
                >
                  {deltaPct >= 0 ? `↑ ${deltaPct}%` : `↓ ${Math.abs(deltaPct)}%`}
                </span>
              </div>

              <div className="flex items-start gap-3.5 rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
                <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                  <UtensilsCrossed className="size-5" />
                </span>
                <div>
                  <p className="text-xs font-medium text-slate-500">Mesas ocupadas</p>
                  <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                    {openTabs.length}
                  </p>
                  <p className="mt-0.5 text-xs text-slate-500">
                    {openTabs.length ? `${formatCOP(openDue)} por cobrar` : "Salón disponible"}
                  </p>
                </div>
              </div>

              <div className="flex items-start gap-3.5 rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
                <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                  <ClipboardList className="size-5" />
                </span>
                <div>
                  <p className="text-xs font-medium text-slate-500">Pedidos activos</p>
                  <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                    {activeOrdersCount}
                  </p>
                  <p className="mt-0.5 text-xs text-slate-500">
                    {lateWa.length ? `${lateWa.length} con más de ${LATE_MIN} min` : "Sin demoras"}
                  </p>
                </div>
              </div>

              <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
                <div className="flex items-start gap-3.5">
                  <span
                    className={`grid size-11 shrink-0 place-items-center rounded-xl ${
                      low.length > 0
                        ? "bg-amber-50 text-amber-600"
                        : "bg-emerald-50 text-emerald-600"
                    }`}
                  >
                    <Package className="size-5" />
                  </span>
                  <div>
                    <p className="text-xs font-medium text-slate-500">Existencias bajas</p>
                    <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                      {low.length}
                    </p>
                    <p className="mt-0.5 line-clamp-1 text-xs text-slate-500">
                      {low.length ? low.slice(0, 2).map((p) => p.name).join(", ") : "Todo en orden"}
                    </p>
                  </div>
                </div>
                {low.length === 0 ? (
                  <span className="grid size-6 place-items-center rounded-full bg-emerald-50 text-emerald-600">
                    <Check className="size-3.5" />
                  </span>
                ) : (
                  <span className="rounded-full bg-amber-50 px-2 py-0.5 text-[11px] font-semibold text-amber-700">
                    Revisar
                  </span>
                )}
              </div>
            </div>

            {/* Fila 2: 4 Accesos rápidos */}
            <div className="grid gap-3.5 sm:grid-cols-2 xl:grid-cols-4">
              {may("/pos") && (
                <Link
                  href="/pos"
                  className="group flex items-center justify-between rounded-2xl bg-gradient-to-r from-[#2D45E8] to-[#3B5BFF] px-4 py-3 text-white shadow-sm transition hover:brightness-105"
                >
                  <span className="flex items-center gap-3.5">
                    <span className="grid size-10 place-items-center rounded-xl bg-white/15">
                      <PlusCircle className="size-5" />
                    </span>
                    <span>
                      <span className="block text-sm font-semibold">Nueva venta</span>
                      <span className="block text-xs text-indigo-100">Mostrador o para llevar</span>
                    </span>
                  </span>
                  <ChevronRight className="size-4 text-indigo-100 transition group-hover:translate-x-0.5" />
                </Link>
              )}

              {may("/cuentas") && (
                <Link
                  href="/salon"
                  className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-4 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
                >
                  <span className="flex items-center gap-3.5">
                    <span className="grid size-10 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                      <UtensilsCrossed className="size-5" />
                    </span>
                    <span>
                      <span className="block text-sm font-semibold text-slate-900">Abrir mesa</span>
                      <span className="block text-xs text-slate-500">Ver el salón</span>
                    </span>
                  </span>
                  <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
                </Link>
              )}

              {may("/domicilios") && (
                <Link
                  href="/domicilios"
                  className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-4 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
                >
                  <span className="flex items-center gap-3.5">
                    <span className="grid size-10 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                      <Truck className="size-5" />
                    </span>
                    <span>
                      <span className="block text-sm font-semibold text-slate-900">Domicilios</span>
                      <span className="block text-xs text-slate-500">Pedidos por entregar</span>
                    </span>
                  </span>
                  <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
                </Link>
              )}

              {may("/ordenes") && (
                <Link
                  href="/ordenes"
                  className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-4 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
                >
                  <span className="flex items-center gap-3.5">
                    <span className="grid size-10 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                      <ReceiptText className="size-5" />
                    </span>
                    <span>
                      <span className="block text-sm font-semibold text-slate-900">Cobros del día</span>
                      <span className="block text-xs text-slate-500">Ventas y documentos</span>
                    </span>
                  </span>
                  <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
                </Link>
              )}
            </div>

            {/* Fila 3 y 4: 4 paneles en grilla 2x2 */}
            <div className="grid flex-1 gap-3.5 lg:grid-cols-2">
              <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-start gap-2.5">
                    <UtensilsCrossed className="mt-0.5 size-4 text-slate-600" />
                    <div>
                      <h2 className="text-base font-semibold text-slate-900">Mesas abiertas</h2>
                      <p className="text-xs text-slate-500">Mesas activas en el salón</p>
                    </div>
                  </div>
                  <Link
                    href="/salon"
                    className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
                  >
                    Ver salón
                    <ArrowRight className="size-3.5" />
                  </Link>
                </div>

                {openTabs.length > 0 ? (
                  <ul className="mt-4 divide-y divide-slate-100">
                    {openTabs.slice(0, 5).map((t) => (
                      <li key={t.id}>
                        <Link
                          href="/cuentas"
                          className="flex items-center justify-between py-2.5 text-sm transition hover:bg-slate-50/70"
                        >
                          <div>
                            <span className="font-semibold text-slate-900">
                              {t.table_code ? `Mesa ${t.table_code}` : (t.account_name ?? "Cuenta")}
                            </span>
                            <span
                              className={`ml-2 rounded-full px-2 py-0.5 text-[11px] font-medium ${
                                t.status === "NO_PAGO"
                                  ? "bg-violet-50 text-violet-700"
                                  : "bg-blue-50 text-blue-700"
                              }`}
                            >
                              {t.status === "NO_PAGO" ? "Sin pagar" : "Ocupada"}
                            </span>
                            <p className="text-xs text-slate-500">
                              {t.opened_by_name} · desde las {formatHour(t.opened_at)}
                            </p>
                          </div>
                          <span className="font-semibold text-slate-900 tabular-nums">
                            {formatCOP(Number(t.total))}
                          </span>
                        </Link>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <div className="my-auto flex flex-col items-center py-3 text-center">
                    <TableIllustration />
                    <p className="mt-3 text-sm font-semibold text-slate-900">Salón libre</p>
                    <p className="mt-0.5 text-xs text-slate-500">Abre una mesa desde el salón.</p>
                    <Link
                      href="/salon"
                      className="mt-3 inline-flex items-center gap-1.5 rounded-xl bg-indigo-50 px-4 py-2 text-xs font-semibold text-indigo-700 transition hover:bg-indigo-100"
                    >
                      <UtensilsCrossed className="size-3.5" />
                      Abrir mesa
                    </Link>
                  </div>
                )}
              </section>

              <section
                ref={alertsRef}
                className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs"
              >
                <div className="flex items-start gap-2.5">
                  <span className="grid size-7 shrink-0 place-items-center rounded-lg bg-amber-50 text-amber-600">
                    <AlertTriangle className="size-4" />
                  </span>
                  <div>
                    <h2 className="text-base font-semibold text-slate-900">Requiere atención</h2>
                    <p className="text-xs text-slate-500">Alertas y pendientes importantes</p>
                  </div>
                </div>

                {alerts.length > 0 ? (
                  <ul className="mt-4 space-y-2">
                    {alerts.slice(0, 5).map((a, idx) => (
                      <li key={`${a.href}-${idx}`}>
                        <Link
                          href={a.href}
                          className="flex items-center justify-between gap-3 rounded-xl border border-slate-100 bg-slate-50/70 px-3.5 py-2.5 transition hover:border-slate-200 hover:bg-slate-50"
                        >
                          <div className="flex items-start gap-2.5">
                            <span
                              className={`mt-1 size-2 shrink-0 rounded-full ${
                                a.tone === "red"
                                  ? "bg-rose-500"
                                  : a.tone === "amber"
                                    ? "bg-amber-500"
                                    : a.tone === "violet"
                                      ? "bg-violet-500"
                                      : "bg-blue-500"
                              }`}
                            />
                            <div>
                              <p className="text-sm font-medium text-slate-900">{a.title}</p>
                              <p className="text-xs text-slate-500">{a.detail}</p>
                            </div>
                          </div>
                          <span className="shrink-0 text-xs font-semibold text-indigo-600">
                            {a.action}
                          </span>
                        </Link>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <div className="mt-4 flex items-center gap-3.5 rounded-xl border border-emerald-100 bg-emerald-50/70 px-4 py-4">
                    <span className="grid size-9 shrink-0 place-items-center rounded-full bg-emerald-100 text-emerald-700">
                      <CheckCircle2 className="size-5" />
                    </span>
                    <div>
                      <p className="text-sm font-semibold text-emerald-950">Todo al día</p>
                      <p className="text-xs text-emerald-800/80">
                        Sin cuentas pendientes, demoras ni existencias bajas.
                      </p>
                    </div>
                  </div>
                )}
              </section>

              <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-start gap-2.5">
                    <ReceiptText className="mt-0.5 size-4 text-slate-600" />
                    <div>
                      <h2 className="text-base font-semibold text-slate-900">Últimas ventas</h2>
                      <p className="text-xs text-slate-500">Ventas cobradas hoy en esta sede</p>
                    </div>
                  </div>
                  {may("/ordenes") && (
                    <Link
                      href="/ordenes"
                      className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
                    >
                      Ver todas
                      <ArrowRight className="size-3.5" />
                    </Link>
                  )}
                </div>

                {todayRows.length > 0 ? (
                  <ul className="mt-4 divide-y divide-slate-100">
                    {todayRows.map((s) => (
                      <li key={s.id}>
                        <Link
                          href="/ordenes"
                          className="flex items-center justify-between py-2.5 text-sm transition hover:bg-slate-50/70"
                        >
                          <div>
                            <p className="font-semibold text-slate-900">{s.receipt_number}</p>
                            <p className="text-xs text-slate-500">
                              {formatHour(s.created_at)} · {s.customer_label}
                            </p>
                          </div>
                          <span className="font-semibold text-slate-900 tabular-nums">
                            {formatCOP(Number(s.total))}
                          </span>
                        </Link>
                      </li>
                    ))}
                  </ul>
                ) : (
                  <div className="my-auto flex flex-col items-center py-3 text-center">
                    <span className="grid size-14 place-items-center rounded-full bg-indigo-50/90 text-indigo-300">
                      <ReceiptText className="size-7" />
                    </span>
                    <p className="mt-3 text-sm font-semibold text-slate-900">Sin ventas todavía</p>
                    <p className="mt-0.5 text-xs text-slate-500">
                      Las ventas cobradas aparecerán aquí.
                    </p>
                  </div>
                )}
              </section>

              <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
                <div className="flex items-start justify-between gap-3">
                  <div className="flex items-start gap-2.5">
                    <TrendingUp className="mt-0.5 size-4 text-slate-600" />
                    <div>
                      <h2 className="text-base font-semibold text-slate-900">Ventas recientes</h2>
                      <p className="text-xs text-slate-500">Últimas transacciones cobradas</p>
                    </div>
                  </div>
                  {may("/ordenes") && (
                    <Link
                      href="/ordenes"
                      className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
                    >
                      Ver todas
                      <ArrowRight className="size-3.5" />
                    </Link>
                  )}
                </div>

                {recentRows.length > 0 ? (
                  <div className="mt-4 overflow-x-auto">
                    <table className="w-full text-left text-sm">
                      <thead>
                        <tr className="border-b border-slate-100 text-[11px] font-medium text-slate-400">
                          <th className="pb-2 font-medium">Hora</th>
                          <th className="pb-2 font-medium">Cliente</th>
                          <th className="pb-2 font-medium">Método</th>
                          <th className="pb-2 text-right font-medium">Total</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-slate-100">
                        {recentRows.map((s) => {
                          const firstMethod = s.methods[0] ?? "EFECTIVO";
                          const meta = METHOD_META[firstMethod] ?? METHOD_META.EFECTIVO;
                          return (
                            <tr
                              key={s.id}
                              onClick={() => router.push("/ordenes")}
                              className="cursor-pointer transition hover:bg-slate-50/70"
                            >
                              <td className="py-2.5 text-xs text-slate-500 tabular-nums whitespace-nowrap">
                                {formatHour(s.created_at)}
                              </td>
                              <td className="py-2.5 text-xs font-medium text-slate-800">
                                <span className="inline-flex items-center gap-1.5">
                                  <User className="size-3.5 text-slate-400" />
                                  <span className="max-w-[140px] truncate">{s.customer_label}</span>
                                </span>
                              </td>
                              <td className="py-2.5">
                                <span
                                  className={`inline-flex items-center gap-1 rounded-md px-2 py-0.5 text-[11px] font-medium ${meta.badgeClass}`}
                                >
                                  {meta.icon === "cash" ? (
                                    <Banknote className="size-3" />
                                  ) : (
                                    <CreditCard className="size-3" />
                                  )}
                                  {meta.label}
                                </span>
                              </td>
                              <td className="py-2.5 text-right text-xs font-semibold text-slate-900 tabular-nums">
                                {formatCOP(Number(s.total))}
                              </td>
                            </tr>
                          );
                        })}
                      </tbody>
                    </table>
                  </div>
                ) : (
                  <div className="my-auto flex flex-col items-center py-6 text-center">
                    <p className="text-sm font-medium text-slate-500">
                      Aún no hay transacciones registradas en esta sede.
                    </p>
                  </div>
                )}
              </section>
            </div>
          </>
        )}
      </div>
    </div>
  );
}
