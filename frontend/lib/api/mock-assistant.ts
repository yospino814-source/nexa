import { formatCOP } from "@/lib/format";

import { mockGetDashboard } from "./mock";
import type { AssistantMessage, DashboardResponse } from "./types";

function norm(s: string): string {
  return s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}

const has = (q: string, words: string[]) => words.some((w) => q.includes(w));

function hourLabel(hour: number): string {
  const h12 = hour % 12 === 0 ? 12 : hour % 12;
  return `${h12} ${hour < 12 ? "a. m." : "p. m."}`;
}

/**
 * Respuestas de Nexi en modo demo: salen de los mismos datos de ejemplo del
 * panel, con la misma lógica de intención que haría el modelo con sus
 * herramientas. En producción responde el servidor con datos reales.
 */
export function mockAssistantReply(messages: AssistantMessage[]): string {
  const last = [...messages].reverse().find((m) => m.role === "user")?.content ?? "";
  const q = norm(last);
  const d: DashboardResponse = mockGetDashboard();
  const k = d.kpis;
  const net = Number(k.net_sale);

  if (has(q, ["stock", "se esta acabando", "se acabando", "agotar", "poco inventario", "reponer", "me queda"])) {
    if (d.low_stock.length === 0) return "Todo el inventario está por encima del mínimo. No tenés nada por reponer.";
    const lines = d.low_stock.slice(0, 5).map((i) => `• ${i.name}: quedan ${Number(i.on_hand)} (mínimo ${Number(i.min_qty)})`);
    return `Tenés ${d.low_stock.length} productos con stock bajo:\n${lines.join("\n")}`;
  }
  if (has(q, ["fiado", "cartera", "deben", "deuda", "me debe"])) {
    const o = d.overdue_receivables;
    return o.count === 0
      ? "No tenés fiado vencido. ¡Bien!"
      : `Tenés ${o.count} cuentas de fiado vencidas por ${formatCOP(Number(o.amount))}. Las ves en Cartera.`;
  }
  if (has(q, ["mas vendido", "mas se vende", "top", "producto", "se vende"])) {
    if (d.top_products.length === 0) return "Todavía no hay ventas en este período para armar el ranking.";
    const lines = d.top_products.slice(0, 5).map((p, i) => `${i + 1}. ${p.name}: ${Number(p.qty)} und · ${formatCOP(Number(p.line_total))}`);
    return `Lo más vendido:\n${lines.join("\n")}`;
  }
  if (has(q, ["pago", "efectivo", "nequi", "tarjeta", "datafono", "transferencia"])) {
    if (d.payment_methods.length === 0) return "Todavía no hay pagos registrados en este período.";
    const lines = d.payment_methods.map((m) => `• ${String(m.method).toLowerCase()}: ${formatCOP(Number(m.amount))} (${m.count} pagos)`);
    return `Así te pagaron:\n${lines.join("\n")}`;
  }
  if (has(q, ["margen", "ganancia", "utilidad", "gane"])) {
    if (k.gross_margin == null || k.margin_pct == null) return "Tu rol no puede ver márgenes ni costos. Pedíselo al administrador.";
    return `Tu margen bruto es ${formatCOP(Number(k.gross_margin))}, el ${Number(k.margin_pct).toFixed(1)} % de la venta.`;
  }
  if (has(q, ["hora", "pico", "mas movimiento", "mas gente"])) {
    const best = [...d.by_hour].sort((a, b) => Number(b.gross_sale) - Number(a.gross_sale))[0];
    return best && Number(best.gross_sale) > 0
      ? `Tu hora más fuerte es las ${hourLabel(best.hour)}: ${formatCOP(Number(best.gross_sale))} en ${best.sales_count} ventas.`
      : "Todavía no hay ventas para saber cuál es tu hora más fuerte.";
  }
  if (has(q, ["ticket", "promedio"])) {
    return `Tu ticket promedio es ${formatCOP(Number(k.avg_ticket))} en ${k.sales_count} ventas.`;
  }
  if (has(q, ["vend", "venta", "factur", "cuanto"])) {
    if (k.sales_count === 0) return "Todavía no hay ventas registradas hoy.";
    return `Hoy llevás ${formatCOP(net)} de venta neta en ${k.sales_count} ventas, con un ticket promedio de ${formatCOP(Number(k.avg_ticket))}.`;
  }
  return "Puedo contarte cuánto vendiste, lo más vendido, cómo te pagaron, el margen, el stock bajo y el fiado vencido. ¿Qué querés saber?";
}
