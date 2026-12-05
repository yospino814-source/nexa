import type { Metadata } from "next";

import { InvoiceCaptureScreen } from "@/components/compras/factura/invoice-capture-screen";

export const metadata: Metadata = { title: "Recibir con factura · Nexa POS" };

export default function RecibirConFacturaPage() {
  return <InvoiceCaptureScreen />;
}
