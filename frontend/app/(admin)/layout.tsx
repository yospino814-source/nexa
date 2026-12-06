import { Suspense } from "react";

import { RouteGuard } from "@/components/auth/route-guard";
import { SessionGate } from "@/components/auth/session-gate";
import { DesignShell } from "@/components/nexa/design-shell";
import { NexiFloat } from "@/components/nexa/nexi-float";

import "../design-shell.css";
import "../design-nx.css";
import "../design-inv.css";

/**
 * Las pantallas del panel dependen de la sesión del navegador (Supabase y
 * zustand), así que no pueden abrir "instantáneas" desde el prerender. Se
 * desactiva la validación de navegación instantánea de Next (solo da avisos en
 * desarrollo) en vez de dibujar pantallas sin sesión.
 */
export const instant = false;

/** Layout de administración: menú lateral del diseño definitivo + contenido (cada página pone su Topbar). */
export default function AdminLayout({ children }: { children: React.ReactNode }) {
  return (
    <Suspense fallback={null}>
      <SessionGate>
        <RouteGuard>
          <DesignShell>
            <main className="nx-admin min-w-0">{children}</main>
            <NexiFloat />
          </DesignShell>
        </RouteGuard>
      </SessionGate>
    </Suspense>
  );
}
