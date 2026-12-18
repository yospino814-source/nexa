import type { Metadata } from "next";
import { OrdenesViewWrapper } from "@/components/ordenes/ordenes-view-wrapper";

export const metadata: Metadata = { title: "Cobros y facturación · NEXACOR" };

export default function OrdenesPage() {
  return <OrdenesViewWrapper />;
}
