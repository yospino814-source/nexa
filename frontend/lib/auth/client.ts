"use client";

import { API_URL, ApiError } from "@/lib/api/client";
import type { ApiErrorBody } from "@/lib/api/types";

import { AUTH_ENABLED } from "./config";

type TokenResponse = {
  access_token: string;
  token_type: string;
  expires_in: number;
};

export type AuthProfile = {
  email: string;
  full_name: string;
};

let accessToken: string | null = null;
let expiresAt = 0;
let refreshInFlight: Promise<string | null> | null = null;

function setSessionToken(token: string, expiresInSeconds: number) {
  accessToken = token;
  expiresAt = Date.now() + expiresInSeconds * 1000;
}

export function clearSessionToken() {
  accessToken = null;
  expiresAt = 0;
}

async function authPost<T>(path: string, body?: unknown): Promise<T> {
  const response = await fetch(`${API_URL}${path}`, {
    method: "POST",
    credentials: "include",
    headers: body !== undefined ? { "content-type": "application/json" } : {},
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  if (!response.ok) {
    const errBody = (await response.json().catch(() => null)) as ApiErrorBody | null;
    throw new ApiError(response.status, errBody?.error ?? response.statusText, errBody?.code, errBody?.data);
  }
  if (response.status === 204) return undefined as T;
  return (await response.json()) as T;
}

/** Renueva el access token usando la cookie HttpOnly `nexa_rt` (deduplicado). */
export async function refreshAccessToken(): Promise<string | null> {
  if (!AUTH_ENABLED) return null;
  if (refreshInFlight) return refreshInFlight;

  refreshInFlight = (async () => {
    try {
      const response = await fetch(`${API_URL}/v1/auth/refresh`, {
        method: "POST",
        credentials: "include",
      });
      if (!response.ok) {
        clearSessionToken();
        return null;
      }
      const data = (await response.json()) as TokenResponse;
      setSessionToken(data.access_token, data.expires_in);
      return data.access_token;
    } catch {
      return null;
    } finally {
      refreshInFlight = null;
    }
  })();

  return refreshInFlight;
}

/** JWT vigente en memoria; si venció o faltan < 30s, renueva con el refresh token. */
export async function currentAccessToken(): Promise<string | null> {
  if (!AUTH_ENABLED) return null;
  if (accessToken && Date.now() < expiresAt - 30_000) {
    return accessToken;
  }
  return refreshAccessToken();
}

export async function authLogin(input: {
  email: string;
  password: string;
  remember?: boolean;
  captcha_token?: string | null;
}): Promise<string> {
  const data = await authPost<TokenResponse>("/v1/auth/login", {
    email: input.email,
    password: input.password,
    remember: input.remember ?? true,
    captcha_token: input.captcha_token ?? null,
  });
  setSessionToken(data.access_token, data.expires_in);
  return data.access_token;
}

export async function authRegister(input: {
  email: string;
  password: string;
  full_name: string;
  captcha_token?: string | null;
}): Promise<{ status: string; verification_required: boolean }> {
  return authPost("/v1/auth/register", {
    email: input.email,
    password: input.password,
    full_name: input.full_name,
    captcha_token: input.captcha_token ?? null,
  });
}

export async function authVerifyEmail(token: string): Promise<void> {
  await authPost("/v1/auth/verify-email", { token });
}

export async function authForgotPassword(input: {
  email: string;
  captcha_token?: string | null;
}): Promise<void> {
  await authPost("/v1/auth/forgot-password", {
    email: input.email,
    captcha_token: input.captcha_token ?? null,
  });
}

export async function authResendVerification(input: {
  email: string;
  captcha_token?: string | null;
}): Promise<void> {
  await authPost("/v1/auth/resend-verification", {
    email: input.email,
    captcha_token: input.captcha_token ?? null,
  });
}

export async function authResetPassword(input: { token: string; password: string }): Promise<void> {
  await authPost("/v1/auth/reset-password", input);
}

export async function authLogout(): Promise<void> {
  clearSessionToken();
  if (!AUTH_ENABLED) return;
  try {
    await fetch(`${API_URL}/v1/auth/logout`, {
      method: "POST",
      credentials: "include",
    });
  } catch {
    // Si la red falla, al menos limpiamos el token en memoria.
  }
}

export async function authMe(token: string): Promise<AuthProfile | null> {
  try {
    const response = await fetch(`${API_URL}/v1/auth/me`, {
      headers: { authorization: `Bearer ${token}` },
      credentials: "include",
    });
    if (!response.ok) return null;
    return (await response.json()) as AuthProfile;
  } catch {
    return null;
  }
}
