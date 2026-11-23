import type { Metadata } from "next";

import { CuentasScreen } from "@/components/cuentas/cuentas-screen";

export const metadata: Metadata = { title: "Cuentas abiertas · Nexa POS" };

export default function CuentasPage() {
  return <CuentasScreen />;
}
