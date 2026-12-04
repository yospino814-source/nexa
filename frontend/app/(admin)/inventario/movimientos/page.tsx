import { Suspense } from "react";
import type { Metadata } from "next";

import { KardexScreen } from "@/components/inventario/kardex-screen";

export const metadata: Metadata = {
  title: "Movimientos de inventario · Nexa POS",
};

export default function MovimientosPage() {
  return (
    <>
      {/* useSearchParams (filtro ?producto=) necesita un limite de Suspense. */}
      <Suspense>
        <KardexScreen />
      </Suspense>
    </>
  );
}
