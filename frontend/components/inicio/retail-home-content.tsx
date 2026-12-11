"use client";

import Link from "next/link";
import { useMemo } from "react";
import {
  AlertTriangle,
  ArrowRight,
  BarChart3,
  Briefcase,
  Check,
  CheckCircle2,
  ChevronRight,
  Clock,
  FileText,
  Layers,
  Package,
  PlusCircle,
  ReceiptText,
  ShoppingCart,
  Truck,
} from "lucide-react";

import type { CashSummary, DashboardResponse, SaleHistoryPage } from "@/lib/api";
import { formatCOP, formatQty } from "@/lib/format";

const HOUR_TICKS = [8, 10, 12, 14, 16, 18, 20];

function formatHourTick(h: number): string {
  if (h === 12) return "12 p. m.";
  if (h > 12) return `${h - 12} p. m.`;
  return `${h} a. m.`;
}

function formatCompactMoney(v: number): string {
  if (v >= 1_000_000) return `$${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `$${Math.round(v / 1_000)}K`;
  return `$${Math.round(v)}`;
}

function formatTime(iso: string): string {
  return new Date(iso).toLocaleTimeString("es-CO", { hour: "numeric", minute: "2-digit" });
}

function pctDelta(current: number, previous: number): number {
  if (previous <= 0) return current > 0 ? 100 : 0;
  return Math.round(((current - previous) / previous) * 100);
}

/** Curva suave (Catmull-Rom -> Bézier) para el gráfico de área Ventas del día. */
function buildSmoothPath(pts: { x: number; y: number }[]): string {
  if (pts.length === 0) return "";
  if (pts.length === 1) return `M ${pts[0].x} ${pts[0].y}`;
  let d = `M ${pts[0].x} ${pts[0].y}`;
  for (let i = 0; i < pts.length - 1; i++) {
    const p0 = pts[Math.max(0, i - 1)];
    const p1 = pts[i];
    const p2 = pts[i + 1];
    const p3 = pts[Math.min(pts.length - 1, i + 2)];
    const cp1x = p1.x + (p2.x - p0.x) / 6;
    const cp1y = p1.y + (p2.y - p0.y) / 6;
    const cp2x = p2.x - (p3.x - p1.x) / 6;
    const cp2y = p2.y - (p3.y - p1.y) / 6;
    d += ` C ${cp1x} ${cp1y}, ${cp2x} ${cp2y}, ${p2.x} ${p2.y}`;
  }
  return d;
}

export function RetailHomeContent({
  dash,
  loading,
  cash,
  recentSales,
  pendingAdjustCount,
  pendingRefundsCount,
  may,
}: {
  dash: DashboardResponse | null;
  loading: boolean;
  cash: CashSummary | null;
  recentSales: SaleHistoryPage["items"];
  pendingAdjustCount: number;
  pendingRefundsCount: number;
  may: (href: string) => boolean;
}) {
  const k = dash?.kpis;
  const kp = dash?.kpis_previous;

  const revenue = Number(k?.gross_sale ?? 0);
  const prevRevenue = Number(kp?.gross_sale ?? 0);
  const revDelta = pctDelta(revenue, prevRevenue);

  const txCount = k?.sales_count ?? 0;
  const prevTxCount = kp?.sales_count ?? 0;
  const txDelta = pctDelta(txCount, prevTxCount);

  const avgTicket = Number(k?.avg_ticket ?? 0);
  const prevAvgTicket = Number(kp?.avg_ticket ?? 0);
  const ticketDelta = pctDelta(avgTicket, prevAvgTicket);

  const lowStock = dash?.low_stock ?? [];
  const topProducts = useMemo(() => (dash?.top_products ?? []).slice(0, 4), [dash?.top_products]);
  const maxTopQty = useMemo(
    () => Math.max(1, ...topProducts.map((p) => Number(p.qty) || 0)),
    [topProducts],
  );

  // Construir serie horaria real acumulada (8 a. m. .. 8 p. m.) desde dash.by_hour
  const chart = useMemo(() => {
    const byHourMap = new Map<number, number>();
    for (const pt of dash?.by_hour ?? []) {
      byHourMap.set(pt.hour, Number(pt.gross_sale ?? 0));
    }
    let acc = 0;
    const values = HOUR_TICKS.map((h) => {
      // Sumar horas en el tramo [h-1, h] para curva acumulada suave del día
      acc += (byHourMap.get(h - 1) ?? 0) + (byHourMap.get(h) ?? 0);
      return { hour: h, value: acc };
    });
    const rawMax = Math.max(...values.map((v) => v.value), 0);
    const maxVal = rawMax > 0 ? Math.ceil(rawMax / 50_000) * 50_000 : 600_000;
    const w = 520;
    const h = 155;
    const padLeft = 48;
    const padRight = 16;
    const padTop = 14;
    const padBottom = 26;
    const plotW = w - padLeft - padRight;
    const plotH = h - padTop - padBottom;

    const pts = values.map((v, idx) => ({
      x: padLeft + (idx / (values.length - 1)) * plotW,
      y: padTop + plotH - (v.value / maxVal) * plotH,
      label: formatHourTick(v.hour),
      value: v.value,
    }));
    const linePath = buildSmoothPath(pts);
    const areaPath =
      pts.length > 0
        ? `${linePath} L ${pts[pts.length - 1].x} ${padTop + plotH} L ${pts[0].x} ${padTop + plotH} Z`
        : "";
    const yTicks = [0, 0.25, 0.5, 0.75, 1].map((f) => ({
      y: padTop + plotH - f * plotH,
      label: formatCompactMoney(maxVal * f),
    }));
    return { w, h, padLeft, padTop, plotH, pts, linePath, areaPath, yTicks };
  }, [dash?.by_hour]);

  const cashBase = Number(cash?.session.opening_amount ?? 0);
  const cashSales = Number(cash?.sales_total ?? 0);
  const cashIn = Number(cash?.cash_in ?? 0);
  const cashOut = Number(cash?.cash_out ?? 0);
  const cashExpected = Number(cash?.expected_cash ?? 0);

  const retailAlerts = [
    ...(lowStock.length > 0 && may("/inventario")
      ? [
          {
            tone: "rose" as const,
            label: `${lowStock.length} ${lowStock.length === 1 ? "producto" : "productos"} con existencias bajas`,
            href: "/inventario",
            icon: "stock" as const,
          },
        ]
      : []),
    ...(pendingAdjustCount > 0 && may("/inventario/ajustes")
      ? [
          {
            tone: "amber" as const,
            label: `${pendingAdjustCount} ${pendingAdjustCount === 1 ? "ajuste" : "ajustes"} de inventario por aprobar`,
            href: "/inventario/ajustes",
            icon: "cart" as const,
          },
        ]
      : []),
    ...(pendingRefundsCount > 0 && may("/ordenes/devoluciones")
      ? [
          {
            tone: "blue" as const,
            label: `${pendingRefundsCount} ${pendingRefundsCount === 1 ? "devolución" : "devoluciones"} por aprobar`,
            href: "/ordenes/devoluciones",
            icon: "doc" as const,
          },
        ]
      : []),
  ];

  const badgeTone = (delta: number) =>
    delta >= 0
      ? "bg-emerald-50 text-emerald-700"
      : "bg-rose-50 text-rose-700";

  return (
    <>
      {/* Fila 1: 4 KPIs Retail */}
      <div className="grid gap-3.5 sm:grid-cols-2 xl:grid-cols-4">
        {/* Ventas de hoy */}
        <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
          <div className="flex items-start gap-3">
            <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
              <BarChart3 className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium text-slate-500">Ventas de hoy</p>
              <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                {loading && !dash ? "—" : formatCOP(revenue)}
              </p>
              <p className="mt-0.5 text-xs text-slate-500">
                {txCount} {txCount === 1 ? "venta cobrada" : "ventas cobradas"}
              </p>
            </div>
          </div>
          <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${badgeTone(revDelta)}`}>
            {revDelta >= 0 ? `↑ +${revDelta}%` : `↓ ${revDelta}%`}
          </span>
        </div>

        {/* Transacciones */}
        <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
          <div className="flex items-start gap-3">
            <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
              <ShoppingCart className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium text-slate-500">Transacciones</p>
              <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                {loading && !dash ? "—" : txCount}
              </p>
              <p className="mt-0.5 text-xs text-slate-500">
                Ayer: {prevTxCount} {prevTxCount === 1 ? "venta" : "ventas"}
              </p>
            </div>
          </div>
          <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${badgeTone(txDelta)}`}>
            {txDelta >= 0 ? `↑ +${txDelta}%` : `↓ ${txDelta}%`}
          </span>
        </div>

        {/* Ticket promedio */}
        <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
          <div className="flex items-start gap-3">
            <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
              <ReceiptText className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium text-slate-500">Ticket promedio</p>
              <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                {loading && !dash ? "—" : formatCOP(avgTicket)}
              </p>
              <p className="mt-0.5 text-xs text-slate-500">Por venta</p>
            </div>
          </div>
          <span className={`rounded-full px-2 py-0.5 text-[11px] font-semibold ${badgeTone(ticketDelta)}`}>
            {ticketDelta >= 0 ? `↑ +${ticketDelta}%` : `↓ ${ticketDelta}%`}
          </span>
        </div>

        {/* Existencias bajas */}
        <div className="flex items-start justify-between rounded-2xl border border-slate-200/80 bg-white p-3.5 shadow-2xs">
          <div className="flex items-start gap-3">
            <span className="grid size-11 shrink-0 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
              <Layers className="size-5" />
            </span>
            <div>
              <p className="text-xs font-medium text-slate-500">Existencias bajas</p>
              <p className="mt-0.5 text-2xl font-bold tracking-tight text-slate-900 tabular-nums">
                {lowStock.length}
              </p>
              <p className="mt-0.5 text-xs text-slate-500">
                {lowStock.length > 0 ? "Productos por reabastecer" : "Todo en orden"}
              </p>
            </div>
          </div>
          {lowStock.length > 0 ? (
            <span className="grid size-6 place-items-center rounded-lg bg-rose-50 text-xs font-bold text-rose-600">
              !
            </span>
          ) : (
            <span className="grid size-6 place-items-center rounded-full bg-emerald-50 text-emerald-600">
              <Check className="size-3.5" />
            </span>
          )}
        </div>
      </div>

      {/* Fila 2: 5 Accesos rápidos */}
      <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5">
        {may("/pos") && (
          <Link
            href="/pos"
            className="group flex items-center justify-between rounded-2xl bg-gradient-to-r from-[#2D45E8] to-[#3B5BFF] px-4 py-3 text-white shadow-sm transition hover:brightness-105"
          >
            <span className="flex items-center gap-3">
              <span className="grid size-9 place-items-center rounded-xl bg-white/15">
                <PlusCircle className="size-4.5" />
              </span>
              <span>
                <span className="block text-sm font-semibold">Nueva venta</span>
                <span className="block text-[11px] text-indigo-100">Iniciar en el punto de venta</span>
              </span>
            </span>
            <ChevronRight className="size-4 text-indigo-100 transition group-hover:translate-x-0.5" />
          </Link>
        )}

        {may("/compras") && (
          <Link
            href="/compras"
            className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-3.5 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
          >
            <span className="flex items-center gap-3">
              <span className="grid size-9 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                <Truck className="size-4.5" />
              </span>
              <span>
                <span className="block text-sm font-semibold text-slate-900">Registrar compra</span>
                <span className="block text-[11px] text-slate-500">Ingresar inventario</span>
              </span>
            </span>
            <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
          </Link>
        )}

        {may("/inventario") && (
          <Link
            href="/inventario"
            className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-3.5 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
          >
            <span className="flex items-center gap-3">
              <span className="grid size-9 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                <Package className="size-4.5" />
              </span>
              <span>
                <span className="block text-sm font-semibold text-slate-900">Agregar producto</span>
                <span className="block text-[11px] text-slate-500">Al catálogo</span>
              </span>
            </span>
            <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
          </Link>
        )}

        {may("/caja") && (
          <Link
            href="/caja"
            className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-3.5 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
          >
            <span className="flex items-center gap-3">
              <span className="grid size-9 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                <Briefcase className="size-4.5" />
              </span>
              <span>
                <span className="block text-sm font-semibold text-slate-900">Movimiento de caja</span>
                <span className="block text-[11px] text-slate-500">Entradas y salidas</span>
              </span>
            </span>
            <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
          </Link>
        )}

        {may("/ventas") && (
          <Link
            href="/ventas"
            className="group flex items-center justify-between rounded-2xl border border-slate-200/80 bg-white px-3.5 py-3 shadow-2xs transition hover:border-indigo-200 hover:bg-indigo-50/20"
          >
            <span className="flex items-center gap-3">
              <span className="grid size-9 place-items-center rounded-xl bg-indigo-50 text-indigo-600">
                <BarChart3 className="size-4.5" />
              </span>
              <span>
                <span className="block text-sm font-semibold text-slate-900">Ver reportes</span>
                <span className="block text-[11px] text-slate-500">Ventas y rendimiento</span>
              </span>
            </span>
            <ChevronRight className="size-4 text-slate-400 transition group-hover:translate-x-0.5" />
          </Link>
        )}
      </div>

      {/* Fila 3: Ventas del día (gráfico área) + Productos más vendidos */}
      <div className="grid gap-3.5 lg:grid-cols-12">
        {/* Ventas del día */}
        <section className="rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs lg:col-span-7">
          <div className="flex items-start justify-between gap-3">
            <div>
              <h2 className="text-base font-semibold text-slate-900">Ventas del día</h2>
              <p className="text-xs text-slate-500">Evolución de ventas en tiempo real</p>
            </div>
            <span className={`rounded-full px-2.5 py-1 text-xs font-semibold ${badgeTone(revDelta)}`}>
              {revDelta >= 0 ? `↑ +${revDelta}% vs. ayer` : `↓ ${revDelta}% vs. ayer`}
            </span>
          </div>

          <div className="mt-3 w-full">
            <svg viewBox={`0 0 ${chart.w} ${chart.h}`} className="h-44 w-full" role="img" aria-label="Evolución de ventas del día">
              <defs>
                <linearGradient id="nexaAreaGrad" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stopColor="#4F46E5" stopOpacity="0.32" />
                  <stop offset="100%" stopColor="#4F46E5" stopOpacity="0.02" />
                </linearGradient>
              </defs>
              {chart.yTicks.map((t, i) => (
                <g key={i}>
                  <line
                    x1={chart.padLeft}
                    y1={t.y}
                    x2={chart.w - 12}
                    y2={t.y}
                    stroke="#E2E8F0"
                    strokeDasharray="3 3"
                    strokeWidth="1"
                  />
                  <text
                    x={chart.padLeft - 8}
                    y={t.y + 3}
                    textAnchor="end"
                    className="fill-slate-400 text-[9px]"
                  >
                    {t.label}
                  </text>
                </g>
              ))}
              {chart.areaPath && <path d={chart.areaPath} fill="url(#nexaAreaGrad)" />}
              {chart.linePath && (
                <path
                  d={chart.linePath}
                  fill="none"
                  stroke="#4F46E5"
                  strokeWidth="2.4"
                  strokeLinecap="round"
                />
              )}
              {chart.pts.length > 0 && (
                <g>
                  <circle
                    cx={chart.pts[chart.pts.length - 1].x}
                    cy={chart.pts[chart.pts.length - 1].y}
                    r="6"
                    fill="#4F46E5"
                    fillOpacity="0.2"
                  />
                  <circle
                    cx={chart.pts[chart.pts.length - 1].x}
                    cy={chart.pts[chart.pts.length - 1].y}
                    r="3.2"
                    fill="#4F46E5"
                  />
                </g>
              )}
              {chart.pts.map((p, i) => (
                <text
                  key={i}
                  x={p.x}
                  y={chart.h - 6}
                  textAnchor="middle"
                  className="fill-slate-400 text-[9px]"
                >
                  {p.label}
                </text>
              ))}
            </svg>
          </div>
        </section>

        {/* Productos más vendidos */}
        <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs lg:col-span-5">
          <div className="flex items-start justify-between gap-2">
            <div>
              <h2 className="text-base font-semibold text-slate-900">Productos más vendidos</h2>
              <p className="text-xs text-slate-500">Hoy · Por unidades</p>
            </div>
            {may("/ventas") && (
              <Link
                href="/ventas"
                className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
              >
                Ver reporte
                <ArrowRight className="size-3.5" />
              </Link>
            )}
          </div>

          {topProducts.length > 0 ? (
            <ul className="mt-4 space-y-3">
              {topProducts.map((p, idx) => {
                const qty = Number(p.qty) || 0;
                const widthPct = Math.max(8, Math.round((qty / maxTopQty) * 100));
                return (
                  <li key={p.product_id ?? `${p.name}-${idx}`} className="flex items-center gap-3">
                    <span className="grid size-8 shrink-0 place-items-center rounded-lg bg-indigo-50 text-indigo-600">
                      <Package className="size-4" />
                    </span>
                    <span className="w-36 shrink-0 truncate text-xs font-semibold text-slate-800">
                      {p.name}
                    </span>
                    <div className="h-2.5 flex-1 overflow-hidden rounded-full bg-slate-100">
                      <div
                        className="h-full rounded-full bg-gradient-to-r from-indigo-400 to-blue-600 transition-all"
                        style={{ width: `${widthPct}%` }}
                      />
                    </div>
                    <span className="w-12 shrink-0 text-right text-xs font-bold text-slate-800 tabular-nums">
                      {formatQty(p.qty)} u.
                    </span>
                  </li>
                );
              })}
            </ul>
          ) : (
            <div className="my-auto py-8 text-center text-xs text-slate-500">
              Aún no hay productos vendidos en este período.
            </div>
          )}
        </section>
      </div>

      {/* Fila 4: 3 paneles inferiores (Alertas y pendientes, Resumen de caja, Actividad reciente) */}
      <div className="grid gap-3.5 lg:grid-cols-3">
        {/* Alertas y pendientes */}
        <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <div className="flex items-start justify-between gap-2">
            <div className="flex items-start gap-2">
              <AlertTriangle className="mt-0.5 size-4 text-rose-500" />
              <div>
                <h2 className="text-sm font-semibold text-slate-900">Alertas y pendientes</h2>
                <p className="text-xs text-slate-500">Tareas que requieren tu atención</p>
              </div>
            </div>
            {may("/inventario") && (
              <Link
                href="/inventario"
                className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
              >
                Ver todas
                <ArrowRight className="size-3" />
              </Link>
            )}
          </div>

          <div className="mt-3 space-y-2">
            {retailAlerts.length > 0 ? (
              retailAlerts.map((a, idx) => (
                <Link
                  key={idx}
                  href={a.href}
                  className={`flex items-center justify-between rounded-xl px-3.5 py-2.5 text-xs font-semibold transition ${
                    a.tone === "rose"
                      ? "bg-rose-50/90 text-rose-900 hover:bg-rose-100/80"
                      : a.tone === "amber"
                        ? "bg-amber-50/90 text-amber-900 hover:bg-amber-100/80"
                        : "bg-sky-50/90 text-sky-900 hover:bg-sky-100/80"
                  }`}
                >
                  <span className="flex items-center gap-2.5">
                    {a.icon === "stock" ? (
                      <Package className="size-4 text-rose-500" />
                    ) : a.icon === "cart" ? (
                      <ShoppingCart className="size-4 text-amber-600" />
                    ) : (
                      <FileText className="size-4 text-sky-600" />
                    )}
                    {a.label}
                  </span>
                  <ChevronRight className="size-3.5 opacity-60" />
                </Link>
              ))
            ) : (
              <div className="flex items-center gap-3 rounded-xl border border-emerald-100 bg-emerald-50/70 px-3.5 py-3">
                <CheckCircle2 className="size-5 shrink-0 text-emerald-600" />
                <div>
                  <p className="text-xs font-semibold text-emerald-950">Todo al día</p>
                  <p className="text-[11px] text-emerald-800/80">
                    Sin existencias bajas ni aprobaciones pendientes.
                  </p>
                </div>
              </div>
            )}
          </div>
        </section>

        {/* Resumen de caja */}
        <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <div className="flex items-start justify-between gap-2">
            <div className="flex items-start gap-2">
              <Briefcase className="mt-0.5 size-4 text-indigo-600" />
              <div>
                <h2 className="text-sm font-semibold text-slate-900">Resumen de caja</h2>
                <p className="text-xs text-slate-500">
                  {cash ? "Estado del día" : "Turno de caja cerrado"}
                </p>
              </div>
            </div>
            {may("/caja") && (
              <Link
                href="/caja"
                className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
              >
                Ver detalle
                <ArrowRight className="size-3" />
              </Link>
            )}
          </div>

          <div className="mt-3 space-y-1.5 text-xs">
            <div className="flex items-center justify-between py-0.5 text-slate-600">
              <span>Base inicial</span>
              <span className="font-semibold text-slate-800 tabular-nums">{formatCOP(cashBase)}</span>
            </div>
            <div className="flex items-center justify-between py-0.5 text-slate-600">
              <span>Ingresos por ventas</span>
              <span className="font-semibold text-emerald-600 tabular-nums">{formatCOP(cashSales)}</span>
            </div>
            <div className="flex items-center justify-between py-0.5 text-slate-600">
              <span>Otros ingresos</span>
              <span className="font-semibold text-emerald-600 tabular-nums">{formatCOP(cashIn)}</span>
            </div>
            <div className="flex items-center justify-between py-0.5 text-slate-600">
              <span>Egresos</span>
              <span className="font-semibold text-rose-600 tabular-nums">
                {cashOut > 0 ? `-${formatCOP(cashOut)}` : formatCOP(0)}
              </span>
            </div>
            <div className="mt-2 flex items-center justify-between border-t border-slate-100 pt-2.5">
              <span className="text-sm font-semibold text-slate-900">Saldo actual</span>
              <span className="text-base font-bold text-slate-900 tabular-nums">
                {cash?.expected_hidden ? "—" : formatCOP(cashExpected)}
              </span>
            </div>
          </div>
        </section>

        {/* Actividad reciente */}
        <section className="flex flex-col rounded-2xl border border-slate-200/80 bg-white p-4 shadow-2xs">
          <div className="flex items-start justify-between gap-2">
            <div className="flex items-start gap-2">
              <Clock className="mt-0.5 size-4 text-slate-600" />
              <div>
                <h2 className="text-sm font-semibold text-slate-900">Actividad reciente</h2>
                <p className="text-xs text-slate-500">Últimas operaciones</p>
              </div>
            </div>
            {may("/ordenes") && (
              <Link
                href="/ordenes"
                className="inline-flex items-center gap-1 text-xs font-semibold text-indigo-600 hover:text-indigo-700"
              >
                Ver todas
                <ArrowRight className="size-3" />
              </Link>
            )}
          </div>

          {recentSales.length > 0 ? (
            <ul className="mt-3 space-y-2">
              {recentSales.slice(0, 4).map((s) => (
                <li key={s.id}>
                  <Link
                    href="/ordenes"
                    className="flex items-center justify-between gap-2 rounded-lg py-1 text-xs transition hover:bg-slate-50"
                  >
                    <span className="flex min-w-0 items-center gap-2">
                      <ShoppingCart className="size-3.5 shrink-0 text-indigo-500" />
                      <span className="truncate font-semibold text-slate-800">
                        Venta | {s.receipt_number}
                      </span>
                    </span>
                    <span className="flex shrink-0 items-center gap-2">
                      <span className="text-[11px] text-slate-400 tabular-nums">
                        {formatTime(s.created_at)}
                      </span>
                      <span className="rounded-md bg-emerald-50 px-2 py-0.5 font-semibold text-emerald-700 tabular-nums">
                        {formatCOP(Number(s.total))}
                      </span>
                    </span>
                  </Link>
                </li>
              ))}
            </ul>
          ) : (
            <div className="my-auto py-8 text-center text-xs text-slate-500">
              Las operaciones cobradas aparecerán aquí en tiempo real.
            </div>
          )}
        </section>
      </div>
    </>
  );
}
