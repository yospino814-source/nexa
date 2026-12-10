import type { Metadata } from "next";

import { FleetSettlementsScreen } from "@/components/domicilios/fleet-settlements-screen";
import { Topbar } from "@/components/nexa/topbar";

export const metadata: Metadata = { title: "Domiciliarios y recaudos · Nexa POS" };

export default function FlotaPage() {
  return (
    <>
      <Topbar title="Domiciliarios y recaudos" />
      <FleetSettlementsScreen />
    </>
  );
}
