"use client";

import { useEffect } from "react";

import { useSession } from "@/lib/stores/session";

/**
 * Sincroniza `data-business-type` en `<html>` y en el contenedor del layout
 * para que tanto las pantallas como los modales/portals hereden el tema XP del negocio.
 */
export function BusinessXpShell({
  children,
  className,
}: {
  children: React.ReactNode;
  className?: string;
}) {
  const businessType = useSession((s) => s.businessType);

  useEffect(() => {
    document.documentElement.dataset.businessType = businessType;
    return () => {
      delete document.documentElement.dataset.businessType;
    };
  }, [businessType]);

  return (
    <div data-business-type={businessType} className={className}>
      {children}
    </div>
  );
}
