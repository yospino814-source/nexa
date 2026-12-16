"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { CheckCircle2, Eye, EyeOff, Loader2, MailCheck } from "lucide-react";

import {
  authForgotPassword,
  authLogin,
  authResendVerification,
  authVerifyEmail,
} from "@/lib/auth/client";
import { AUTH_ENABLED, CAPTCHA_ENABLED } from "@/lib/auth/config";
import { homeFor, rememberDevice, useSession } from "@/lib/stores/session";
import { ApiError } from "@/lib/api";

import { AuthShell, FieldLabel, inputClass, primaryButtonClass } from "./auth-shell";
import { BranchPicker } from "./branch-picker";
import { Turnstile } from "./turnstile";

/** Solo rutas internas: evita redirecciones abiertas con ?next=https://... */
function safeNext(next: string | null): string | null {
  return next && next.startsWith("/") && !next.startsWith("//") ? next : null;
}

function loginErrorMessage(err: unknown): string {
  if (err instanceof ApiError) {
    if (err.code === "EMAIL_NOT_VERIFIED") return "Confirma tu correo antes de entrar (revisa tu bandeja).";
    if (err.code === "CAPTCHA_REQUIRED" || err.code === "CAPTCHA_FAILED") return err.message;
    if (err.status === 429) return "Demasiados intentos fallidos. Tu cuenta está bloqueada temporalmente (15 minutos).";
    if (err.status === 401) return "Email o contraseña incorrectos";
    return err.message || "No se pudo iniciar sesión.";
  }
  return "No se pudo conectar. Revisa tu conexión.";
}

/** Pantalla 11: iniciar sesión (+ elegir sucursal si trabaja en varias). */
export function LoginScreen() {
  const router = useRouter();
  const params = useSearchParams();
  const next = safeNext(params.get("next"));
  const verifyToken = params.get("verificar");
  const { status, branches, branchId, boot } = useSession();

  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPassword, setShowPassword] = useState(false);
  const [remember, setRemember] = useState(true);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [needsVerify, setNeedsVerify] = useState(false);
  const [resendDone, setResendDone] = useState(false);
  const [verifiedNotice, setVerifiedNotice] = useState<string | null>(null);
  const [resetSent, setResetSent] = useState(false);
  const [signedIn, setSignedIn] = useState(false);
  const [captchaToken, setCaptchaToken] = useState<string | null>(null);
  const [captchaReset, setCaptchaReset] = useState(0);
  // Cada token anti-bots sirve una vez: tras usarlo se pide otro.
  const renewCaptcha = () => setCaptchaReset((n) => n + 1);

  function goHome(chosen: string | null = branchId) {
    const role = branches.find((b) => b.id === chosen)?.role ?? null;
    router.replace(next ?? homeFor(role));
  }

  // Si llega con `?verificar=<token>` desde el correo, confirma la cuenta.
  useEffect(() => {
    if (!AUTH_ENABLED || !verifyToken) return;
    let active = true;
    authVerifyEmail(verifyToken)
      .then(() => {
        if (active) setVerifiedNotice("Correo confirmado. Ya puedes iniciar sesión.");
      })
      .catch((err: unknown) => {
        if (active) setError(loginErrorMessage(err));
      });
    return () => {
      active = false;
    };
  }, [verifyToken]);

  // Tras el login: ir a la app cuando la sesión queda lista.
  useEffect(() => {
    if (!signedIn) return;
    if (status === "ready") goHome();
    else if (status === "no-business") router.replace(next ?? "/panel");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [signedIn, status]);

  async function submit(e: React.FormEvent) {
    e.preventDefault();
    if (!AUTH_ENABLED) return;
    setSubmitting(true);
    setError(null);
    setNeedsVerify(false);
    setResendDone(false);

    const trimmedEmail = email.trim();
    if (CAPTCHA_ENABLED && !captchaToken) {
      setError("Espera un momento: estamos verificando que no seas un robot.");
      setSubmitting(false);
      return;
    }

    try {
      await authLogin({
        email: trimmedEmail,
        password,
        remember,
        captcha_token: captchaToken,
      });
      renewCaptcha();
    } catch (err: unknown) {
      renewCaptcha();
      if (err instanceof ApiError && err.code === "EMAIL_NOT_VERIFIED") {
        setNeedsVerify(true);
      }
      setError(loginErrorMessage(err));
      setSubmitting(false);
      return;
    }

    rememberDevice(remember);
    await boot();
    if (useSession.getState().status === "error") {
      setError(useSession.getState().error ?? "No se pudo conectar con el servidor.");
    } else {
      setSignedIn(true);
    }
    setSubmitting(false);
  }

  async function handleResendVerification() {
    const trimmedEmail = email.trim();
    if (!trimmedEmail) return;
    setError(null);
    try {
      await authResendVerification({ email: trimmedEmail, captcha_token: captchaToken });
      renewCaptcha();
      setResendDone(true);
    } catch (err: unknown) {
      renewCaptcha();
      setError(loginErrorMessage(err));
    }
  }

  async function forgotPassword() {
    if (!AUTH_ENABLED) return;
    if (!email.trim()) {
      setError("Escribe tu email y toca de nuevo “¿Olvidaste tu contraseña?”.");
      return;
    }
    if (CAPTCHA_ENABLED && !captchaToken) {
      setError("Espera un momento: estamos verificando que no seas un robot.");
      return;
    }
    setError(null);
    try {
      await authForgotPassword({ email: email.trim(), captcha_token: captchaToken });
      renewCaptcha();
      setResetSent(true);
    } catch (err: unknown) {
      renewCaptcha();
      setError(loginErrorMessage(err));
    }
  }

  if (!AUTH_ENABLED) {
    return (
      <AuthShell title="Modo demo" subtitle="El login se activa al conectar el backend">
        <div className="space-y-4 text-sm text-slate-600">
          <p>
            Falta <code className="rounded bg-slate-100 px-1">NEXT_PUBLIC_USE_BACKEND=true</code> en{" "}
            <code className="rounded bg-slate-100 px-1">.env.local</code>. Mientras tanto la app usa datos de prueba.
          </p>
          <Link href="/panel" className={primaryButtonClass}>
            Entrar al demo
          </Link>
          <p className="text-center text-sm text-slate-500">
            ¿No tienes cuenta?{" "}
            <Link href="/registro" className="font-semibold text-brand hover:underline">
              Crear cuenta
            </Link>
          </p>
        </div>
      </AuthShell>
    );
  }

  if (signedIn && status === "choose-branch") {
    return (
      <AuthShell title="¿Dónde vas a trabajar hoy?" subtitle="Elige la sucursal para esta sesión">
        <BranchPicker onChosen={(id) => goHome(id)} />
      </AuthShell>
    );
  }

  if (resetSent) {
    return (
      <AuthShell title="Revisa tu correo">
        <div className="space-y-5 text-center">
          <MailCheck className="mx-auto size-12 rounded-2xl bg-teal-50 p-2.5 text-brand" />
          <p className="text-slate-600">
            Si <strong>{email}</strong> tiene una cuenta, te enviamos un enlace para crear una contraseña nueva.
          </p>
          <button type="button" onClick={() => setResetSent(false)} className={primaryButtonClass}>
            Volver a entrar
          </button>
        </div>
      </AuthShell>
    );
  }

  return (
    <AuthShell title="Bienvenido de nuevo" subtitle="Entra para seguir vendiendo">
      <form onSubmit={submit} className="space-y-5" noValidate>
        {verifiedNotice && (
          <p className="flex items-center gap-2 rounded-2xl border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm font-medium text-emerald-700">
            <CheckCircle2 className="size-4 shrink-0" />
            {verifiedNotice}
          </p>
        )}

        {error && (
          <div role="alert" className="space-y-2 rounded-2xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm font-medium text-rose-700">
            <p>{error}</p>
            {needsVerify && !resendDone && (
              <button
                type="button"
                onClick={handleResendVerification}
                className="text-xs font-semibold underline hover:text-rose-900"
              >
                Reenviar correo de confirmación
              </button>
            )}
            {resendDone && (
              <p className="text-xs font-normal text-rose-800">
                Te enviamos un correo nuevo. Revisa tu bandeja y la carpeta de spam.
              </p>
            )}
          </div>
        )}

        <div className="space-y-1.5">
          <FieldLabel htmlFor="email">Email</FieldLabel>
          <input
            id="email"
            type="email"
            autoComplete="email"
            autoFocus
            required
            placeholder="usuario@email.com"
            value={email}
            onChange={(e) => setEmail(e.target.value)}
            disabled={submitting}
            className={inputClass}
          />
        </div>

        <div className="space-y-1.5">
          <div className="flex items-center justify-between">
            <FieldLabel htmlFor="password">Contraseña</FieldLabel>
            <button type="button" onClick={forgotPassword} className="text-xs font-semibold text-brand hover:underline">
              ¿Olvidaste tu contraseña?
            </button>
          </div>
          <div className="relative">
            <input
              id="password"
              type={showPassword ? "text" : "password"}
              autoComplete="current-password"
              required
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              disabled={submitting}
              className={`${inputClass} pr-12`}
            />
            <button
              type="button"
              onClick={() => setShowPassword((v) => !v)}
              aria-label={showPassword ? "Ocultar contraseña" : "Mostrar contraseña"}
              className="absolute inset-y-0 right-0 flex w-12 items-center justify-center text-slate-400 hover:text-slate-600"
            >
              {showPassword ? <EyeOff className="size-5" /> : <Eye className="size-5" />}
            </button>
          </div>
        </div>

        <label className="flex items-center gap-2 text-sm text-slate-600">
          <input
            type="checkbox"
            checked={remember}
            onChange={(e) => setRemember(e.target.checked)}
            className="size-4 rounded accent-[var(--brand)]"
          />
          Recordarme en este equipo
        </label>

        <Turnstile onToken={setCaptchaToken} resetKey={captchaReset} action="login" />

        <button type="submit" disabled={submitting || !email || !password} className={primaryButtonClass}>
          {submitting ? (
            <>
              <Loader2 className="size-5 animate-spin" /> Entrando…
            </>
          ) : (
            "Entrar"
          )}
        </button>

        <p className="text-center text-sm text-slate-500">
          ¿No tienes cuenta?{" "}
          <Link href="/registro" className="font-semibold text-brand hover:underline">
            Crear cuenta
          </Link>
        </p>
      </form>
    </AuthShell>
  );
}
