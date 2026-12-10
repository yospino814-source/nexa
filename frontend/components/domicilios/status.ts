import type { DeliveryJobStatus } from "@/lib/api/delivery";

export const JOB_STATUS_LABEL: Record<DeliveryJobStatus, string> = {
  CREATED: "Creado",
  WAITING_FOR_ASSIGNMENT: "Por asignar",
  ASSIGNED: "Asignado",
  ACCEPTED: "Aceptado",
  PICKED_UP: "Recogido",
  IN_TRANSIT: "En camino",
  ARRIVED: "En destino",
  DELIVERED: "Entregado",
  DELIVERY_FAILED: "Fallido",
  RETURNING: "Devolviendo",
  RETURNED_TO_STORE: "Devuelto a sede",
  ON_HOLD: "En pausa",
  CANCELLED: "Cancelado",
};

export const JOB_STATUS_BADGE: Record<DeliveryJobStatus, string> = {
  CREATED: "bg-slate-100 text-slate-700 border-slate-200",
  WAITING_FOR_ASSIGNMENT: "bg-amber-50 text-amber-800 border-amber-200",
  ASSIGNED: "bg-indigo-50 text-indigo-800 border-indigo-200",
  ACCEPTED: "bg-blue-50 text-blue-800 border-blue-200",
  PICKED_UP: "bg-sky-50 text-sky-800 border-sky-200",
  IN_TRANSIT: "bg-violet-50 text-violet-800 border-violet-200",
  ARRIVED: "bg-cyan-50 text-cyan-800 border-cyan-200",
  DELIVERED: "bg-emerald-50 text-emerald-800 border-emerald-200",
  DELIVERY_FAILED: "bg-rose-50 text-rose-800 border-rose-200",
  RETURNING: "bg-orange-50 text-orange-800 border-orange-200",
  RETURNED_TO_STORE: "bg-slate-100 text-slate-700 border-slate-300",
  ON_HOLD: "bg-yellow-50 text-yellow-800 border-yellow-200",
  CANCELLED: "bg-slate-100 text-slate-500 border-slate-200",
};

export const VEHICLE_LABEL: Record<string, string> = {
  MOTORCYCLE: "Moto",
  BICYCLE: "Bicicleta",
  CAR: "Carro",
  WALKING: "A pie",
  OTHER: "Otro",
};

export function formatCop(value: string | number | null | undefined): string {
  const num = typeof value === "number" ? value : Number(value ?? 0);
  if (!Number.isFinite(num)) return "$0";
  return new Intl.NumberFormat("es-CO", {
    style: "currency",
    currency: "COP",
    maximumFractionDigits: 0,
  }).format(num);
}
