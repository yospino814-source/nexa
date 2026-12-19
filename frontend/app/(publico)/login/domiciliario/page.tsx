"use client";
import { useEffect, useState } from "react";
import Link from "next/link";
import { AuthShell } from "@/components/auth/auth-shell";
export default function CourierEntry() {
  const [valid, show] = useState(false);
  useEffect(() => {
    const code = window.location.hash.slice(1);
    if (/^[a-f0-9]{8}-(?:[a-f0-9]{4}-){3}[a-f0-9]{12}$/i.test(code)) {
      sessionStorage.setItem("courierInvite", code);
      history.replaceState(null, "", location.pathname);
    }
    queueMicrotask(() => show(!!sessionStorage.getItem("courierInvite")));
  }, []);
  return (
    <AuthShell title="Mis entregas">
      {valid ? (
        <div className="grid gap-4 text-center">
          <p>Ingresa con tu cuenta para aceptar la invitación de domiciliario.</p>
          <Link className="rounded-xl bg-indigo-600 p-3 text-white" href="/domicilios/repartidor">
            Ingresar
          </Link>
          <Link href="/registro">Crear mi cuenta</Link>
        </div>
      ) : (
        <p>Abre el enlace completo de WhatsApp.</p>
      )}
    </AuthShell>
  );
}
