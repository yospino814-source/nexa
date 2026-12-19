import type { Metadata } from "next";

import { DispatchBoardScreen } from "@/components/domicilios/dispatch-board-screen";

export const metadata: Metadata = { title: "Domicilios y recogidas · NEXACOR" };

export default function DomiciliosPage() {
  return <DispatchBoardScreen />;
}
