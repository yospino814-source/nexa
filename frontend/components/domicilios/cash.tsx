import { formatCop } from "./status";
import type { DeliveryJobDetail } from "@/lib/api/delivery";

type Cash = { cash_collected: string; change_given: string; tip_collected: string };
export function difference(expected: string, cash: Cash) {
  return Math.round((Number(cash.cash_collected) - Number(cash.change_given) - Number(expected)) * 100) / 100;
}

export function CashSummary({expected, cash}: { expected: string; cash: Cash }) {
  const delta = difference(expected, cash);
  return <div className="rounded-xl bg-slate-50 p-3 text-sm text-slate-800" aria-live="polite">
    <p>Por cobrar <strong>{formatCop(expected)}</strong> · Recibido {formatCop(cash.cash_collected)}</p>
    <p>Cambio {formatCop(cash.change_given)} · Propina aparte {formatCop(cash.tip_collected)}</p>
    <strong className={delta ? "text-rose-700" : "text-emerald-700"}>
      {delta ? (delta < 0 ? "Faltan " : "Sobran ") + formatCop(Math.abs(delta)) : "Recaudo correcto"}
    </strong>
  </div>;
}

export function movementCash(rows: DeliveryJobDetail["cash_movements"]) {
  const sum = (type: string) => String(rows.reduce((total, row) =>
    row.movement_type === type ? total + Number(row.amount) : total, 0));
  return { cash_collected: sum("COLLECTED_FROM_CUSTOMER"), change_given: sum("CHANGE_GIVEN"), tip_collected: sum("TIP_COLLECTED") };
}
