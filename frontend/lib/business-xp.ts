import {
  Boxes,
  Calculator,
  ClipboardList,
  CreditCard,
  Layers,
  MessageCircle,
  Package,
  ReceiptText,
  ShoppingBag,
  ShoppingCart,
  Store,
  Tags,
  UtensilsCrossed,
  Wallet,
  Warehouse,
  Wine,
  type LucideIcon,
} from "lucide-react";

import type { BusinessType } from "@/lib/api";

export type QuickLinkConfig = {
  href: string;
  title: string;
  caption: string;
  icon: LucideIcon;
};

export type BusinessXpProfile = {
  type: BusinessType;
  label: string;
  shortLabel: string;
  tagline: string;
  description: string;
  icon: LucideIcon;
  /** Clases de acento visual alineadas al gradiente del nuevo logo NEXA. */
  accent: {
    pillClass: string;
    gradientClass: string;
    borderClass: string;
    softBgClass: string;
    textClass: string;
    swatchHex: string;
  };
  hero: {
    badge: string;
    headline: string;
    subtitle: string;
  };
  /** Etiquetas personalizadas para rutas del Sidebar (si no se define, usa la base). */
  navOverrides: Record<string, { label?: string; title?: string }>;
  /** Etiquetas de la barra de operación (POS / Cuentas). */
  operation: {
    posLabel: string;
    accountsLabel: string;
    posHint: string;
    shortcutLink?: { href: string; label: string };
  };
  /** 6 accesos rápidos priorizados en el Panel para este tipo de negocio. */
  quickLinks: QuickLinkConfig[];
  /** Capacidades destacadas para Onboarding y selector de experiencia. */
  highlights: string[];
};

export const BUSINESS_XP: Record<BusinessType, BusinessXpProfile> = {
  TIENDA: {
    type: "TIENDA",
    label: "Tienda & Minimarket",
    shortLabel: "Tienda",
    tagline: "Mostrador ágil, fiados y rotación diaria",
    description: "Productos de uso diario, abarrotes y cobro rápido",
    icon: Store,
    accent: {
      pillClass: "bg-sky-50 text-sky-700 ring-sky-200",
      gradientClass: "from-grad-cyan to-indigo-600",
      borderClass: "border-sky-200",
      softBgClass: "bg-sky-50/70",
      textClass: "text-sky-700",
      swatchHex: "#0284C7",
    },
    hero: {
      badge: "XP Tienda · Mostrador Diario",
      headline: "Control de mostrador, fiados y reposición",
      subtitle: "Cobra en segundos, vigila el stock mínimo de abarrotes y sigue tus cuentas por cobrar.",
    },
    navOverrides: {
      "/pos": { label: "Mostrador", title: "POS mostrador rápido" },
      "/cartera": { label: "Fiados", title: "Cartera y fiados" },
    },
    operation: {
      posLabel: "Mostrador rápido",
      accountsLabel: "Cuentas",
      posHint: "Modo tienda: escaneo ágil, pesos/unidades y abonos a cartera.",
      shortcutLink: { href: "/cartera", label: "Ver fiados" },
    },
    quickLinks: [
      { href: "/pos", title: "Mostrador rápido", caption: "Cobrar ventas al instante", icon: Calculator },
      { href: "/cartera", title: "Fiados y cartera", caption: "Cobros pendientes", icon: Wallet },
      { href: "/inventario", title: "Góndola y stock", caption: "Alertas de reposición", icon: Warehouse },
      { href: "/ordenes", title: "Ventas del día", caption: "Historial y tickets", icon: ShoppingBag },
      { href: "/compras", title: "Proveedores", caption: "Reabastecer tienda", icon: ShoppingCart },
      { href: "/gastos", title: "Gastos menores", caption: "Salidas de caja", icon: CreditCard },
    ],
    highlights: [
      "Cobro rápido con lector de barras y teclado",
      "Control de fiados y abonos por cliente",
      "Alertas de stock bajo en productos de alta rotación",
    ],
  },

  LICORERA: {
    type: "LICORERA",
    label: "Licorera & Estanco",
    shortLabel: "Licorera",
    tagline: "Cava, cajas, turnos nocturnos y WhatsApp",
    description: "Licores, cervezas, combos y domicilios rápidos",
    icon: Wine,
    accent: {
      pillClass: "bg-violet-50 text-violet-700 ring-violet-200",
      gradientClass: "from-grad-violet to-grad-pink",
      borderClass: "border-violet-200",
      softBgClass: "bg-violet-50/70",
      textClass: "text-violet-700",
      swatchHex: "#6C3EF5",
    },
    hero: {
      badge: "XP Licorera · Barra & Domicilios",
      headline: "Gestión de cava, cajas y pedidos nocturnos",
      subtitle: "Controla presentaciones por unidad o paca, despacha pedidos de WhatsApp y cuadra turnos sin descuadres.",
    },
    navOverrides: {
      "/pos": { label: "Despacho", title: "POS despacho y barra" },
      "/pedidos": { label: "Domicilios", title: "Pedidos por WhatsApp" },
      "/inventario": { label: "Cava", title: "Cava, botellas y cajas" },
    },
    operation: {
      posLabel: "Despacho barra",
      accountsLabel: "Mesas / Cuentas",
      posHint: "Modo licorera: venta por unidad, sixpack o caja y cierre de turno.",
      shortcutLink: { href: "/pedidos", label: "Pedidos WhatsApp" },
    },
    quickLinks: [
      { href: "/pos", title: "Despacho POS", caption: "Unidad, sixpack y caja", icon: Calculator },
      { href: "/pedidos", title: "Domicilios WA", caption: "Pedidos entrantes", icon: MessageCircle },
      { href: "/inventario", title: "Control de cava", caption: "Botellas y existencias", icon: Wine },
      { href: "/configuracion/tarifas", title: "Tarifas y combos", caption: "Precios por volumen", icon: Tags },
      { href: "/ordenes", title: "Turnos y ventas", caption: "Resumen de jornada", icon: ShoppingBag },
      { href: "/compras", title: "Reposición", caption: "Pedidos a distribuidores", icon: ShoppingCart },
    ],
    highlights: [
      "Precios diferenciados por botella, sixpack o caja",
      "Integración directa con pedidos por WhatsApp",
      "Control estricto de turnos de caja nocturnos",
    ],
  },

  BODEGA: {
    type: "BODEGA",
    label: "Bodega & Mayorista",
    shortLabel: "Bodega",
    tagline: "Multi-bodega, tarifas por volumen y kardex",
    description: "Stock en varios lugares y ventas al por mayor",
    icon: Warehouse,
    accent: {
      pillClass: "bg-amber-50 text-amber-800 ring-amber-200",
      gradientClass: "from-grad-orange to-amber-500",
      borderClass: "border-amber-200",
      softBgClass: "bg-amber-50/70",
      textClass: "text-amber-800",
      swatchHex: "#D97706",
    },
    hero: {
      badge: "XP Bodega · Almacén & Mayoreo",
      headline: "Centro de inventario, traslados y compras",
      subtitle: "Supervisa existencias por bodega, aplica listas de precios mayoristas y optimiza tus órdenes de compra.",
    },
    navOverrides: {
      "/pos": { label: "Despacho", title: "Despacho mayorista" },
      "/inventario": { label: "Almacén", title: "Almacén, bodegas y kardex" },
      "/compras": { label: "Abasto", title: "Órdenes de compra y proveedores" },
    },
    operation: {
      posLabel: "Despacho mayorista",
      accountsLabel: "Pedidos en curso",
      posHint: "Modo bodega: selecciona tarifas por volumen y valida stock disponible.",
      shortcutLink: { href: "/configuracion/tarifas", label: "Listas de precios" },
    },
    quickLinks: [
      { href: "/inventario", title: "Almacén y kardex", caption: "Stock por bodega", icon: Warehouse },
      { href: "/compras", title: "Compras y abasto", caption: "Órdenes a proveedores", icon: ShoppingCart },
      { href: "/configuracion/tarifas", title: "Tarifas mayoristas", caption: "Listas por volumen", icon: Layers },
      { href: "/pos", title: "Despacho POS", caption: "Facturación rápida", icon: Calculator },
      { href: "/cartera", title: "Créditos clientes", caption: "Saldos por cobrar", icon: Wallet },
      { href: "/inventario/etiquetas", title: "Etiquetas y SKU", caption: "Códigos de barras", icon: Tags },
    ],
    highlights: [
      "Trazabilidad de movimientos y traslados entre bodegas",
      "Listas de precios mayoristas y por escala",
      "Sugerencias de compra y control de cuentas por pagar",
    ],
  },

  RESTAURANTE: {
    type: "RESTAURANTE",
    label: "Restaurante & Gastrobar",
    shortLabel: "Restaurante",
    tagline: "Mesas, comandas, modificadores y propinas",
    description: "Comida, bebidas, cuentas abiertas y cocina",
    icon: UtensilsCrossed,
    accent: {
      pillClass: "bg-rose-50 text-rose-700 ring-rose-200",
      gradientClass: "from-grad-pink to-grad-orange",
      borderClass: "border-rose-200",
      softBgClass: "bg-rose-50/70",
      textClass: "text-rose-700",
      swatchHex: "#E11D48",
    },
    hero: {
      badge: "XP Restaurante · Salón & Cocina",
      headline: "Servicio en mesas, comandas y propinas",
      subtitle: "Administra cuentas abiertas, personaliza platos con modificadores y controla tus insumos diarios.",
    },
    navOverrides: {
      "/pos": { label: "Comandas", title: "Caja y comandas" },
      "/inventario": { label: "Insumos", title: "Insumos y modificadores" },
      "/ordenes": { label: "Servicio", title: "Órdenes y ventas del servicio" },
    },
    operation: {
      posLabel: "Caja & Comandas",
      accountsLabel: "Mesas abiertas",
      posHint: "Modo restaurante: personaliza modificadores, propinas y pasa a mesas abiertas.",
      shortcutLink: { href: "/cuentas", label: "Ir a Mesas" },
    },
    quickLinks: [
      { href: "/cuentas", title: "Mesas abiertas", caption: "Cuentas en salón", icon: ReceiptText },
      { href: "/pos", title: "Caja y comandas", caption: "Cobro directo y llevar", icon: Calculator },
      { href: "/inventario/modificadores", title: "Modificadores", caption: "Extras y términos", icon: ClipboardList },
      { href: "/inventario", title: "Insumos", caption: "Stock de cocina", icon: Package },
      { href: "/ordenes", title: "Cierre de servicio", caption: "Ventas y propinas", icon: ShoppingBag },
      { href: "/gastos", title: "Gastos diarios", caption: "Compras de plaza", icon: CreditCard },
    ],
    highlights: [
      "Flujo ágil entre mesas abiertas y caja de cobro",
      "Modificadores de platos, adiciones y notas de cocina",
      "Soporte nativo para propinas y división de cuentas",
    ],
  },

  OTRO: {
    type: "OTRO",
    label: "Comercio General",
    shortLabel: "Comercio",
    tagline: "Operación flexible para cualquier negocio",
    description: "Catálogo versátil, ventas y control administrativo",
    icon: Boxes,
    accent: {
      pillClass: "bg-indigo-50 text-indigo-700 ring-indigo-200",
      gradientClass: "from-indigo-600 to-grad-violet",
      borderClass: "border-indigo-200",
      softBgClass: "bg-indigo-50/70",
      textClass: "text-indigo-700",
      swatchHex: "#3D4FE0",
    },
    hero: {
      badge: "XP Nexa · Comercio General",
      headline: "Todo tu negocio en un solo panel",
      subtitle: "Controla ventas, inventario, clientes y caja desde una interfaz limpia y adaptable.",
    },
    navOverrides: {},
    operation: {
      posLabel: "Mostrador",
      accountsLabel: "Cuentas",
      posHint: "Modo estándar: catálogo completo, descuentos y métodos de pago.",
    },
    quickLinks: [
      { href: "/pos", title: "POS mostrador", caption: "Cobrar ventas", icon: Calculator },
      { href: "/ordenes", title: "Órdenes", caption: "Historial de ventas", icon: ShoppingBag },
      { href: "/inventario", title: "Inventario", caption: "Existencias y alertas", icon: Warehouse },
      { href: "/clientes", title: "Clientes", caption: "Directorio y fidelidad", icon: Store },
      { href: "/compras", title: "Compras", caption: "Pedidos a proveedores", icon: ShoppingCart },
      { href: "/gastos", title: "Gastos", caption: "Salidas de caja", icon: CreditCard },
    ],
    highlights: [
      "POS completo adaptable a productos o servicios",
      "Reportes claros de ventas, márgenes y gastos",
      "Control de caja y múltiples medios de pago",
    ],
  },
};

export function getBusinessXp(type?: BusinessType | string | null): BusinessXpProfile {
  if (type && type in BUSINESS_XP) {
    return BUSINESS_XP[type as BusinessType];
  }
  return BUSINESS_XP.TIENDA;
}
