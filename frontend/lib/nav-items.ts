import {
  BarChart3,
  Box,
  Calculator,
  LayoutDashboard,
  MessageCircle,
  Settings,
  ShoppingCart,
  Sparkles,
  Users,
  Wallet,
  type LucideIcon,
} from "lucide-react";

export type NavItem = {
  href: string;
  label: string;
  title: string;
  icon: LucideIcon;
  match?: string[];
};

export const navItems: NavItem[] = [
  { href: "/panel", label: "Panel", title: "Panel principal", icon: LayoutDashboard },
  { href: "/pos", label: "POS", title: "POS y caja", icon: Calculator, match: ["/pos", "/caja"] },
  { href: "/pedidos", label: "Pedidos", title: "Pedidos por WhatsApp", icon: MessageCircle },
  { href: "/inventario", label: "Inventario", title: "Inventario", icon: Box, match: ["/inventario", "/recetas"] },
  { href: "/compras", label: "Compras", title: "Compras", icon: ShoppingCart },
  {
    href: "/ordenes",
    label: "Ventas",
    title: "Ventas, reportes y gastos",
    icon: BarChart3,
    match: ["/ordenes", "/ventas", "/gastos"],
  },
  { href: "/clientes", label: "Clientes", title: "Clientes", icon: Users },
  { href: "/cartera", label: "Cartera", title: "Cartera", icon: Wallet },
  { href: "/marketing/promociones", label: "Marketing", title: "Promociones y cupones", icon: Sparkles, match: ["/marketing"] },
  { href: "/configuracion/negocio", label: "Ajustes", title: "Configuración", icon: Settings, match: ["/configuracion"] },
];
