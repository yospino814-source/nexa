"use client";

import Link from "next/link";

import { formatQty } from "@/lib/format";

/** Paso 4: la mercancía ya entró. */
export function DoneStep({
  productsCount,
  units,
  purchaseId,
  canOpenPurchases,
  title,
  onAnother,
}: {
  productsCount: number | null;
  units: string | null;
  purchaseId: string | null;
  canOpenPurchases: boolean;
  title?: string;
  onAnother: () => void;
}) {
  const heading =
    title ??
    `Entraron ${productsCount === 1 ? "1 producto" : `${productsCount ?? 0} productos`}${
      units != null ? ` (${formatQty(units)} und)` : ""
    }`;
  return (
    <section className="mxpanel mxdone fcdone" role="status">
      <span className="fcok" aria-hidden="true">
        <svg width="30" height="30" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round">
          <path d="m5 12 5 5 9-10" />
        </svg>
      </span>
      <b>{heading}</b>
      <p>El stock ya subió. Puedes venderlos desde ya.</p>
      <div className="mxactions fccenter">
        {purchaseId && canOpenPurchases && (
          <Link className="nxbtn" href={`/compras?detail=${purchaseId}`}>
            Ver la compra
          </Link>
        )}
        <button type="button" className="primary" onClick={onAnother}>
          Recibir otra factura
        </button>
      </div>
    </section>
  );
}
