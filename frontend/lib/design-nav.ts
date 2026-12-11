// Menú lateral del diseño definitivo (nexa/diseno-final/index.html).
//
// Los grupos, nombres e íconos salen del prototipo «NEXA · POS multinegocio».
// Solo se listan las opciones que ya tienen pantalla real: las que el diseño
// trae y todavía no existen se agregan acá cuando se construyan.

import type { BusinessType } from "@/lib/api";

export type NavIconKey =
  | "home"
  | "pos"
  | "room"
  | "list"
  | "truck"
  | "box"
  | "cart"
  | "wallet"
  | "globe"
  | "chart"
  | "file"
  | "gear"
  | "users";

export type NavLeaf = { href: string; label: string; match?: string[]; newTab?: boolean };

export type NavEntry = {
  id: string;
  label: string;
  icon: NavIconKey;
  /** Ruta directa (opción sin hijos). */
  href?: string;
  match?: string[];
  children?: NavLeaf[];
};

export type NavSection = { section: string; items: NavEntry[] };

export const BUSINESS_LABEL: Record<BusinessType, string> = {
  TIENDA: "Tienda",
  LICORERA: "Licorería",
  BODEGA: "Mercado",
  RESTAURANTE: "Restaurante",
  OTRO: "Negocio",
};

type NavContext = { businessType: BusinessType; usesTables: boolean; showStorefrontPreview?: boolean };

export function designNav({ businessType, usesTables, showStorefrontPreview = false }: NavContext): NavSection[] {
  const food = businessType === "RESTAURANTE";
  // Mesas, QR y reservas existen solo si el negocio atiende en mesas.
  const tables = usesTables;

  return [
    {
      section: "OPERACIÓN",
      items: [
        { id: "home", label: "Inicio", icon: "home", href: "/panel" },
        {
          id: "pos",
          label: "Punto de venta",
          icon: "pos",
          children: [
            { href: "/pos", label: food ? "Punto de venta" : "Vender" },
            { href: "/ordenes", label: "Cobros y facturación", match: ["/ordenes"] },
          ],
        },
        ...(tables
          ? [
              {
                id: "room",
                label: food ? "Salón y mesas" : "Salón y atención",
                icon: "room" as const,
                children: [
                  { href: "/salon", label: "Mesas del salón" },
                  { href: "/cuentas", label: "Cuentas abiertas" },
                ],
              },
            ]
          : []),
        // Todos los pedidos y entregas (tablero de despacho, repartidor, flota, zonas y WhatsApp).
        {
          id: "delivery",
          label: "Domicilios y recogidas",
          icon: "truck",
          children: [
            { href: "/domicilios", label: "Tablero de despacho" },
            { href: "/domicilios/repartidor", label: "Vista repartidor" },
            { href: "/domicilios/flota", label: "Domiciliarios y recaudos" },
            { href: "/domicilios/zonas", label: "Zonas y tarifas" },
            { href: "/pedidos", label: "Pedidos por WhatsApp" },
          ],
        },
        {
          id: "inventory",
          label: "Inventario",
          icon: "box",
          children: [
            {
              href: "/inventario",
              label: food ? "Platos y menú" : "Productos y códigos",
              match: ["/inventario/producto"],
            },
            { href: "/inventario/vencimientos", label: "Lotes y vencimientos" },
            { href: "/inventario/movimientos", label: "Movimientos" },
            { href: "/inventario/ajustes", label: "Pérdidas y sobrantes" },
            { href: "/conteo", label: "Conteo físico" },
            { href: "/inventario/modificadores", label: "Modificadores" },
            { href: "/configuracion/tarifas", label: "Tarifas y presentaciones" },
            { href: "/inventario/etiquetas", label: "Etiquetas" },
            { href: "/inventario/importar", label: "Importar productos" },
            { href: "/configuracion/bodegas", label: "Bodegas" },
          ],
        },
        {
          id: "purchases",
          label: "Compras",
          icon: "cart",
          children: [
            { href: "/compras", label: "Compras y recepción" },
            { href: "/compras/proveedores", label: "Proveedores" },
            { href: "/compras/por-pagar", label: "Cuentas por pagar" },
          ],
        },
      ],
    },
    {
      section: "ADMINISTRACIÓN",
      items: [
        {
          id: "cash",
          label: "Caja y personal",
          icon: "wallet",
          children: [
            { href: "/caja", label: "Caja en tiempo real" },
            { href: "/gastos", label: "Gastos" },
            { href: "/configuracion/cajas", label: "Cajas" },
            { href: "/configuracion/usuarios", label: "Empleados y permisos" },
          ],
        },
        {
          id: "customers",
          label: "Clientes",
          icon: "users",
          children: [
            { href: "/clientes", label: "Clientes" },
            { href: "/cartera", label: "Cartera (fiado)" },
          ],
        },
        {
          id: "web",
          label: "Página web y promociones",
          icon: "globe",
          children: [
            ...(showStorefrontPreview
              ? [{ href: "/vista-tiendas", label: "Vista previa de la página", newTab: true }]
              : []),
            { href: "/marketing/promociones", label: "Promociones" },
            { href: "/marketing/cupones", label: "Cupones" },
            { href: "/configuracion/whatsapp", label: "QR de WhatsApp" },
          ],
        },
        {
          id: "reports",
          label: "Reportes y auditoría",
          icon: "chart",
          children: [
            { href: "/ventas", label: "Reportes", match: ["/ventas"] },
            { href: "/ventas/indicadores", label: "Indicadores del negocio" },
            { href: "/ordenes/devoluciones", label: "Devoluciones" },
            { href: "/configuracion/auditoria", label: "Auditoría" },
          ],
        },
        {
          id: "nexi",
          label: "Asistente NEXI",
          icon: "chart",
          href: "/nexi",
        },
        {
          id: "tax",
          label: "Control tributario",
          icon: "file",
          children: [{ href: "/configuracion/facturacion", label: "Configuración fiscal" }],
        },
        {
          id: "settings",
          label: "Configuración",
          icon: "gear",
          children: [{ href: "/configuracion/negocio", label: "Mi negocio" }],
        },
      ],
    },
  ];
}

/** ¿La ruta actual corresponde a esta opción? Gana el prefijo más largo (ver `activeHref`). */
function prefixes(leaf: { href?: string; match?: string[] }): string[] {
  return [...(leaf.href ? [leaf.href] : []), ...(leaf.match ?? [])];
}

/** Ruta del menú que debe marcarse activa para `pathname` (la de prefijo más largo). */
export function activeHref(nav: NavSection[], pathname: string): string | null {
  let best: { href: string; len: number } | null = null;
  const consider = (href: string, leaf: { href?: string; match?: string[] }) => {
    for (const p of prefixes(leaf)) {
      if ((pathname === p || pathname.startsWith(`${p}/`)) && (!best || p.length > best.len)) {
        best = { href, len: p.length };
      }
    }
  };
  for (const s of nav)
    for (const item of s.items) {
      if (item.href) consider(item.href, item);
      for (const c of item.children ?? []) consider(c.href, c);
    }
  return (best as { href: string } | null)?.href ?? null;
}

/** Sección y grupo de la ruta activa, para la miga de pan del encabezado. */
export function crumbFor(nav: NavSection[], href: string | null): { section: string; group: string } | null {
  if (!href) return null;
  for (const s of nav)
    for (const item of s.items)
      if (item.href === href || item.children?.some((c) => c.href === href))
        return { section: s.section.charAt(0) + s.section.slice(1).toLowerCase(), group: item.label };
  return null;
}
