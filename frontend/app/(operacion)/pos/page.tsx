import type { Metadata } from "next";

import { PosScreen } from "@/components/pos/pos-screen";

// La sesión y la sede se resuelven en el navegador, igual que en el layout.
export const instant = false;

export const metadata: Metadata = { title: "Punto de venta · NEXACOR" };

export default function PosPage() {
  return <PosScreen />;
}
