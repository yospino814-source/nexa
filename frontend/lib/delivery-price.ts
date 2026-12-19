import type { DeliverySettings, DeliveryZone } from "./api/delivery";

export function deliveryPrice(settings: DeliverySettings, subtotal: number, entry: string, zone?: DeliveryZone) {
  if (zone && subtotal < Number(zone.min_order)) return null;
  const limit = zone ? zone.free_from : settings.free_delivery_from;
  if (limit != null && subtotal >= Number(limit)) return 0;
  const base = Number(settings.default_fee);
  if (settings.fee_mode === "FIXED") return base;
  if (settings.fee_mode === "ZONE") return zone ? Number(zone.fee) : base;
  if (!/^\d+(?:\.\d{1,2})?$/.test(entry)) return null;
  const n = Number(entry);
  if (!Number.isFinite(n)) return null;
  if (settings.fee_mode === "MANUAL") return n;
  if (settings.fee_mode !== "DISTANCE" || n <= 0 || n > 9999) return null;
  return Math.round((Math.round(base * 100) * 100 + Math.round(n * 100) * Math.round(Number(settings.fee_per_km) * 100)) / 10000);
}
