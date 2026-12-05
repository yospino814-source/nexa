"use client";

import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { useEffect, useState } from "react";

import { NxPage } from "@/components/nexa/nx";
import {
  api,
  friendlyError,
  type ConfirmSupplierDocumentResponse,
  type SupplierDocumentDetail,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch } from "@/lib/stores/session";

import { CaptureStep } from "./capture-step";
import { DoneStep } from "./done-step";
import type { PreparedFile } from "./files";
import { ReadingStep } from "./reading-step";
import { ReviewStep } from "./review-step";

const POLL_MS = 2000;
/** Los mismos roles que abren la pantalla de Compras (ver purchases-screen.tsx). */
const PURCHASES_ROLES = ["DUENO", "ADMIN_CAJA"];
const OPEN_STATUSES = ["PROCESANDO", "POR_REVISAR", "FALLIDO"];

/**
 * Compras › Recibir con factura: foto o archivo → leyendo → revisión → listo.
 * `?id=` retoma un documento que quedó a medias.
 */
export function InvoiceCaptureScreen() {
  const branch = useCurrentBranch();
  const router = useRouter();
  const params = useSearchParams();
  const [docId, setDocId] = useState<string | null>(() => params.get("id"));
  const [doc, setDoc] = useState<SupplierDocumentDetail | null>(null);
  const [result, setResult] = useState<ConfirmSupplierDocumentResponse | null>(null);
  // Un UUID de idempotencia por intento de subida.
  const [uploadId, setUploadId] = useState(() => crypto.randomUUID());
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [flash, setFlash] = useState<string | null>(null);

  const { data: listData, reload: reloadList } = useApi(
    () => api.purchases.documents.list({ branch_id: branch.id }),
    `docs-${branch.id}`,
  );
  const pending = (listData?.items ?? []).filter((d) => OPEN_STATUSES.includes(d.status));

  // Carga el documento elegido y lo consulta cada 2 s mientras se lee.
  const status = doc?.id === docId ? doc?.status : undefined;
  useEffect(() => {
    if (!docId) return;
    let alive = true;
    const load = () =>
      api.purchases.documents
        .get(docId)
        .then((d) => {
          if (alive) setDoc(d);
        })
        .catch((e) => {
          if (alive) setError(friendlyError(e));
        });
    if (status === undefined) void load();
    if (status !== undefined && status !== "PROCESANDO") return;
    const t = setInterval(load, POLL_MS);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [docId, status]);

  function open(id: string) {
    setError(null);
    setFlash(null);
    setResult(null);
    setDoc(null);
    setDocId(id);
    router.replace(`/compras/factura?id=${id}`, { scroll: false });
  }

  function reset(message: string | null = null) {
    setDoc(null);
    setDocId(null);
    setResult(null);
    setError(null);
    setFlash(message);
    setUploadId(crypto.randomUUID());
    router.replace("/compras/factura", { scroll: false });
    void reloadList();
  }

  async function submit(files: PreparedFile[]) {
    setBusy(true);
    setError(null);
    try {
      const summary = await api.purchases.documents.create({
        id: uploadId,
        branch_id: branch.id,
        files: files.map((f) => ({ name: f.name, mime: f.mime, data_base64: f.data_base64 })),
      });
      open(summary.id);
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  async function retry() {
    if (!docId) return;
    setBusy(true);
    try {
      setDoc(await api.purchases.documents.retry(docId));
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  async function discard() {
    if (!docId) return;
    setBusy(true);
    try {
      await api.purchases.documents.discard(docId);
      reset("Factura descartada. No entró nada al inventario.");
    } catch (e) {
      setError(friendlyError(e));
    } finally {
      setBusy(false);
    }
  }

  const current = doc && doc.id === docId ? doc : null;

  let body: React.ReactNode;
  if (!docId) {
    body = <CaptureStep busy={busy} error={error} pending={pending} onSubmit={submit} onResume={open} />;
  } else if (!current) {
    body = error ? (
      <p className="mxnotice bad" role="alert">
        <span>
          {error}{" "}
          <button type="button" className="mxlinkbtn" onClick={() => reset()}>
            Empezar de nuevo
          </button>
        </span>
      </p>
    ) : (
      <section className="mxpanel fcreading" aria-busy="true">
        <span className="fcspin" />
        <p>Cargando la factura…</p>
      </section>
    );
  } else if (current.status === "PROCESANDO" || current.status === "FALLIDO") {
    body = <ReadingStep doc={current} busy={busy} onRetry={retry} onDiscard={discard} />;
  } else if (current.status === "POR_REVISAR") {
    body = (
      <ReviewStep
        key={current.id}
        doc={current}
        discarding={busy}
        onDiscard={discard}
        onConfirmed={(res) => {
          setResult(res);
          setDoc(res.document);
        }}
      />
    );
  } else if (current.status === "CONFIRMADO") {
    body = (
      <DoneStep
        productsCount={result?.products_count ?? null}
        units={result?.units_received ?? null}
        purchaseId={current.purchase_id}
        canOpenPurchases={PURCHASES_ROLES.includes(branch.role)}
        title={result ? undefined : "Esta factura ya entró al inventario"}
        onAnother={() => reset()}
      />
    );
  } else {
    body = (
      <section className="mxpanel mxdone">
        <b>Esta factura se descartó</b>
        <p className="fcmuted">No entró nada al inventario.</p>
        <div className="mxactions fccenter">
          <button type="button" className="primary" onClick={() => reset()}>
            Recibir otra factura
          </button>
        </div>
      </section>
    );
  }

  return (
    <NxPage
      title="Recibir con factura"
      subtitle="Tomale foto a la factura del proveedor o subí el archivo. Revisás y la mercancía entra."
      actions={
        <Link href="/compras" className="nxbtn">
          Volver a compras
        </Link>
      }
    >
      <div className="fcwrap">
        {flash && (
          <p className="mxnotice ok" role="status">
            {flash}
            <button type="button" aria-label="Cerrar aviso" onClick={() => setFlash(null)}>
              ×
            </button>
          </p>
        )}
        {body}
      </div>
    </NxPage>
  );
}
