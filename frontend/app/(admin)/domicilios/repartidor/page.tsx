import type { Metadata } from "next";

import { CourierPortalScreen } from "@/components/domicilios/courier-portal-screen";
import { Topbar } from "@/components/nexa/topbar";

export const metadata: Metadata = { title: "Vista repartidor · Nexa POS" };

export default function RepartidorPage() {
  return (
    <>
      <Topbar title="Vista repartidor" />
      <CourierPortalScreen />
    </>
  );
}
