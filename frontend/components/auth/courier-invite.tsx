"use client";
import { useState } from "react";
import { deliveryApi } from "@/lib/api/delivery";
import { useSession } from "@/lib/stores/session";
import { AuthShell } from "./auth-shell";

export function CourierInvite({ children, email }: { children: React.ReactNode; email: string | null }) {
  const [code, setCode] = useState(() =>
    typeof window === "undefined" ? null : sessionStorage.getItem("courierInvite"),
  );
  const [error, fail] = useState("");
  const [busy, wait] = useState(false);
  if (!code) return children;
  function clear() {
    sessionStorage.removeItem("courierInvite");
    setCode(null);
  }
  return (
    <AuthShell title="Invitación de domiciliario">
      <p>¿Aceptas recibir tus entregas con la cuenta {email}?</p>
      {error && <p role="alert">{error}</p>}
      <button
        disabled={busy}
        className="my-4 w-full rounded-xl bg-indigo-600 p-3 text-white"
        onClick={async () => {
          wait(true);
          try {
            const branch = await deliveryApi.acceptCourier(code);
            sessionStorage.removeItem("courierInvite");
            await useSession.getState().boot();
            useSession.getState().selectBranch(branch);
            window.location.replace("/domicilios/repartidor");
          } catch {
            fail("No se pudo aceptar. Comprueba la conexión, la cuenta o solicita otro enlace.");
            wait(false);
          }
        }}
      >
        Aceptar invitación
      </button>
      <button disabled={busy} onClick={clear}>
        Cancelar
      </button>
    </AuthShell>
  );
}
