"use client";

import { useEffect, useMemo, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { Nexi } from "./nexi";
import { Check, ChevronDown, PanelLeftClose, PanelLeftOpen, Menu, UserRound, ShoppingCart } from "lucide-react";

import { BrandMark } from "@/components/nexa/brand";
import { NexiFloat } from "@/components/nexa/nexi-float";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { activeHref, BUSINESS_LABEL, designNav, type NavIconKey, type NavSection } from "@/lib/design-nav";
import { canOpen } from "@/lib/route-permissions";
import { AUTH_ENABLED } from "@/lib/auth/config";
import { homeFor, ROLE_LABELS, useSession } from "@/lib/stores/session";
import { api, USE_MOCKS, type BusinessType } from "@/lib/api";
import { DEMO_BUSINESS_KEY } from "@/lib/api/mock-platform";

/** Trazos de los íconos del menú, copiados del diseño. */
const PATHS: Record<NavIconKey, React.ReactNode> = {
  home: (
    <>
      <path d="m3 10 9-7 9 7v10H3z" />
      <path d="M9 20v-7h6v7" />
    </>
  ),
  pos: (
    <>
      <rect x="3" y="4" width="18" height="12" rx="2" />
      <path d="M8 20h8m-4-4v4" />
    </>
  ),
  room: <path d="M3 7h18v8H3zM5 15v5m14-5v5" />,
  list: (
    <>
      <rect x="5" y="4" width="14" height="17" rx="2" />
      <path d="M9 4V2h6v2M9 10h6m-6 4h6m-6 4h6" />
    </>
  ),
  truck: (
    <>
      <path d="M3 5h12v12H3zm12 5h4l3 4v3h-7" />
      <circle cx="7" cy="18" r="2" />
      <circle cx="18" cy="18" r="2" />
    </>
  ),
  box: <path d="m12 3 9 5v9l-9 5-9-5V8zM3 8l9 5 9-5m-9 5v9" />,
  cart: (
    <>
      <path d="M2 3h3l3 12h11l3-9H6" />
      <circle cx="9" cy="20" r="1.5" />
      <circle cx="18" cy="20" r="1.5" />
    </>
  ),
  wallet: (
    <>
      <rect x="3" y="5" width="18" height="15" rx="2" />
      <path d="M3 10h18m-5 5h3" />
    </>
  ),
  globe: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18M12 3c5 5 5 13 0 18-5-5-5-13 0-18" />
    </>
  ),
  chart: <path d="M4 3v17h17M8 16v-4m5 4V6m5 10V9" />,
  file: <path d="M5 3h10l4 4v14H5zM14 3v5h5M8 13h8m-8 4h8" />,
  users: (
    <>
      <circle cx="9" cy="8" r="3.5" />
      <path d="M2.5 20a6.5 6.5 0 0 1 13 0M16 4.5a3.5 3.5 0 0 1 0 7m2.5 8.5H21a5 5 0 0 0-3.5-4.8" />
    </>
  ),
  gear: (
    <>
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v3m0 14v3M2 12h3m14 0h3M5 5l2 2m10 10 2 2M5 19l2-2M17 7l2-2" />
    </>
  ),
};

function NavIcon({ name }: { name: NavIconKey }) {
  return (
    <svg className="navico" viewBox="0 0 24 24" aria-hidden="true">
      {PATHS[name]}
    </svg>
  );
}

/** Menú que ve este usuario: solo opciones con permiso, sin grupos vacíos. */
export function useDesignNav(): { nav: NavSection[]; active: string | null } {
  const pathname = usePathname();
  const { can, businessType, usesTables, features, branches, branchId } = useSession();
  const courier = ["REPARTIDOR","DOMICILIARIO"].includes((branches.find((b) => b.id === branchId) ?? branches[0])?.role ?? "");
  const nav = useMemo(() => {
    const ctx = { usesCredit: features.uses_credit, usesWarehouses: features.uses_warehouses };
    return designNav({ businessType, usesTables, showStorefrontPreview: USE_MOCKS })
      .map((s) => ({
        ...s,
        items: s.items
          .map((i) => courier && i.id === "delivery"
            ? { ...i, children: [{ href: "/domicilios/repartidor", label: "Mis entregas" }] }
            : i)
          .map((i) => (i.children ? { ...i, children: i.children.filter((c) => canOpen(c.href, can, ctx)) } : i))
          .filter((i) => (i.children ? i.children.length > 0 : canOpen(i.href!, can, ctx))),
      }))
      .filter((s) => s.items.length > 0);
  }, [can, businessType, usesTables, features, courier]);
  return { nav, active: activeHref(nav, pathname) };
}

function BranchBox() {
  const { branches, branchId, selectBranch } = useSession();
  const current = branches.find((b) => b.id === branchId) ?? branches[0];
  const content = (
    <>
      ▣ &nbsp; {current?.name ?? "Sede"}
      <small>● Abierta</small>
    </>
  );
  if (branches.length <= 1) return <div className="branchbox">{content}</div>;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className="branchbox" aria-label="Cambiar de sede">
        {content}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" className="min-w-56">
        <DropdownMenuGroup>
          <DropdownMenuLabel>Cambiar de sede</DropdownMenuLabel>
          {branches.map((b) => (
            <DropdownMenuItem key={b.id} onClick={() => selectBranch(b.id)}>
              <span className="flex-1">{b.name}</span>
              <span className="text-xs text-slate-400">{ROLE_LABELS[b.role] ?? b.role}</span>
              {b.id === current?.id && <Check className="size-4 text-brand" />}
            </DropdownMenuItem>
          ))}
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

function AccountLink() {
  const router = useRouter();
  const { name, email, branches, branchId, signOut } = useSession();
  const role = (branches.find((b) => b.id === branchId) ?? branches[0])?.role;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger className="profilelink" aria-label="Mi cuenta" title="Mi cuenta">
        <UserRound size={18} /><span>Mi cuenta · {role ? (ROLE_LABELS[role] ?? role) : ""}</span>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start" side="top" className="min-w-56">
        <DropdownMenuGroup>
          <DropdownMenuLabel>
            <span className="block font-semibold text-slate-900">{name}</span>
            {email && <span className="block text-xs font-normal text-slate-500">{email}</span>}
          </DropdownMenuLabel>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          disabled={!AUTH_ENABLED}
          onClick={async () => {
            await signOut();
            router.replace("/login");
          }}
        >
          {AUTH_ENABLED ? "Cerrar sesión" : "Cerrar sesión (modo demo)"}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}

/** Tipos de negocio que se pueden probar en el demo (selector del prototipo). */
const DEMO_BUSINESSES: { value: BusinessType; label: string }[] = [
  { value: "TIENDA", label: "Tienda" },
  { value: "LICORERA", label: "Licorería" },
  { value: "BODEGA", label: "Mercado" },
  { value: "RESTAURANTE", label: "Restaurante" },
];

/**
 * Solo en modo demo: cambia el tipo de negocio de la sede (como el selector
 * «Negocio de demostración» del prototipo) para ver el menú y las pantallas
 * de cada negocio. Guarda en los ajustes mock y recarga las funciones.
 */
function DemoBusinessPick() {
  const { branchId, businessType, loadFeatures } = useSession();
  const [busy, setBusy] = useState(false);
  if (!USE_MOCKS || !branchId) return null;

  async function change(value: BusinessType) {
    if (!branchId) return;
    setBusy(true);
    try {
      const demo = {
        business_type: value,
        uses_tables: value === "RESTAURANTE",
        uses_alcohol: value === "LICORERA" || value === "RESTAURANTE",
      };
      localStorage.setItem(DEMO_BUSINESS_KEY, JSON.stringify(demo));
      const current = await api.settings.get(branchId);
      await api.settings.update(branchId, { ...current, features: { ...current.features, ...demo } });
      await loadFeatures();
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="bizselect">
      <label htmlFor="businessPick">Negocio de demostración</label>
      <select
        id="businessPick"
        value={businessType}
        disabled={busy}
        onChange={(e) => void change(e.target.value as BusinessType)}
      >
        {DEMO_BUSINESSES.map((b) => (
          <option key={b.value} value={b.value}>
            {b.label}
          </option>
        ))}
        {!DEMO_BUSINESSES.some((b) => b.value === businessType) && (
          <option value={businessType}>{BUSINESS_LABEL[businessType]}</option>
        )}
      </select>
    </div>
  );
}

/** Armazón del panel: menú lateral de 220 px (cajón en celular) + área de trabajo. */
export function DesignShell({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();
  const { branches, branchId, businessType } = useSession();
  const role = (branches.find((b) => b.id === branchId) ?? branches[0])?.role ?? null;
  const { nav, active } = useDesignNav();
  const [open, setOpen] = useState(false);
  const [compact, setCompact] = useState(false);
  useEffect(() => {
    try {
      // eslint-disable-next-line react-hooks/set-state-in-effect
      setCompact(localStorage.getItem("nexacor.sidebar") === "compact");
    } catch { /* Almacenamiento bloqueado. */ }
  }, []);
  function resizeMenu(value: boolean) {
    setCompact(value);
    try { localStorage.setItem("nexacor.sidebar", value ? "compact" : "full"); } catch { /* Solo esta sesión. */ }
  }
  // Grupos abiertos a mano; el del menú activo siempre se muestra abierto.
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const activeGroup = nav.flatMap((s) => s.items).find((i) => i.children?.some((c) => c.href === active))?.id;
  const label = BUSINESS_LABEL[businessType];

  useEffect(() => {
    // Al navegar se cierra el cajón del celular y queda abierto solo el grupo activo.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setOpen(false);
    setExpanded(new Set());
  }, [pathname]);

  const isOpen = (id: string) => expanded.has(id) !== (id === activeGroup);
  const toggle = (id: string) =>
    setExpanded((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  return (
    <div id="appShell" data-compact={compact}>
      <aside id="side" className={open ? "open" : undefined}>
        <div className="brandline">
          <Link href={homeFor(role)} aria-label="Inicio">
            <BrandMark size={38} />
          </Link>
          <div>
            <b>NEXACOR</b>
            <small>{label}</small>
          </div>
          <button type="button" className="side-resize" onClick={() => resizeMenu(!compact)}
            aria-label={compact ? "Expandir menú" : "Contraer menú"} aria-expanded={!compact}>
            {compact ? <PanelLeftOpen size={18} /> : <PanelLeftClose size={18} />}
          </button>
          <button id="drawerClose" type="button" aria-label="Cerrar menú" onClick={() => setOpen(false)}>
            ×
          </button>
        </div>
        <DemoBusinessPick />
        <BranchBox />
        <nav id="nav" aria-label="Navegación principal">
          {nav.map((s) => (
            <div key={s.section}>
              <div className="navgroup">{s.section}</div>
              {s.items.filter((item) => !["nexi", "settings"].includes(item.id)).map((item) => {
                if (!item.children) {
                  const on = item.href === active;
                  return (
                    <Link
                      key={item.id}
                      href={item.href!}
                      title={item.label} aria-label={item.label}
                      className={`navparent${on ? " active" : ""}`}
                      aria-current={on ? "page" : undefined}
                    >
                      <NavIcon name={item.icon} />
                      <span>{item.label}</span>
                    </Link>
                  );
                }
                const expandedNow = isOpen(item.id);
                return (
                  <div key={item.id}>
                    <button
                      type="button"
                      title={item.label} aria-label={item.label}
                      className={`navparent${item.id === activeGroup ? " selected" : ""}`}
                      aria-expanded={expandedNow}
                      onClick={() => {
                        if (compact && window.matchMedia("(min-width: 901px)").matches) {
                          resizeMenu(false);
                          if (!expandedNow) toggle(item.id);
                        } else toggle(item.id);
                      }}
                    >
                      <NavIcon name={item.icon} />
                      <span>{item.label}</span>
                      <ChevronDown size={15} className="arrow" aria-hidden />
                    </button>
                    {expandedNow &&
                      item.children.map((c) => {
                        const on = c.href === active;
                        return (
                          <Link
                            key={c.href}
                            href={c.href}
                            target={c.newTab ? "_blank" : undefined}
                            rel={c.newTab ? "noopener noreferrer" : undefined}
                            className={`navchild${on ? " active" : ""}`}
                            aria-current={on ? "page" : undefined}
                          >
                            {c.href === "/pos" && <ShoppingCart size={16} aria-hidden />}{c.label}
                          </Link>
                        );
                      })}
                  </div>
                );
              })}
            </div>
          ))}
        </nav>
        <div className="sidebarfoot">
          {nav.flatMap((section) => section.items).filter(i => i.id === "nexi" || i.id === "settings").map(i => {
            const href = i.href ?? i.children?.[0]?.href;
            if (!href) return null;
            if (i.id === "nexi" && pathname !== "/nexi" && pathname !== "/pos") {
              return <NexiFloat key={branchId + pathname} />;
            }
            return <Link key={i.id} href={href} title={i.label} aria-label={i.label}
              className={`navparent${active === href ? " active" : ""}`} aria-current={active === href ? "page" : undefined}>
              {i.id === "nexi" ? <Nexi size={26} simple /> : <NavIcon name={i.icon} />}
              <span>{i.label}</span>
            </Link>;
          })}
          <AccountLink />
          {USE_MOCKS && <small>Modo demo · Datos ficticios</small>}
        </div>
      </aside>
      <div id="scrim" className={open ? "show" : undefined} onClick={() => setOpen(false)} />
      <div id="workspace">
        <div id="mobilebar">
          <button type="button" aria-label="Abrir menú" onClick={() => setOpen(true)}>
            <Menu size={20} />
          </button>
          <BrandMark size={29} />
          <b>{label}</b>
        </div>
        {children}
      </div>
    </div>
  );
}
