import type { Metadata } from "next";

import { HomeScreen } from "@/components/inicio/home-screen";

export const metadata: Metadata = { title: "Inicio · Nexa POS" };

export default function PanelPage() {
  return <HomeScreen />;
}
