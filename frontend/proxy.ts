import { NextResponse, type NextRequest } from "next/server";

import { AUTH_ENABLED, isPublicPath } from "@/lib/auth/config";

/**
 * Comprobación optimista de sesión: sin la cookie de sesión (`nexa_sid`),
 * las rutas privadas redirigen a `/login`. La autorización real (JWT, rol,
 * sucursal) la valida el backend Rust en cada llamada a `/api/*`.
 */
export async function proxy(request: NextRequest) {
  if (!AUTH_ENABLED) return NextResponse.next();

  const signedIn = request.cookies.get("nexa_sid")?.value === "1";
  const { pathname, search } = request.nextUrl;

  if (!signedIn && !isPublicPath(pathname)) {
    const login = new URL("/login", request.url);
    if (pathname !== "/") login.searchParams.set("next", `${pathname}${search}`);
    return NextResponse.redirect(login);
  }
  return NextResponse.next();
}

export const config = {
  // Todo salvo el proxy al backend, assets de Next y archivos estáticos.
  matcher: ["/((?!api|_next/static|_next/image|favicon.ico|.*\\.(?:png|jpg|jpeg|svg|webp|ico)$).*)"],
};
