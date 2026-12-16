"use client";

import Link from "next/link";

import type { SupplierDocumentDetail } from "@/lib/api";

import { DocThumb } from "./doc-thumb";

/** Paso 2: «Leyendo la factura…» o, si falló, el motivo con reintentar y descartar. */
export function ReadingStep({
  doc,
  busy,
  onRetry,
  onDiscard,
}: {
  doc: SupplierDocumentDetail;
  busy: boolean;
  onRetry: () => void;
  onDiscard: () => void;
}) {
  if (doc.status === "FALLIDO") {
    return (
      <section className="mxpanel fcreading">
        <DocThumb docId={doc.id} pages={doc.pages} />
        <div>
          <h2>No se pudo leer la factura</h2>
          <p className="mxnotice bad" role="alert">
            {doc.error ?? "Algo salió mal al leerla."}
          </p>
          <div className="mxactions fcleft">
            <button type="button" className="primary" onClick={onRetry} disabled={busy}>
              {busy ? "Un momento…" : "Probar de nuevo"}
            </button>
            <button type="button" className="mxdanger" onClick={onDiscard} disabled={busy}>
              Descartar
            </button>
          </div>
        </div>
      </section>
    );
  }

  return (
    <section className="mxpanel fcreading" aria-busy="true">
      <div className="fcscan">
        <DocThumb docId={doc.id} pages={doc.pages} />
        <i aria-hidden="true" />
      </div>
      <div>
        <h2 role="status">Leyendo la factura…</h2>
        <p>
          Tarda unos segundos. Puedes salir y seguir después: la factura queda en «Facturas sin terminar».
        </p>
        <div className="mxprogress fcindet" aria-hidden="true">
          <i />
        </div>
        <div className="mxactions fcleft">
          <Link href="/compras" className="nxbtn">
            Salir, sigo después
          </Link>
        </div>
      </div>
    </section>
  );
}
