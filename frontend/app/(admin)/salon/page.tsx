import type { Metadata } from "next";

import { SalonAdminScreen } from "@/components/salon/salon-admin-screen";
import { Topbar } from "@/components/nexa/topbar";

export const metadata: Metadata = { title: "Mesas del salón · Nexa POS" };

export default function SalonPage() {
  return (
    <>
      <Topbar title="Mesas del salón" />
      <SalonAdminScreen />
    </>
  );
}
