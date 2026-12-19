import type { Metadata } from "next";

import { CourierPortalScreen } from "@/components/domicilios/courier-portal-screen";

export const metadata: Metadata = { title: "Vista repartidor · NEXACOR" };

export default function RepartidorPage() {
  return <CourierPortalScreen />;
}
