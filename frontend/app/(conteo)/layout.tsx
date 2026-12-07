import { Suspense } from "react";

import { RouteGuard } from "@/components/auth/route-guard";
import { SessionGate } from "@/components/auth/session-gate";
import { DesignShell } from "@/components/nexa/design-shell";
import { NexiFloat } from "@/components/nexa/nexi-float";

import "../design-shell.css";
import "../design-nx.css";
import "../design-inv.css";

/** Depende de la sesión del navegador: ver app/(admin)/layout.tsx. */
export const instant = false;

/** Conteo dentro del módulo Inventario; el formulario sigue adaptado al celular. */
export default function MobileLayout({ children }: { children: React.ReactNode }) {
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
