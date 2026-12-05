import type { SupplierDocumentStatus } from "@/lib/api";

export const STATUS_LABEL: Record<SupplierDocumentStatus, { label: string; tone: string }> = {
  PROCESANDO: { label: "Leyendo", tone: "blue" },
  POR_REVISAR: { label: "Por revisar", tone: "amber" },
  CONFIRMADO: { label: "Entró", tone: "green" },
  FALLIDO: { label: "No se pudo leer", tone: "red" },
  DESCARTADO: { label: "Descartada", tone: "" },
};

/** "2026-12-05" → "5 dic 2026" (sin pasar por la zona horaria). */
export function formatIssueDate(iso: string | null): string | null {
  if (!iso) return null;
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso);
  if (!m) return iso;
  const d = new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]));
  return d.toLocaleDateString("es-CO", { day: "numeric", month: "short", year: "numeric" }).replace(".", "");
}

/** Porcentaje redondeado para un tendero: "12.50" → "13". */
export function roundPct(value: string | null): string | null {
  if (value == null) return null;
  const n = Number(value);
  return Number.isFinite(n) ? String(Math.round(n)) : null;
}

/** Plural simple: "1 caja", "2 cajas". */
export function plural(n: number, one: string, many: string): string {
  return `${new Intl.NumberFormat("es-CO", { maximumFractionDigits: 3 }).format(n)} ${n === 1 ? one : many}`;
}
