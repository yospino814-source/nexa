import type { Metadata } from "next";

import { ZonesSettingsScreen } from "@/components/domicilios/zones-settings-screen";

export const metadata: Metadata = { title: "Zonas y tarifas · NEXACOR" };

export default function ZonasPage() {
  return <ZonesSettingsScreen />;
}
