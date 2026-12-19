import type { Metadata } from "next";

import { FleetSettlementsScreen } from "@/components/domicilios/fleet-settlements-screen";

export const metadata: Metadata = { title: "Domiciliarios y recaudos · NEXACOR" };

export default function FlotaPage() {
  return <FleetSettlementsScreen />;
}
