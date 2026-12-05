import type { SupplierDocumentLine } from "@/lib/api";

/** Lo que el usuario va corrigiendo en cada línea antes de confirmar. */
export type LineDraft = {
  line: SupplierDocumentLine;
  removed: boolean;
  product: { id: string; name: string } | null;
  /** El usuario eligió el producto a mano (cambia el chip). */
  manual: boolean;
  newProduct: { name: string; barcode: string; sale_price: string } | null;
  qty: string;
  packMode: "CAJA" | "UNIDAD";
  packFactor: string;
  lot: string;
  expires: string;
  /** Campos dudosos que el usuario ya revisó. */
  resolved: string[];
};

const COST_FIELDS = ["unit_cost", "line_total", "discount", "tax_rate"];

export function makeDraft(line: SupplierDocumentLine): LineDraft {
  const factor = Number(line.pack_factor) || 1;
  return {
    line,
    removed: false,
    product: line.product_id ? { id: line.product_id, name: line.product_name ?? "Producto" } : null,
    manual: false,
    newProduct: null,
    qty: String(Number(line.qty) || 0),
    packMode: factor > 1 ? "CAJA" : "UNIDAD",
    packFactor: String(factor > 1 ? factor : 12),
    lot: "",
    expires: "",
    resolved: [],
  };
}

/** Campos dudosos que siguen sin revisar (los de costos solo cuentan si se ven). */
export function openDoubts(d: LineDraft, canSeeCosts: boolean): string[] {
  return d.line.low_confidence.filter(
    (f) => !d.resolved.includes(f) && (canSeeCosts || !COST_FIELDS.includes(f)),
  );
}

export function isMissingProduct(d: LineDraft): boolean {
  return !d.removed && !d.product && !d.newProduct;
}

export function isPending(d: LineDraft, canSeeCosts: boolean): boolean {
  return !d.removed && (isMissingProduct(d) || openDoubts(d, canSeeCosts).length > 0);
}

export function factorOf(d: LineDraft): number {
  return d.packMode === "CAJA" ? Math.max(1, Number(d.packFactor) || 1) : 1;
}

export function unitsOf(d: LineDraft): number {
  return (Number(d.qty) || 0) * factorOf(d);
}

/**
 * Total de la línea con la cantidad actual, igual que el backend:
 * (cant × costo − descuento) × (1 + IVA) + ICL. El ICL va por unidad, así que
 * se ajusta en proporción a la cantidad corregida.
 */
export function lineTotalOf(d: LineDraft): number | null {
  if (d.line.unit_cost == null) return null;
  const qty = Number(d.qty) || 0;
  const readQty = Number(d.line.qty) || 0;
  const base = qty * Number(d.line.unit_cost) - Number(d.line.discount ?? 0);
  const icl = readQty > 0 ? (Number(d.line.icl_amount ?? 0) * qty) / readQty : 0;
  return base * (1 + Number(d.line.tax_rate ?? 0) / 100) + icl;
}

export type Chip = { label: string; tone: "green" | "blue" | "violet" | "amber" };

export function chipOf(d: LineDraft, canSeeCosts: boolean): Chip | null {
  if (d.removed) return null;
  if (d.newProduct) return { label: "+ Nuevo", tone: "violet" };
  if (!d.product) {
    return d.line.suggestions.length > 0 ? { label: "? Sugerido", tone: "blue" } : { label: "+ Nuevo", tone: "violet" };
  }
  if (openDoubts(d, canSeeCosts).length > 0) return { label: "⚠ Revisar", tone: "amber" };
  return { label: d.manual ? "✓ Elegido" : "✓ Reconocido", tone: "green" };
}

/** "PACA X30" → paca/pacas; lo demás, caja/cajas. */
export function packWords(unitRaw: string | null): [string, string] {
  const u = (unitRaw ?? "").toUpperCase();
  if (u.startsWith("PAC")) return ["paca", "pacas"];
  if (u.startsWith("SIX") || u.startsWith("SX")) return ["six pack", "six packs"];
  if (u.startsWith("BUL")) return ["bulto", "bultos"];
  return ["caja", "cajas"];
}

/** Nombre legible a partir de lo leído: "GINEBRA BOMBAY 750ML" → "Ginebra Bombay 750 ml". */
export function niceName(raw: string): string {
  return raw
    .toLowerCase()
    .replace(/(\d)\s*ml\b/g, "$1 ml")
    .replace(/(\d)\s*l\b/g, "$1 L")
    .replace(/\b(cj|paca|pac|und)\s*x\s*\d+\b/g, "")
    .replace(/\s{2,}/g, " ")
    .trim()
    .replace(/(^|\s)([a-záéíóúñ])/g, (_, s: string, c: string) => s + c.toUpperCase())
    .replace(/\bMl\b/g, "ml");
}
