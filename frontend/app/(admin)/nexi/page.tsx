import type { Metadata } from "next";

import { NexiWebScreen } from "@/components/nexi/nexi-web-screen";

export const metadata: Metadata = { title: "NEXI Assistant · Nexa POS" };

export default function NexiPage() {
  return <NexiWebScreen />;
}
