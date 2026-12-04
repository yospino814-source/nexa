"use client";

import { useDesignNav } from "@/components/nexa/design-shell";
import { crumbFor } from "@/lib/design-nav";

/**
 * Encabezado de página del diseño definitivo: miga de pan (sección / grupo
 * del menú) y título. La sede y la cuenta ahora viven en el menú lateral.
 */
export function Topbar({ title, description }: { title: string; description?: string }) {
  const { nav, active } = useDesignNav();
  const crumb = crumbFor(nav, active);
  return (
    <header className="rhead">
      <div>
        {crumb && (
          <div className="rcrumb">
            {crumb.section} / {crumb.group}
          </div>
        )}
        <h1>{title}</h1>
        {description && <p>{description}</p>}
      </div>
    </header>
  );
}
