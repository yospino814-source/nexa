"use client";

import { useState } from "react";
import Link from "next/link";
import { useSearchParams } from "next/navigation";
import { CheckCircle2, Loader2 } from "lucide-react";

import { authResetPassword } from "@/lib/auth/client";
import { AUTH_ENABLED } from "@/lib/auth/config";
import { ApiError } from "@/lib/api";

import { AuthShell, FieldLabel, inputClass, primaryButtonClass } from "./auth-shell";

const MIN_LENGTH = 8;

/**
 * Destino del enlace de "¿Olvidaste tu contraseña?". Recibe `?token=` en la URL
 * y llama a `POST /v1/auth/reset-password` en el backend propio.
 */
export function ResetPasswordScreen() {
  const params = useSearchParams();
  const token = params.get("token")?.trim() ?? "";
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [saving, setSaving] = useState(false);
  const [done, setDone] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function save(e: React.FormEvent) {
    e.preventDefault();
    if (password.length < MIN_LENGTH) return setError(`La contraseña debe tener al menos ${MIN_LENGTH} caracteres.`);
    if (password !== confirm) return setError("Las contraseñas no coinciden.");
    if (!AUTH_ENABLED || !token) return;
    setSaving(true);
    setError(null);
    try {
      await authResetPassword({ token, password });
      setDone(true);
    } catch (err: unknown) {
      if (err instanceof ApiError && err.message) {
        setError(err.message);
      } else {
        setError("No se pudo guardar la contraseña. Pide un enlace nuevo.");
      }
    } finally {
      setSaving(false);
    }
  }

  if (!AUTH_ENABLED || !token) {
    return (
      <AuthShell title="Enlace vencido o inválido" subtitle="Pide uno nuevo desde la pantalla de inicio de sesión">
        <Link href="/login" className={primaryButtonClass}>
          Volver a iniciar sesión
        </Link>
      </AuthShell>
    );
  }

  if (done) {
    return (
      <AuthShell title="Contraseña actualizada">
        <div className="space-y-5 text-center">
          <CheckCircle2 className="mx-auto size-12 rounded-2xl bg-emerald-50 p-2.5 text-emerald-600" />
          <p className="text-slate-600">Ya puedes iniciar sesión con tu contraseña nueva.</p>
          <Link href="/login" className={primaryButtonClass}>
            Ir a iniciar sesión
          </Link>
        </div>
      </AuthShell>
    );
  }

  return (
    <AuthShell title="Crea una contraseña nueva">
      <form onSubmit={save} className="space-y-5" noValidate>
        {error && (
          <p role="alert" className="rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm font-medium text-rose-700">
            {error}
          </p>
        )}
        <div className="space-y-1.5">
          <FieldLabel htmlFor="new-password">Contraseña nueva</FieldLabel>
          <input
            id="new-password"
            type="password"
            autoComplete="new-password"
            autoFocus
            value={password}
            onChange={(e) => setPassword(e.target.value)}
            className={inputClass}
          />
        </div>
        <div className="space-y-1.5">
          <FieldLabel htmlFor="confirm-password">Repetila</FieldLabel>
          <input
            id="confirm-password"
            type="password"
            autoComplete="new-password"
            value={confirm}
            onChange={(e) => setConfirm(e.target.value)}
            className={inputClass}
          />
        </div>
        <button type="submit" disabled={saving || !password} className={primaryButtonClass}>
          {saving && <Loader2 className="size-5 animate-spin" />} Guardar contraseña
        </button>
      </form>
    </AuthShell>
  );
}
