import type { Metadata } from "next";

import { HomeScreen } from "@/components/inicio/home-screen";

export const metadata: Metadata = { title: "Inicio · NEXACOR" };

export default function PanelPage() {
  return <HomeScreen />;
}
