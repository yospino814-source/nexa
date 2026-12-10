import type { Metadata } from "next";

import { DispatchBoardScreen } from "@/components/domicilios/dispatch-board-screen";
import { Topbar } from "@/components/nexa/topbar";

export const metadata: Metadata = { title: "Tablero de despacho · Nexa POS" };

export default function DomiciliosPage() {
  return (
    <>
      <Topbar title="Tablero de despacho" />
      <DispatchBoardScreen />
    </>
  );
}
