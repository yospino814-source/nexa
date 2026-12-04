import type { Metadata } from "next";

import { InventoryScreen } from "@/components/inventario/inventory-screen";

export const metadata: Metadata = { title: "Inventario · Nexa POS" };

export default function InventarioPage() {
  return <InventoryScreen />;
}
