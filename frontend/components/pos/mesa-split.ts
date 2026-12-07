/** Reparte centavos sin perder el residuo de redondeo. */
export function splitCents(amount: number, personIds: string[]): Record<string, number> {
  if (personIds.length === 0) return { unassigned: amount };
  const base = Math.floor(amount / personIds.length);
  const remainder = amount - base * personIds.length;
  return Object.fromEntries(personIds.map((id, index) => [id, base + (index < remainder ? 1 : 0)]));
}

/** Distribuye el total cotizado entre líneas según su peso, conservando cada centavo. */
export function proportionalCents(total: number, weights: number[]): number[] {
  const weightTotal = weights.reduce((sum, weight) => sum + Math.max(0, weight), 0);
  if (weights.length === 0) return [];
  if (weightTotal === 0) return weights.map((_, index) => (index === 0 ? total : 0));
  const parts = weights.map((weight) => Math.floor((total * Math.max(0, weight)) / weightTotal));
  let remainder = total - parts.reduce((sum, part) => sum + part, 0);
  for (let index = 0; remainder > 0; index = (index + 1) % parts.length) {
    parts[index] += 1;
    remainder -= 1;
  }
  return parts;
}
