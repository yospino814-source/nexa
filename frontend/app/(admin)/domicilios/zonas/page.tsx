import type { Metadata } from "next";

import { ZonesSettingsScreen } from "@/components/domicilios/zones-settings-screen";
import { Topbar } from "@/components/nexa/topbar";

export const metadata: Metadata = { title: "Zonas y tarifas · Nexa POS" };

export default function ZonasPage() {
  return (
    <>
      <Topbar title="Zonas y tarifas" />
      <ZonesSettingsScreen />
    </>
  );
}
