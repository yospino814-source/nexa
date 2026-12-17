/** Una mesa puede usar el único turno de la sede, como en accounts.rs. */
export function shiftAction(
  mode: "directa" | "mesas",
  ownShift: boolean | undefined,
  openRegisters: number,
  canOpen: boolean,
) {
  if (ownShift === undefined) return "retry";
  if (ownShift || (mode === "mesas" && openRegisters === 1)) return "pay";
  return canOpen ? "open" : "blocked";
}
