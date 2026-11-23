import { Suspense } from "react";

import { RouteGuard } from "@/components/auth/route-guard";
import { SessionGate } from "@/components/auth/session-gate";
import { BottomNav } from "@/components/nexa/bottom-nav";
import { Sidebar } from "@/components/nexa/sidebar";

/**
 * Las pantallas del panel dependen de la sesión del navegador (Supabase y
 * zustand), así que no pueden abrir "instantáneas" desde el prerender. Se
 * desactiva la validación de navegación instantánea de Next (solo da avisos en
 * desarrollo) en vez de dibujar pantallas sin sesión.
 */
export const instant = false;

/** Layout de administración: menú de 84 px + contenido (cada página pone su Topbar). */
export default function AdminLayout({ children }: { children: React.ReactNode }) {
  return (
    <Suspense fallback={null}>
      <SessionGate>
        <RouteGuard>
          <div className="flex min-h-screen w-full bg-slate-50 text-slate-900">
            <Sidebar />
            <main className="nx-admin min-w-0 flex-1 pb-16 md:pb-0">{children}</main>
            <BottomNav />
          </div>
        </RouteGuard>
      </SessionGate>
    </Suspense>
  );
}
