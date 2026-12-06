import { Suspense } from "react";

import { RouteGuard } from "@/components/auth/route-guard";
import { SessionGate } from "@/components/auth/session-gate";
import { DesignShell } from "@/components/nexa/design-shell";
import { NexiFloat } from "@/components/nexa/nexi-float";

import "../design-shell.css";
import "../design-nx.css";
import "../design-pos.css";

/** Depende de la sesión del navegador: ver app/(admin)/layout.tsx. */
export const instant = false;

/** Layout de operación (POS, cuentas y caja): el mismo menú lateral del diseño definitivo. */
export default function OperationLayout({ children }: { children: React.ReactNode }) {
  return (
    <Suspense fallback={null}>
      <SessionGate>
        <RouteGuard>
          <DesignShell>
            <main className="nx-admin flex h-full min-h-0 min-w-0 flex-col">{children}</main>
            <NexiFloat />
          </DesignShell>
        </RouteGuard>
      </SessionGate>
    </Suspense>
  );
}
