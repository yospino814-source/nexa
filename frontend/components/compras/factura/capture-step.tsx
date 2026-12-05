"use client";

import { useEffect, useRef, useState } from "react";

import { NxIcon } from "@/components/nexa/nx";
import type { SupplierDocumentSummary } from "@/lib/api";

import { MAX_FILES, MAX_TOTAL_BYTES, prepareFile, type PreparedFile } from "./files";
import { formatIssueDate, STATUS_LABEL } from "./labels";

/**
 * Paso 1: tomar fotos de la factura (varias páginas) o subir el PDF, XML o
 * ZIP que mandó el proveedor. Abajo, las facturas que quedaron a medias.
 */
export function CaptureStep({
  busy,
  error,
  pending,
  onSubmit,
  onResume,
}: {
  busy: boolean;
  error: string | null;
  pending: SupplierDocumentSummary[];
  onSubmit: (files: PreparedFile[]) => void;
  onResume: (id: string) => void;
}) {
  const [files, setFiles] = useState<PreparedFile[]>([]);
  const [preparing, setPreparing] = useState(false);
  const [localError, setLocalError] = useState<string | null>(null);
  const photoRef = useRef<HTMLInputElement>(null);
  const fileRef = useRef<HTMLInputElement>(null);
  const filesRef = useRef(files);

  useEffect(() => {
    filesRef.current = files;
  });
  // Libera las miniaturas al salir.
  useEffect(() => () => filesRef.current.forEach((f) => f.previewUrl && URL.revokeObjectURL(f.previewUrl)), []);

  async function add(list: FileList | null) {
    if (!list || list.length === 0) return;
    setLocalError(null);
    const room = MAX_FILES - files.length;
    if (room <= 0) {
      setLocalError(`Máximo ${MAX_FILES} archivos por factura.`);
      return;
    }
    const picked = Array.from(list).slice(0, room);
    setPreparing(true);
    const ready: PreparedFile[] = [];
    const problems: string[] = [];
    for (const file of picked) {
      const result = await prepareFile(file);
      if ("error" in result) problems.push(result.error);
      else ready.push(result);
    }
    setPreparing(false);
    if (list.length > room) problems.push(`Solo caben ${MAX_FILES} archivos; dejamos los primeros.`);
    const next = [...files, ...ready];
    if (next.reduce((s, f) => s + f.bytes, 0) > MAX_TOTAL_BYTES) {
      ready.forEach((f) => f.previewUrl && URL.revokeObjectURL(f.previewUrl));
      setLocalError("Entre todos pasan de 20 MB. Quitá alguno.");
      return;
    }
    setFiles(next);
    if (problems.length) setLocalError(problems.join(" "));
  }

  function remove(key: string) {
    setFiles((prev) => {
      const gone = prev.find((f) => f.key === key);
      if (gone?.previewUrl) URL.revokeObjectURL(gone.previewUrl);
      return prev.filter((f) => f.key !== key);
    });
  }

  const photos = files.filter((f) => f.mime.startsWith("image/")).length;
  const shownError = localError ?? error;

  return (
    <>
      <div className="fcpick">
        <button
          type="button"
          className="fcbig primary"
          onClick={() => photoRef.current?.click()}
          disabled={busy || preparing || files.length >= MAX_FILES}
        >
          <i>
            <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
              <path d="M4 8h3l2-3h6l2 3h3v11H4z" />
              <circle cx="12" cy="13" r="3.5" />
            </svg>
          </i>
          <span>
            <b>{photos > 0 ? "Tomar otra página" : "Tomar foto"}</b>
            <small>Con buena luz y la factura completa</small>
          </span>
        </button>
        <button
          type="button"
          className="fcbig"
          onClick={() => fileRef.current?.click()}
          disabled={busy || preparing || files.length >= MAX_FILES}
        >
          <i>
            <NxIcon name="receipt" size={26} />
          </i>
          <span>
            <b>Subir PDF, XML o ZIP</b>
            <small>El que te mandó el proveedor. El XML se lee exacto.</small>
          </span>
        </button>
        <input
          ref={photoRef}
          type="file"
          accept="image/*"
          capture="environment"
          multiple
          hidden
          onChange={(e) => {
            void add(e.target.files);
            e.target.value = "";
          }}
        />
        <input
          ref={fileRef}
          type="file"
          accept="application/pdf,.pdf,application/xml,text/xml,.xml,application/zip,.zip,image/*"
          multiple
          hidden
          onChange={(e) => {
            void add(e.target.files);
            e.target.value = "";
          }}
        />
      </div>

      {shownError && (
        <p className="mxnotice bad" role="alert">
          {shownError}
        </p>
      )}

      {(files.length > 0 || preparing) && (
        <section className="mxpanel">
          <h2>
            {files.length === 1 ? "1 archivo" : `${files.length} archivos`}
            <span className="fcmuted"> · máximo {MAX_FILES}</span>
          </h2>
          <ul className="fcthumbs">
            {files.map((f, i) => (
              <li key={f.key}>
                {f.previewUrl ? (
                  // eslint-disable-next-line @next/next/no-img-element
                  <img src={f.previewUrl} alt={`Página ${i + 1}`} />
                ) : (
                  <span className="fcdoc">
                    <NxIcon name="receipt" size={22} />
                    {f.mime.includes("pdf") ? "PDF" : f.mime.includes("zip") ? "ZIP" : "XML"}
                  </span>
                )}
                <small>{f.previewUrl ? `Página ${i + 1}` : f.name}</small>
                <button type="button" aria-label={`Quitar ${f.name}`} onClick={() => remove(f.key)} disabled={busy}>
                  <NxIcon name="close" size={14} />
                </button>
              </li>
            ))}
            {preparing && (
              <li className="fcthumbbusy" aria-live="polite">
                <span className="fcspin" />
                <small>Preparando…</small>
              </li>
            )}
          </ul>
          <div className="mxactions">
            <button
              type="button"
              className="primary"
              disabled={busy || preparing || files.length === 0}
              onClick={() => onSubmit(files)}
            >
              {busy ? "Subiendo…" : "Leer factura"}
            </button>
          </div>
        </section>
      )}

      {pending.length > 0 && (
        <section className="mxpanel">
          <h2>Facturas sin terminar</h2>
          <ul className="nxlist">
            {pending.map((d) => (
              <li key={d.id}>
                <button type="button" className="nxrow" onClick={() => onResume(d.id)}>
                  <span>
                    <b>{d.supplier_name ?? "Proveedor por leer"}</b>
                    <small>
                      {[d.invoice_number, formatIssueDate(d.issue_date), d.line_count ? `${d.line_count} productos` : null]
                        .filter(Boolean)
                        .join(" · ") || "Recién subida"}
                    </small>
                  </span>
                  <span className={`nxtag ${STATUS_LABEL[d.status].tone}`}>{STATUS_LABEL[d.status].label}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </>
  );
}
