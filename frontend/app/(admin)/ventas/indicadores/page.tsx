import type { Metadata } from "next";

import { Topbar } from "@/components/nexa/topbar";
import { PanelScreen } from "@/components/panel/panel-screen";

export const metadata: Metadata = { title: "Indicadores del negocio · Nexa POS" };

/** Tablero por periodo (antes era el Panel principal); Inicio ahora muestra solo lo del día. */
export default function IndicadoresPage() {
  return (
    <>
      <Topbar title="Indicadores del negocio" />
      <PanelScreen />
    </>
  );
}
