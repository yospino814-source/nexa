import type { Metadata } from "next";

import { TiersScreen } from "@/components/configuracion/tiers-screen";

export const metadata: Metadata = {
  title: "Tarifas y presentaciones · Nexa POS",
};

export default function TarifasPage() {
  return <TiersScreen />;
}
