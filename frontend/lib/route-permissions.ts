// Tabla de permisos requeridos por prefijo de ruta.
// Gana el prefijo mas largo y el usuario necesita al menos uno de sus permisos.

import { useSession } from "@/lib/stores/session";

export type RouteContext = {
  usesCredit?: boolean;
  usesWarehouses?: boolean;
};

type RoutePermissionRule = {
  prefix: string;
  permissions: string[];
  extraCondition?: (ctx: RouteContext) => boolean;
};

const ROUTE_PERMISSIONS: RoutePermissionRule[] = [
  { prefix: "/panel", permissions: ["reports:read"] },
  { prefix: "/nexi", permissions: ["nexi:use", "reports:read"] },
  { prefix: "/ventas", permissions: ["reports:read"] },
  { prefix: "/pos", permissions: ["pos:sell"] },
  { prefix: "/cuentas", permissions: ["pos:order"] },
  { prefix: "/domicilios", permissions: ["delivery:read", "delivery:dispatch", "pos:sell"] },
  { prefix: "/domicilios/repartidor", permissions: ["delivery:courier", "delivery:dispatch", "pos:sell"] },
  { prefix: "/domicilios/flota", permissions: ["delivery:read", "delivery:cash", "delivery:manage"] },
  { prefix: "/domicilios/zonas", permissions: ["delivery:manage", "delivery:read", "settings:write"] },
  { prefix: "/pedidos", permissions: ["pos:sell"] },
  { prefix: "/conteo", permissions: ["inventory:adjust"] },
  { prefix: "/caja", permissions: ["cash:movement"] },
  { prefix: "/inventario", permissions: ["inventory:adjust"] },
  { prefix: "/inventario/vencimientos", permissions: ["inventory:read"] },
  { prefix: "/compras", permissions: ["purchases:create", "purchases:approve", "purchases:receive"] },
  { prefix: "/compras/proveedores", permissions: ["purchases:create"] },
  { prefix: "/compras/factura", permissions: ["purchases:receive"] },
  { prefix: "/compras/por-pagar", permissions: ["purchases:pay"] },
  { prefix: "/ordenes", permissions: ["cash:history"] },
  { prefix: "/ordenes/devoluciones", permissions: ["pos:refund"] },
  { prefix: "/gastos", permissions: ["expenses:create", "expenses:approve"] },
  { prefix: "/clientes", permissions: ["customers:read"] },
  {
    prefix: "/cartera",
    permissions: ["customers:read"],
    extraCondition: (ctx) => ctx.usesCredit === true,
  },
  {
    prefix: "/marketing",
    permissions: ["promotions:propose", "promotions:approve", "settings:write"],
  },
  {
    prefix: "/configuracion/bodegas",
    permissions: ["settings:write"],
    extraCondition: (ctx) => ctx.usesWarehouses === true,
  },
  { prefix: "/configuracion", permissions: ["settings:write"] },
  { prefix: "/configuracion/usuarios", permissions: ["users:manage"] },
  { prefix: "/configuracion/auditoria", permissions: ["reports:read"] },
];

type SessionStateWithFeatures = {
  features?: {
    uses_credit?: boolean;
    uses_warehouses?: boolean;
    [key: string]: unknown;
  };
  branches?: Array<{
    id: string;
    features?: {
      uses_credit?: boolean;
      uses_warehouses?: boolean;
      [key: string]: unknown;
    };
  }>;
  branchId?: string | null;
};

function resolveUsesCreditFromSession(): boolean {
  try {
    const state = useSession.getState() as unknown as SessionStateWithFeatures;
    if (state?.features && typeof state.features.uses_credit === "boolean") {
      return state.features.uses_credit;
    }
    const currentBranch = state?.branches?.find((b) => b.id === state.branchId);
    if (currentBranch?.features && typeof currentBranch.features.uses_credit === "boolean") {
      return currentBranch.features.uses_credit;
    }
    if (typeof window !== "undefined") {
      const branchId = state?.branchId || localStorage.getItem("nexa.branch");
      if (branchId) {
        const stored = localStorage.getItem(`nexa.features.${branchId}`);
        if (stored) {
          const parsed = JSON.parse(stored);
          if (typeof parsed.uses_credit === "boolean") return parsed.uses_credit;
        }
      }
    }
  } catch {
    // fallback
  }
  return false;
}

function resolveUsesWarehousesFromSession(): boolean {
  try {
    const state = useSession.getState() as unknown as SessionStateWithFeatures;
    if (state?.features && typeof state.features.uses_warehouses === "boolean") {
      return state.features.uses_warehouses;
    }
    const currentBranch = state?.branches?.find((b) => b.id === state.branchId);
    if (currentBranch?.features && typeof currentBranch.features.uses_warehouses === "boolean") {
      return currentBranch.features.uses_warehouses;
    }
    if (typeof window !== "undefined") {
      const branchId = state?.branchId || localStorage.getItem("nexa.branch");
      if (branchId) {
        const stored = localStorage.getItem(`nexa.features.${branchId}`);
        if (stored) {
          const parsed = JSON.parse(stored);
          if (typeof parsed.uses_warehouses === "boolean") return parsed.uses_warehouses;
        }
      }
    }
  } catch {
    // fallback
  }
  return true;
}

export function canOpen(
  pathname: string,
  can: (code: string) => boolean,
  context?: RouteContext | boolean,
): boolean {
  const clean = pathname.length > 1 && pathname.endsWith("/") ? pathname.slice(0, -1) : pathname;
  const match = ROUTE_PERMISSIONS.filter(
    (rule) => clean === rule.prefix || clean.startsWith(`${rule.prefix}/`),
  ).sort((a, b) => b.prefix.length - a.prefix.length)[0];

  if (!match) return true;

  if (match.extraCondition) {
    const resolvedContext: RouteContext =
      typeof context === "boolean"
        ? { usesCredit: context, usesWarehouses: resolveUsesWarehousesFromSession() }
        : {
            usesCredit: context?.usesCredit ?? resolveUsesCreditFromSession(),
            usesWarehouses: context?.usesWarehouses ?? resolveUsesWarehousesFromSession(),
            ...context,
          };

    if (!match.extraCondition(resolvedContext)) {
      return false;
    }
  }

  return match.permissions.some((code) => can(code));
}
