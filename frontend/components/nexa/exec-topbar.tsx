"use client";

import { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";
import {
  ArrowRight,
  Bell,
  Check,
  ChevronDown,
  HelpCircle,
  LogOut,
  Search,
  Settings,
  Store,
} from "lucide-react";

import { canOpen } from "@/lib/route-permissions";
import { ROLE_LABELS, useCurrentBranch, useSession } from "@/lib/stores/session";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";

const QUICK_SEARCH_ROUTES = [
  { label: "Inicio", href: "/panel", keywords: "inicio panel resumen dashboard" },
  { label: "Asistente NEXI (IA)", href: "/nexi", keywords: "nexi ia inteligencia asistente preguntas analisis" },
  { label: "Punto de venta (Nueva venta)", href: "/pos", keywords: "pos vender caja cobrar" },
  { label: "Mesas del salón", href: "/salon", keywords: "mesas salon zonas terraza" },
  { label: "Cuentas abiertas", href: "/cuentas", keywords: "cuentas mesas comandas" },
  { label: "Tablero de despacho (Domicilios)", href: "/domicilios", keywords: "domicilios entregas despacho" },
  { label: "Domiciliarios y recaudos", href: "/domicilios/flota", keywords: "repartidores flota cod recaudo" },
  { label: "Zonas y tarifas de domicilio", href: "/domicilios/zonas", keywords: "zonas tarifas envio" },
  { label: "Cobros y facturación", href: "/ordenes", keywords: "ordenes ventas facturas recibos" },
  { label: "Productos e inventario", href: "/inventario", keywords: "productos stock inventario catalogo" },
  { label: "Importar productos (Excel / CSV)", href: "/inventario/importar", keywords: "importar excel csv" },
  { label: "Clientes", href: "/clientes", keywords: "clientes cartera" },
  { label: "Caja y turnos", href: "/caja", keywords: "caja turno arqueo" },
  { label: "Configuración", href: "/configuracion", keywords: "ajustes configuracion negocio" },
];

export function ExecTopbar({
  hasAlerts = false,
  onBellClick,
}: {
  hasAlerts?: boolean;
  onBellClick?: () => void;
}) {
  const router = useRouter();
  const branch = useCurrentBranch();
  const { can, features, branches, selectBranch, name, email, signOut } = useSession();
  const [searchOpen, setSearchOpen] = useState(false);
  const [helpOpen, setHelpOpen] = useState(false);
  const [searchQuery, setSearchQuery] = useState("");

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((prev) => !prev);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const ctx = { usesCredit: features.uses_credit, usesWarehouses: features.uses_warehouses };
  const may = (href: string) => canOpen(href, can, ctx);

  const searchMatches = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return QUICK_SEARCH_ROUTES.filter(
      (r) =>
        may(r.href) &&
        (!q || r.label.toLowerCase().includes(q) || r.keywords.toLowerCase().includes(q)),
    );
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [searchQuery, can, features]);

  const roleLabel = ROLE_LABELS[branch.role] ?? branch.role;
  const userInitial = (name?.trim()?.[0] ?? "N").toUpperCase();

  return (
    <>
      <header className="nexacor-topbar sticky top-0 z-20 flex h-14 items-center justify-between gap-4 border-b border-slate-200/80 bg-white/95 px-5 backdrop-blur">
        <button
          type="button"
          onClick={() => setSearchOpen(true)}
          className="flex h-9 w-full max-w-xl items-center justify-between rounded-xl border border-slate-200 bg-slate-50/80 px-3.5 text-sm text-slate-400 transition hover:border-slate-300 hover:bg-white"
        >
          <span className="flex items-center gap-2.5 truncate">
            <Search className="size-4 shrink-0 text-slate-400" />
            <span className="truncate">
              Buscar en NEXACOR (ventas, clientes, productos, órdenes...)
            </span>
          </span>
          <kbd className="hidden rounded-md border border-slate-200 bg-white px-2 py-0.5 font-sans text-[11px] font-medium text-slate-500 sm:inline-block">
            Ctrl + K
          </kbd>
        </button>

        <div className="flex shrink-0 items-center gap-2.5">
          <DropdownMenu>
            <DropdownMenuTrigger className="hidden h-9 items-center gap-2.5 rounded-xl border border-slate-200 bg-white px-3 text-left transition hover:bg-slate-50 sm:flex">
              <span className="grid size-6 place-items-center rounded-lg bg-indigo-50 text-indigo-600">
                <Store className="size-3.5" />
              </span>
              <span className="leading-tight">
                <span className="block text-xs font-semibold text-slate-800">{branch.name}</span>
                <span className="flex items-center gap-1 text-[10px] font-medium text-emerald-600">
                  <span className="size-1.5 rounded-full bg-emerald-500" />
                  Abierta
                </span>
              </span>
              {branches.length > 1 && <ChevronDown className="ml-1 size-3.5 text-slate-400" />}
            </DropdownMenuTrigger>
            {branches.length > 1 && (
              <DropdownMenuContent align="end" className="min-w-52">
                <DropdownMenuGroup>
                  <DropdownMenuLabel>Cambiar de sede</DropdownMenuLabel>
                  {branches.map((b) => (
                    <DropdownMenuItem key={b.id} onClick={() => selectBranch(b.id)}>
                      <span className="flex-1">{b.name}</span>
                      {b.id === branch.id && <Check className="size-4 text-indigo-600" />}
                    </DropdownMenuItem>
                  ))}
                </DropdownMenuGroup>
              </DropdownMenuContent>
            )}
          </DropdownMenu>

          <button
            type="button"
            aria-label="Ver alertas y notificaciones"
            onClick={() => (onBellClick ? onBellClick() : router.push("/panel"))}
            className="relative grid size-9 place-items-center rounded-xl border border-slate-200 bg-white text-slate-600 transition hover:bg-slate-50"
          >
            <Bell className="size-4" />
            {hasAlerts && (
              <span className="absolute top-1.5 right-1.5 size-2 rounded-full bg-rose-500 ring-2 ring-white" />
            )}
          </button>

          <button
            type="button"
            aria-label="Atajos y ayuda"
            onClick={() => setHelpOpen(true)}
            className="grid size-9 place-items-center rounded-xl border border-slate-200 bg-white text-slate-600 transition hover:bg-slate-50"
          >
            <HelpCircle className="size-4" />
          </button>

          <DropdownMenu>
            <DropdownMenuTrigger className="flex h-9 items-center gap-2 rounded-xl px-1.5 text-left transition hover:bg-slate-100">
              <span className="grid size-8 place-items-center rounded-full bg-amber-500 text-xs font-bold text-white shadow-xs">
                {userInitial}
              </span>
              <span className="hidden leading-tight md:block">
                <span className="block max-w-[110px] truncate text-xs font-semibold text-slate-800">
                  {name || "NEXACOR"}
                </span>
                <span className="block text-[10px] text-slate-500">{roleLabel}</span>
              </span>
              <ChevronDown className="hidden size-3.5 text-slate-400 md:block" />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="min-w-52">
              <DropdownMenuGroup>
                <DropdownMenuLabel>
                  <span className="block font-semibold text-slate-900">{name || "Mi cuenta"}</span>
                  {email && <span className="block text-xs font-normal text-slate-500">{email}</span>}
                </DropdownMenuLabel>
                <DropdownMenuSeparator />
                {may("/configuracion") && (
                  <DropdownMenuItem onClick={() => router.push("/configuracion")}>
                    <Settings className="mr-2 size-4" />
                    Configuración
                  </DropdownMenuItem>
                )}
                <DropdownMenuItem
                  className="text-rose-600"
                  onClick={() => {
                    void signOut().then(() => router.replace("/login"));
                  }}
                >
                  <LogOut className="mr-2 size-4" />
                  Cerrar sesión
                </DropdownMenuItem>
              </DropdownMenuGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </header>

      <Dialog open={searchOpen} onOpenChange={setSearchOpen}>
        <DialogContent className="max-w-lg overflow-hidden p-0">
          <DialogHeader className="sr-only">
            <DialogTitle>Buscar en NEXACOR</DialogTitle>
            <DialogDescription>Ir rápido a cualquier pantalla del sistema</DialogDescription>
          </DialogHeader>
          <div className="flex items-center gap-2 border-b border-slate-200 px-4 py-3">
            <Search className="size-4 text-slate-400" />
            <input
              autoFocus
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder="Escribe qué buscas (ventas, mesas, domicilios, inventario...)"
              className="w-full bg-transparent text-sm text-slate-900 outline-none placeholder:text-slate-400"
            />
          </div>
          <div className="max-h-72 overflow-y-auto p-2">
            {searchMatches.length === 0 ? (
              <p className="px-3 py-6 text-center text-sm text-slate-500">
                No se encontraron accesos para &ldquo;{searchQuery}&rdquo;.
              </p>
            ) : (
              searchMatches.map((r) => (
                <button
                  key={r.href}
                  type="button"
                  onClick={() => {
                    setSearchOpen(false);
                    setSearchQuery("");
                    router.push(r.href);
                  }}
                  className="flex w-full items-center justify-between rounded-lg px-3 py-2 text-left text-sm text-slate-700 hover:bg-indigo-50 hover:text-indigo-700"
                >
                  <span>{r.label}</span>
                  <ArrowRight className="size-3.5 opacity-60" />
                </button>
              ))
            )}
          </div>
        </DialogContent>
      </Dialog>

      <Dialog open={helpOpen} onOpenChange={setHelpOpen}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>Atajos rápidos de NEXACOR</DialogTitle>
            <DialogDescription>Tips para moverte más rápido en operación diaria.</DialogDescription>
          </DialogHeader>
          <ul className="space-y-2 text-sm text-slate-700">
            <li className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2">
              <span>Buscador global</span>
              <kbd className="rounded border border-slate-200 bg-white px-2 py-0.5 text-xs font-medium">
                Ctrl + K
              </kbd>
            </li>
            <li className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2">
              <span>Nueva venta rápida</span>
              <Link
                href="/pos"
                onClick={() => setHelpOpen(false)}
                className="text-xs font-semibold text-indigo-600"
              >
                Ir al POS →
              </Link>
            </li>
            <li className="flex items-center justify-between rounded-lg bg-slate-50 px-3 py-2">
              <span>Tablero de domicilios</span>
              <Link
                href="/domicilios"
                onClick={() => setHelpOpen(false)}
                className="text-xs font-semibold text-indigo-600"
              >
                Abrir tablero →
              </Link>
            </li>
          </ul>
        </DialogContent>
      </Dialog>
    </>
  );
}
