"use client";

import { useEffect, useState } from "react";

import { NxDialog, NxIcon } from "@/components/nexa/nx";
import { api } from "@/lib/api";

type Loaded = { url: string; mime: string };

/** Pide una página del documento con el JWT y la deja como URL local. */
function usePage(docId: string, page: number, enabled = true): Loaded | null | "error" {
  const [state, setState] = useState<{ key: string; value: Loaded | "error" } | null>(null);
  const key = `${docId}:${page}`;

  useEffect(() => {
    if (!enabled) return;
    let url: string | null = null;
    let alive = true;
    api.purchases.documents
      .fileBlob(docId, page)
      .then((blob) => {
        if (!alive) return;
        url = URL.createObjectURL(blob);
        setState({ key, value: { url, mime: blob.type } });
      })
      .catch(() => alive && setState({ key, value: "error" }));
    return () => {
      alive = false;
      if (url) URL.revokeObjectURL(url);
    };
  }, [docId, page, key, enabled]);

  return state?.key === key ? state.value : null;
}

function PageView({ loaded, alt }: { loaded: Loaded | null | "error"; alt: string }) {
  if (loaded === null) return <span className="fcspin" aria-label="Cargando" />;
  if (loaded === "error") return <span className="fcdoc">Sin vista</span>;
  if (loaded.mime.startsWith("image/")) {
    // eslint-disable-next-line @next/next/no-img-element
    return <img src={loaded.url} alt={alt} />;
  }
  const kind = loaded.mime.includes("pdf") ? "PDF" : loaded.mime.includes("zip") ? "ZIP" : "XML";
  return (
    <span className="fcdoc">
      <NxIcon name="receipt" size={22} />
      {kind}
    </span>
  );
}

/** Miniatura de la factura; al tocarla se abre ampliada, con sus páginas. */
export function DocThumb({ docId, pages }: { docId: string; pages: number }) {
  const [open, setOpen] = useState(false);
  const [page, setPage] = useState(1);
  const thumb = usePage(docId, 1, pages > 0);
  const big = usePage(docId, page, open && pages > 0);
  if (pages <= 0) return null;

  const isPdf = big !== null && big !== "error" && big.mime.includes("pdf");

  return (
    <>
      <button type="button" className="fcthumb" onClick={() => setOpen(true)} aria-label="Ver la factura ampliada">
        <PageView loaded={thumb} alt="Factura" />
        {pages > 1 && <em>{pages} pág.</em>}
      </button>
      <NxDialog
        open={open}
        wide
        title={pages > 1 ? `Factura · página ${page} de ${pages}` : "Factura"}
        onClose={() => setOpen(false)}
        footer={
          <>
            {pages > 1 && (
              <>
                <button type="button" disabled={page <= 1} onClick={() => setPage((p) => p - 1)}>
                  Anterior
                </button>
                <button type="button" disabled={page >= pages} onClick={() => setPage((p) => p + 1)}>
                  Siguiente
                </button>
              </>
            )}
            {isPdf && (
              <a className="nxbtn" href={big.url} target="_blank" rel="noreferrer">
                Abrir PDF
              </a>
            )}
            <button type="button" className="primary" onClick={() => setOpen(false)}>
              Listo
            </button>
          </>
        }
      >
        <div className="fcbig-view mxwide">
          <PageView loaded={big} alt={`Página ${page} de la factura`} />
        </div>
      </NxDialog>
    </>
  );
}
