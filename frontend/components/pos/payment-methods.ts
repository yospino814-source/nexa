import { ArrowLeftRight, Banknote, CalendarClock, CreditCard, QrCode, type LucideIcon } from "lucide-react";

import type { PaymentMethod } from "@/lib/api";

export type PaymentMethodItem = {
  id: PaymentMethod;
  label: string;
  icon: LucideIcon;
  tone: string;
};

export const PAYMENT_METHODS: PaymentMethodItem[] = [
  { id: "EFECTIVO", label: "Efectivo", icon: Banknote, tone: "text-emerald-600" },
  { id: "DATAFONO", label: "Datáfono", icon: CreditCard, tone: "text-sky-600" },
  { id: "QR", label: "Nequi / QR", icon: QrCode, tone: "text-violet-600" },
  { id: "TRANSFERENCIA", label: "Transferencia", icon: ArrowLeftRight, tone: "text-indigo-600" },
  { id: "CREDITO", label: "Crédito", icon: CalendarClock, tone: "text-amber-600" },
];

/**
 * Retorna los métodos de pago disponibles en el POS según si el fiado está activo (R5.4).
 */
export function getPaymentMethods(options?: { usesCredit?: boolean }): PaymentMethodItem[] {
  const usesCredit = options?.usesCredit ?? false;
  if (!usesCredit) {
    return PAYMENT_METHODS.filter((m) => m.id !== "CREDITO");
  }
  return PAYMENT_METHODS;
}

