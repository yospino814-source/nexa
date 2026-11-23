"use client";

import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { LayoutGrid, LogOut } from "lucide-react";

import { BrandMark } from "@/components/nexa/brand";
import { api } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { canOpen } from "@/lib/route-permissions";
import { homeFor, initials, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";
import { type NavItem, navItems } from "@/lib/nav-items";

type BranchWithFeatures = {
  features?: {
    uses_credit?: boolean;
    [key: string]: unknown;
  };
};

function NavLink({ item, active }: { item: NavItem; active: boolean }) {
  const Icon = item.icon;
  return (
    <Link
      href={item.href}
      title={item.title}
      aria-current={active ? "page" : undefined}
      className={cn(
        "relative flex h-[60px] w-[72px] flex-col items-center justify-center gap-1.5 rounded-xl font-medium transition-[transform,background-color,color] duration-150 active:scale-95",
        active ? "bg-white/8 text-white" : "text-slate-400 hover:bg-white/6 hover:text-white",
      )}
    >
      {active && (
        <span
          aria-hidden
          className="absolute top-3.5 bottom-3.5 -left-1.5 w-1 rounded bg-linear-to-b from-grad-pink to-grad-violet"
        />
      )}
      <Icon className="size-[22px]" strokeWidth={1.75} aria-hidden />
      <span className="text-[11px] leading-none">{item.label}</span>
    </Link>
  );
}

/** Menú lateral de administración: 84 px, carbón, ícono de 22 px con su nombre. */
export function Sidebar() {
  const pathname = usePathname();
  const router = useRouter();
  const { branches, branchId, can, signOut, name } = useSession();
  const currentBranch = branches.find((b) => b.id === branchId) ?? branches[0];
  const role = currentBranch?.role ?? null;

  const currentBranchId = currentBranch?.id;
  const { data: branchSettings } = useApi(
    () => (currentBranchId ? api.settings.get(currentBranchId) : Promise.resolve(null)),
    `sidebar-settings-${currentBranchId}`,
  );
  const usesCredit = Boolean(
    (currentBranch as BranchWithFeatures | undefined)?.features?.uses_credit ??
    (branchSettings as BranchWithFeatures | null)?.features?.uses_credit
  );

  const isActive = (item: NavItem) =>
    (item.match ?? [item.href]).some((prefix) => pathname === prefix || pathname.startsWith(`${prefix}/`));

  const visibleNavItems =
    role === null
      ? []
      : navItems
          .filter((item) => (item.href === "/cartera" ? usesCredit : true))
          .filter((item) => canOpen(item.href, can, { usesCredit }));
  const showModules = process.env.NODE_ENV !== "production";

  return (
    <aside className="sticky top-0 hidden h-screen w-[84px] shrink-0 flex-col items-center gap-[18px] overflow-y-auto bg-carbon py-4 md:flex">
      <Link href={homeFor(role)} aria-label="Inicio" className="shrink-0">
        <BrandMark size={40} />
      </Link>
      <nav aria-label="Menú principal" className="flex flex-col gap-1">
        {visibleNavItems.map((item) => (
          <NavLink key={item.href} item={item} active={isActive(item)} />
        ))}
        {showModules && (
          <NavLink
            item={{ href: "/modulos", label: "Mapa", title: "Mapa de pantallas", icon: LayoutGrid }}
            active={pathname === "/modulos"}
          />
        )}
      </nav>
      <div className="mt-auto flex flex-col items-center gap-2.5">
        <span
          title={name ?? undefined}
          className="flex size-10 items-center justify-center rounded-full border-2 border-carbon-soft bg-indigo-600 text-[13px] font-semibold text-white"
        >
          {initials(name)}
        </span>
        <button
          type="button"
          onClick={async () => {
            await signOut();
            router.replace("/login");
          }}
          className="flex flex-col items-center gap-1 rounded-[10px] px-2 py-1.5 text-[11px] font-medium text-slate-400 transition-colors hover:bg-white/6 hover:text-white"
        >
          <LogOut className="size-5" strokeWidth={1.75} aria-hidden />
          Salir
        </button>
      </div>
    </aside>
  );
}
