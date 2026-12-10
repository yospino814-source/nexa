// Configuración pública de la autenticación propia de Nexa.

/** Sin NEXT_PUBLIC_USE_BACKEND=true la app corre en modo demo con mocks (sin login). */
export const AUTH_ENABLED = process.env.NEXT_PUBLIC_USE_BACKEND === "true";

/** Clave pública de Cloudflare Turnstile. Sin ella no se pide verificación anti-bots. */
export const TURNSTILE_SITE_KEY = process.env.NEXT_PUBLIC_TURNSTILE_SITE_KEY ?? "";
export const CAPTCHA_ENABLED = TURNSTILE_SITE_KEY !== "";

/** Rutas que no exigen sesión. El resto queda protegido por proxy.ts.
 *  `/design` (referencias de Stitch) solo existe fuera de producción. */
export const PUBLIC_PREFIXES = [
  "/login",
  "/registro",
  "/onboarding",
  "/tienda",
  ...(process.env.NODE_ENV === "production" ? [] : ["/design"]),
];

export function isPublicPath(pathname: string): boolean {
  return PUBLIC_PREFIXES.some((p) => pathname === p || pathname.startsWith(`${p}/`));
}
