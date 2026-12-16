"use client";

import { useState } from "react";
import { api } from "@/lib/api";
import { useSession } from "@/lib/stores/session";

export function InvitationCode({onAccepted}: {onAccepted?: () => void}) {
  const boot = useSession(s => s.boot);
  const [codeError, setCodeError] = useState("");
  const [busy, setBusy] = useState(false);
  return (
    <form className="space-y-3" onSubmit={async (event) => {
      event.preventDefault();
      const code = String(new FormData(event.currentTarget).get("code")).trim();
      setBusy(true);
      setCodeError("");
      try {
        await api.invitations.redeem(code);
        await boot();
        onAccepted?.();
      } catch {
        setCodeError("No se pudo aceptar. Verifica el correo y el código o solicita otra invitación.");
      } finally {
        setBusy(false);
      }
    }}>
      <label>Código de invitación
        <input name="code" required autoComplete="off" className="mt-2 w-full rounded-xl border p-3" />
      </label>
      {codeError && <p role="alert" className="text-sm text-rose-700">{codeError}</p>}
      <button disabled={busy} className="font-semibold text-brand">Aceptar invitación</button>
    </form>
  );
}
