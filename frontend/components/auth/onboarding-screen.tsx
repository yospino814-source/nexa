"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  AlertTriangle,
  Boxes,
  Building,
  CheckCircle2,
  ChevronRight,
  CreditCard,
  FileText,
  Loader2,
  Package,
  Store,
  Users,
  UtensilsCrossed,
  Warehouse,
  Wine,
} from "lucide-react";

import { api, ApiError, friendlyError, type BusinessType } from "@/lib/api";
import { useSession } from "@/lib/stores/session";
import { AUTH_ENABLED } from "@/lib/auth/config";
import { cn } from "@/lib/utils";

import {
  AuthShell,
  FieldLabel,
  inputClass,
  primaryButtonClass,
} from "./auth-shell";

const BUSINESS_OPTIONS: {
  value: BusinessType;
  icon: typeof Store;
  title: string;
  description: string;
}[] = [
  { value: "TIENDA", icon: Store, title: "Tienda", description: "Productos de uso diario" },
  { value: "LICORERA", icon: Wine, title: "Licorera", description: "Licores, cervezas y cigarrillos" },
  { value: "BODEGA", icon: Warehouse, title: "Bodega", description: "Stock en varios lugares" },
  { value: "RESTAURANTE", icon: UtensilsCrossed, title: "Restaurante", description: "Comida y bebidas" },
  { value: "OTRO", icon: Boxes, title: "Otro", description: "Otro tipo de negocio" },
];

export function OnboardingScreen() {
  const router = useRouter();
  const { status, error, name: sessionName, boot, invitations } = useSession();

  const [businessName, setBusinessName] = useState("");
  const [businessType, setBusinessType] = useState<BusinessType>("TIENDA");
  const [branchName, setBranchName] = useState("Principal");
  const [customName, setCustomName] = useState<string | null>(null);
  const fullName = customName ?? sessionName ?? "";

  const [businessNameError, setBusinessNameError] = useState<string | null>(null);
  const [businessTypeError, setBusinessTypeError] = useState<string | null>(null);
  const [branchNameError, setBranchNameError] = useState<string | null>(null);
  const [fullNameError, setFullNameError] = useState<string | null>(null);
  const [generalError, setGeneralError] = useState<string | null>(null);

  const [submitting, setSubmitting] = useState(false);
  const [review, setReview] = useState(false);
  const [success, setSuccess] = useState(false);

  useEffect(() => {
    boot();
  }, [boot]);

  useEffect(() => {
    if (!AUTH_ENABLED || success || submitting) return;
    if (status === "signed-out") {
      router.replace("/login?next=/onboarding");
    } else if (status === "ready" || status === "choose-branch") {
      router.replace("/panel");
    }
  }, [status, router, success, submitting]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();

    setBusinessNameError(null);
    setBusinessTypeError(null);
    setBranchNameError(null);
    setFullNameError(null);
    setGeneralError(null);
    if (submitting) return;
    if (!review) {
      if (!businessName.trim()) setBusinessNameError("Escribe el nombre del negocio.");
      if (!branchName.trim()) setBranchNameError("Escribe el nombre de la sede.");
      if (!fullName.trim()) setFullNameError("Escribe tu nombre.");
      if (businessName.trim() && branchName.trim() && fullName.trim()) setReview(true);
      return;
    }
    setSubmitting(true);

    try {
      await api.onboarding.create({
        business_name: businessName.trim(),
        branch_name: branchName.trim(),
        full_name: fullName.trim(),
        business_type: businessType,
      });

      await boot();
      setSuccess(true);
    } catch (err: unknown) {
      setReview(false);
      if (err instanceof ApiError) {
        if (err.code === "ONBOARDING_ALREADY_MEMBER") {
          router.replace("/panel");
          return;
        }

        if (err.code === "ONBOARDING_INVALID") {
          const field = (err.data as { field?: string } | undefined)?.field;
          const msg = friendlyError(err);
          if (field === "business_name") {
            setBusinessNameError(msg);
          } else if (field === "business_type") {
            setBusinessTypeError(msg);
          } else if (field === "branch_name") {
            setBranchNameError(msg);
          } else if (field === "full_name") {
            setFullNameError(msg);
          } else {
            setGeneralError(msg);
          }
          return;
        }
      }

      setGeneralError("No pudimos crear el negocio. Intenta de nuevo en unos minutos.");
    } finally {
      setSubmitting(false);
    }
  }

  if (status === "loading") {
    return (
      <div className="flex min-h-screen flex-1 items-center justify-center bg-slate-50" aria-busy="true">
        <Loader2 className="size-8 animate-spin text-brand" aria-label="Cargando sesión" />
      </div>
    );
  }

  if (status === "error") {
    return (
      <AuthShell title="No pudimos iniciar">
        <div className="space-y-5 text-center">
          <AlertTriangle className="mx-auto size-12 rounded-2xl bg-amber-50 p-2.5 text-amber-600" />
          <p className="text-slate-600">{error}</p>
          <button
            onClick={() => boot()}
            className="flex h-12 w-full items-center justify-center rounded-2xl bg-brand font-semibold text-white hover:bg-brand-dark"
          >
            Reintentar
          </button>
        </div>
      </AuthShell>
    );
  }

  if (review && !success) {
    const details = [
      ["Negocio", businessName.trim()],
      ["Tipo", BUSINESS_OPTIONS.find((option) => option.value === businessType)?.title],
      ["Sede", branchName.trim()],
      ["Tu nombre", fullName.trim()],
    ];
    return (
      <AuthShell title="Revisa tus datos" subtitle="Paso 2 de 2 · Todavía puedes cambiar los datos antes de crear tu negocio.">
        <form key="review" onSubmit={handleSubmit} className="space-y-5">
          <dl className="divide-y divide-white/10 rounded-2xl border border-white/15 bg-white/5 px-4">
            {details.map(([label, value]) => (
              <div key={label} className="flex justify-between gap-4 py-3 text-sm">
                <dt className="shrink-0 text-[#C4C1D4]">{label}</dt>
                <dd className="min-w-0 text-right font-semibold wrap-anywhere text-white">{value}</dd>
              </div>
            ))}
          </dl>
          <p className="text-sm text-[#C4C1D4]">Después vas a poder agregar productos o importar tu catálogo.</p>
          <button type="submit" disabled={submitting} className={primaryButtonClass}>
            {submitting ? <Loader2 className="size-4 animate-spin" /> : <Building className="size-4" />}
            {submitting ? "Creando negocio…" : "Crear negocio"}
          </button>
          <button type="button" disabled={submitting} onClick={() => setReview(false)}
            className="w-full py-2 text-sm font-semibold text-white hover:underline">
            Editar datos
          </button>
        </form>
      </AuthShell>
    );
  }

  if (success) {
    const steps = [
      { title: "Importar catálogo desde CSV", href: "/inventario/importar", icon: Package },
      { title: "Completar datos del negocio", href: "/configuracion/negocio", icon: FileText },
      { title: "Invitar al equipo", href: "/configuracion/usuarios", icon: Users },
      { title: "Abrir caja", href: "/caja", icon: CreditCard },
    ];

    return (
      <AuthShell
        title="Tu negocio está listo"
        subtitle="Elige cómo empezar. Puedes completar el resto más adelante."
      >
        <div className="space-y-6">
          <div className="flex items-center justify-center gap-2 rounded-2xl bg-teal-50 p-3 text-sm font-semibold text-teal-800">
            <CheckCircle2 className="size-5 text-teal-600" />
            <span className="wrap-anywhere">{businessName.trim()} · Sede {branchName.trim()}</span>
          </div>

          <Link href="/inventario/producto/nuevo" className={primaryButtonClass}>
            <Package className="size-4" />
            {businessType === "RESTAURANTE" ? "Agregar mi primer plato" : "Agregar mi primer producto"}
          </Link>
          <div className="space-y-2.5">
            <p className="text-xs font-semibold tracking-wider text-[#B9B6C8] uppercase">
              Otras opciones
            </p>
            <div className="divide-y divide-white/10 rounded-2xl border border-white/15 bg-white/[0.04]">
              {steps.map((s) => {
                const Icon = s.icon;
                return (
                  <Link
                    key={s.href}
                    href={s.href}
                    className="flex items-center justify-between p-3.5 transition hover:bg-white/[0.08]"
                  >
                    <div className="flex items-center gap-3">
                      <Icon className="size-4 text-[#C9B8FF]" />
                      <span className="text-sm font-medium text-white">
                        {s.title}
                      </span>
                    </div>
                    <ChevronRight className="size-4 text-[#B9B6C8]" />
                  </Link>
                );
              })}
            </div>
          </div>

          <button
            onClick={() => router.push("/panel")}
            className="w-full py-2 text-sm font-semibold text-white hover:underline"
          >
            Ir al panel
          </button>
        </div>
      </AuthShell>
    );
  }

  return (
    <AuthShell
      title="Configura tu negocio"
      subtitle="Paso 1 de 2 · Contanos sobre tu negocio. Después vas a revisar los datos."
    >
      <form onSubmit={handleSubmit} className="space-y-4" noValidate>
        {invitations.length > 0 && (
          <div className="flex items-start gap-3 rounded-2xl border border-amber-200 bg-amber-50 p-4 text-xs text-amber-900">
            <AlertTriangle className="size-5 shrink-0 text-amber-600" />
            <div className="flex-1 space-y-2">
              <p>
                Tienes {invitations.length} {invitations.length === 1 ? "invitación pendiente" : "invitaciones pendientes"}. Si vas a trabajar en un negocio que ya existe, acéptala en vez de crear uno nuevo.
              </p>
              <button
                type="button"
                onClick={() => router.push("/panel")}
                className="rounded-full bg-amber-600 px-3 py-1 font-semibold text-white hover:bg-amber-700"
              >
                Ver invitaciones
              </button>
            </div>
          </div>
        )}

        {generalError && (
          <div className="rounded-2xl border border-red-200 bg-red-50 p-3 text-sm text-red-700">
            {generalError}
          </div>
        )}

        <div className="space-y-1.5">
          <FieldLabel htmlFor="onboarding-business">Nombre del negocio</FieldLabel>
          <input
            id="onboarding-business"
            type="text"
            required
            value={businessName}
            onChange={(e) => setBusinessName(e.target.value)}
            className={inputClass}
            placeholder="Licorera La 15"
          />
          <p className="text-xs text-[#B9B6C8]">
            Así aparece en la tirilla. Ej.: Licorera La 15
          </p>
          {businessNameError && (
            <p className="text-xs font-medium text-rose-400">{businessNameError}</p>
          )}
        </div>

        <div className="space-y-2">
          <FieldLabel htmlFor="onboarding-business-type">¿Qué tipo de negocio es?</FieldLabel>
          <div
            id="onboarding-business-type"
            role="radiogroup"
            aria-label="Tipo de negocio"
            className="grid grid-cols-2 gap-2.5 sm:grid-cols-3"
          >
            {BUSINESS_OPTIONS.map((opt) => {
              const Icon = opt.icon;
              const isSelected = businessType === opt.value;
              return (
                <button
                  key={opt.value}
                  type="button"
                  role="radio"
                  aria-checked={isSelected}
                  onClick={() => setBusinessType(opt.value)}
                  className={cn(
                    "flex flex-col items-start rounded-2xl border p-3 text-left transition-all",
                    isSelected
                      ? "border-[#C9B8FF] bg-[#6C3EF5]/25 ring-2 ring-[#6C3EF5]/40"
                      : "border-white/15 bg-white/[0.06] hover:border-white/30 hover:bg-white/[0.11]",
                  )}
                >
                  <Icon className={cn("mb-2 size-5", isSelected ? "text-[#D8CCFF]" : "text-[#B9B6C8]")} />
                  <span className="text-sm font-semibold text-white">{opt.title}</span>
                  <span className="mt-0.5 text-xs leading-snug text-[#C4C1D4]">{opt.description}</span>
                </button>
              );
            })}
          </div>
          {businessType === "RESTAURANTE" && (
            <p className="text-xs text-[#B9B6C8]">
              Las mesas y la cocina llegan más adelante. Por ahora vendes en mostrador.
            </p>
          )}
          <p className="text-xs text-[#B9B6C8]">
            Puedes cambiar esto cuando quieras en Ajustes.
          </p>
          {businessTypeError && (
            <p className="text-xs font-medium text-red-600">{businessTypeError}</p>
          )}
        </div>

        <div className="space-y-1.5">
          <FieldLabel htmlFor="onboarding-branch">Nombre de la sucursal</FieldLabel>
          <input
            id="onboarding-branch"
            type="text"
            required
            value={branchName}
            onChange={(e) => setBranchName(e.target.value)}
            className={inputClass}
            placeholder="Principal"
          />
          {branchNameError && (
            <p className="text-xs font-medium text-red-600">{branchNameError}</p>
          )}
        </div>

        <div className="space-y-1.5">
          <FieldLabel htmlFor="onboarding-fullname">Tu nombre</FieldLabel>
          <input
            id="onboarding-fullname"
            type="text"
            required
            value={fullName}
            onChange={(e) => setCustomName(e.target.value)}
            className={inputClass}
            placeholder="Pedro Pérez"
          />
          {fullNameError && (
            <p className="text-xs font-medium text-red-600">{fullNameError}</p>
          )}
        </div>

        <button
          type="submit"
          disabled={submitting}
          className={`${primaryButtonClass} mt-2`}
        >
          Revisar datos <ChevronRight className="size-4" />
        </button>
      </form>
    </AuthShell>
  );
}

