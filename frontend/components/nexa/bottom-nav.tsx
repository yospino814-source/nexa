"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { LogOut, Menu } from "lucide-react";

import { BranchSwitcher } from "@/components/auth/user-menu";
import { type NavItem, navItems } from "@/lib/nav-items";
import { canOpen } from "@/lib/route-permissions";
import { useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

export function BottomNav() {
  const pathname = usePathname();
  const router = useRouter();
  const { branches, branchId, can, signOut, name } = useSession();
  const [open, setOpen] = useState(false);

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setOpen(false);
  }, [pathname]);

  const currentBranch = branches.find((b) => b.id === branchId) ?? branches[0];
  const role = currentBranch?.role ?? null;

  const visible = role === null ? [] : navItems.filter((item) => canOpen(item.href, can));
  const barItems = visible.slice(0, 4);
  const extraItems = visible.slice(4);

  const isActive = (item: NavItem) =>
    (item.match ?? [item.href]).some(
      (prefix) => pathname === prefix || pathname.startsWith(`${prefix}/`),
    );

  return (
    <nav aria-label="Menú móvil" className="md:hidden">
      {/* Fondo tocable */}
      {open && (
        <div
          onClick={() => setOpen(false)}
          className="fixed inset-0 z-20 bg-slate-900/30"
          aria-hidden
        />
      )}

      {/* Panel Más */}
      {open && (
        <div className="fixed inset-x-0 bottom-16 z-30 max-h-[70vh] overflow-y-auto rounded-t-2xl border-t border-slate-200 bg-white p-4 shadow-lg flex flex-col gap-3">
          {extraItems.length > 0 && (
            <div className="flex flex-col gap-1">
              {extraItems.map((item) => {
                const Icon = item.icon;
                const active = isActive(item);
                return (
                  <Link
                    key={item.href}
                    href={item.href}
                    aria-current={active ? "page" : undefined}
                    className={cn(
                      "flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-colors",
                      active
                        ? "bg-brand-soft text-brand font-semibold"
                        : "text-slate-700 hover:bg-slate-50",
                    )}
                  >
                    <Icon className="size-5" />
                    <span>{item.label}</span>
                  </Link>
                );
              })}
            </div>
          )}

          <div className="pt-2 border-t border-slate-100 flex flex-col gap-3">
            <BranchSwitcher />
            {name && <div className="text-sm font-semibold text-slate-700 px-1">{name}</div>}
            <button
              type="button"
              onClick={async () => {
                await signOut();
                router.replace("/login");
              }}
              className="flex items-center gap-2 rounded-xl px-3 py-2 text-sm font-medium text-red-600 hover:bg-red-50 transition-colors w-full"
            >
              <LogOut className="size-4" />
              Salir
            </button>
          </div>
        </div>
      )}

      {/* Barra fija inferior */}
      <div className="fixed inset-x-0 bottom-0 z-30 flex h-16 border-t border-slate-200 bg-white items-center">
        {barItems.map((item) => {
          const Icon = item.icon;
          const active = isActive(item);
          return (
            <Link
              key={item.href}
              href={item.href}
              aria-current={active ? "page" : undefined}
              className={cn(
                "flex flex-1 flex-col items-center justify-center gap-1 py-1 transition-colors",
                active ? "text-brand" : "text-slate-500",
              )}
            >
              <Icon className="size-5" />
              <span className="text-[10px] leading-none">{item.label}</span>
            </Link>
          );
        })}

        <button
          type="button"
          aria-expanded={open}
          aria-label="Más opciones"
          onClick={() => setOpen((prev) => !prev)}
          className={cn(
            "flex flex-1 flex-col items-center justify-center gap-1 py-1 transition-colors",
            open ? "text-brand" : "text-slate-500",
          )}
        >
          <Menu className="size-5" />
          <span className="text-[10px] leading-none">Más</span>
        </button>
      </div>
    </nav>
  );
}
