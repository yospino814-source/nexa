import type { Metadata } from "next";

import { StorefrontPreview } from "@/components/tiendas/storefront-preview";

export const metadata: Metadata = { title: "Vista previa de tiendas · NEXA POS" };

export default function StorefrontPreviewPage() {
  return <StorefrontPreview />;
}
