/** Venta por peso: productos cuya unidad de medida es el kilogramo. */

export const WEIGHT_UNIT = "KG";

export function isWeighed(unit: string | null | undefined): boolean {
  return unit === WEIGHT_UNIT;
}

/** Peso redondeado: 3 decimales (gramos) por defecto; 4 es lo que guarda la base. */
export function roundKg(kg: number, decimals: 3 | 4 = 3): number {
  const f = 10 ** decimals;
  return Math.round(kg * f) / f;
}

/** "0,750 kg" o "1,25 kg": siempre al gramo, sin ceros de más después del primer decimal. */
export function formatKg(kg: number): string {
  return `${kg.toLocaleString("es-CO", { minimumFractionDigits: kg % 1 === 0 ? 0 : 2, maximumFractionDigits: 3 })} kg`;
}

/** Lee lo que digita el cajero: acepta coma o punto decimal ("0,75", "1.5"). */
export function parseDecimal(raw: string): number {
  const n = Number(raw.trim().replace(/\s/g, "").replace(",", "."));
  return Number.isFinite(n) ? n : NaN;
}

/** Unidades para el contador del carrito: una línea pesada cuenta como 1. */
export function countUnits(lines: { qty: number; unit?: string | null }[]): number {
  return lines.reduce((s, l) => s + (isWeighed(l.unit) ? 1 : l.qty), 0);
}
