"use client";

import { useRef, useState } from "react";
import Link from "next/link";

import { api, type AnalyzeResponse } from "@/lib/api";
import { useCurrentBranch } from "@/lib/stores/session";
import { formatCOP, formatQty } from "@/lib/format";
import { NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

type Step = "UPLOAD" | "PREVIEW" | "COMMITTING" | "COMPLETED";
type FilterStatus = "TODOS" | "OK" | "ADVERTENCIA" | "ERROR";

const STATUS_BADGE = { OK: "mxbadge ok", ADVERTENCIA: "mxbadge warn", ERROR: "mxbadge bad" } as const;
const STATUS_LABEL = { OK: "OK", ADVERTENCIA: "Advertencia", ERROR: "Error" } as const;
const ACTION_LABEL = { CREAR: "Crear", ACTUALIZAR: "Actualizar" } as const;

export function ImportScreen() {
  const branch = useCurrentBranch();
  const fileInputRef = useRef<HTMLInputElement>(null);

  const [step, setStep] = useState<Step>("UPLOAD");
  const [file, setFile] = useState<File | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [analyzing, setAnalyzing] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Resultado del análisis
  const [analysis, setAnalysis] = useState<AnalyzeResponse | null>(null);
  const [filterStatus, setFilterStatus] = useState<FilterStatus>("TODOS");

  // Avance de la importación
  const [committedCount, setCommittedCount] = useState(0);
  const [totalToCommit, setTotalToCommit] = useState(0);

  function handleFileSelect(selectedFile: File) {
    const lower = selectedFile.name.toLowerCase();
    if (!lower.endsWith(".csv") && !lower.endsWith(".xlsx")) {
      setErrorMsg("Solo se admiten archivos Excel (.xlsx) o CSV (.csv)");
      return;
    }
    if (selectedFile.size > 2 * 1024 * 1024) {
      setErrorMsg("El archivo pasa del tamaño máximo permitido de 2 MB");
      return;
    }
    setErrorMsg(null);
    setFile(selectedFile);
  }

  async function handleAnalyze() {
    if (!file) return;
    setAnalyzing(true);
    setErrorMsg(null);
    try {
      const res = await api.products.importAnalyze(branch.id, file);
      setAnalysis(res);
      setFilterStatus("TODOS");
      setStep("PREVIEW");
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo analizar el archivo";
      setErrorMsg(msg);
    } finally {
      setAnalyzing(false);
    }
  }

  async function handleCommit() {
    if (!analysis) return;
    setStep("COMMITTING");
    setErrorMsg(null);
    const total = analysis.rows.length;
    setTotalToCommit(total);
    setCommittedCount(0);

    const batchSize = 200;
    let offset = 0;

    try {
      while (offset < total) {
        const res = await api.products.importCommit(analysis.session_id, offset, batchSize);
        setCommittedCount(res.committed_rows);
        if (res.done) break;
        offset += batchSize;
      }
      setStep("COMPLETED");
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo terminar la importación";
      setErrorMsg(msg);
      setStep("PREVIEW");
    }
  }

  function backToUpload() {
    setAnalysis(null);
    setStep("UPLOAD");
  }

  const filteredRows = (analysis?.rows ?? []).filter((r) => {
    if (filterStatus === "TODOS") return true;
    return r.status === filterStatus;
  });

  const pct = totalToCommit > 0 ? Math.round((committedCount / totalToCommit) * 100) : 0;

  return (
    <NxPage
      title="Importar productos"
      subtitle={`Cargá tu catálogo desde un archivo Excel (.xlsx) o CSV para la sede ${branch.name}.`}
      actions={
        <a className="nxbtn" href="/plantilla-productos.csv" download="plantilla-productos.csv">
          Descargar plantilla CSV
        </a>
      }
    >
      {errorMsg && (
        <p className="mxnotice bad" role="alert">
          <span>{errorMsg}</span>
        </p>
      )}

      {/* Paso 1: elegir el archivo */}
      {step === "UPLOAD" && (
        <NxPanel title="Archivo de productos">
          <div
            className={dragOver ? "mxdrop over" : "mxdrop"}
            onDragOver={(e) => {
              e.preventDefault();
              setDragOver(true);
            }}
            onDragLeave={() => setDragOver(false)}
            onDrop={(e) => {
              e.preventDefault();
              setDragOver(false);
              if (e.dataTransfer.files?.[0]) handleFileSelect(e.dataTransfer.files[0]);
            }}
            onClick={(e) => {
              if (e.target !== fileInputRef.current) fileInputRef.current?.click();
            }}
          >
            <b>{file ? file.name : "Arrastrá tu archivo Excel (.xlsx) o CSV aquí"}</b>
            <small>
              {file
                ? `${(file.size / 1024).toFixed(1)} KB. Hacé clic para cambiarlo.`
                : "o elegilo desde tu computador (máximo 2 MB o 5.000 filas)"}
            </small>
            <input
              type="file"
              ref={fileInputRef}
              accept=".csv,.xlsx,application/vnd.openxmlformats-officedocument.spreadsheetml.sheet,text/csv"
              aria-label="Archivo Excel o CSV de productos"
              onChange={(e) => {
                if (e.target.files?.[0]) handleFileSelect(e.target.files[0]);
              }}
            />
          </div>

          <div className="setactions">
            <Link className="nxbtn" href="/inventario">
              Cancelar
            </Link>
            <button
              type="button"
              className="primary"
              disabled={!file || analyzing}
              onClick={handleAnalyze}
            >
              {analyzing ? "Analizando archivo…" : "Continuar a validación"}
            </button>
          </div>
        </NxPanel>
      )}

      {/* Paso 2: revisión */}
      {step === "PREVIEW" && analysis && (
        <>
          <div className="nxkpis">
            <div className="nxkpi">
              <span>Total de filas</span>
              <b>{analysis.rows.length}</b>
            </div>
            <div className="nxkpi ok">
              <span>Válidas</span>
              <b>{analysis.summary.ok}</b>
            </div>
            <div className={analysis.summary.warnings > 0 ? "nxkpi warn" : "nxkpi"}>
              <span>Advertencias</span>
              <b>{analysis.summary.warnings}</b>
            </div>
            <div className={analysis.summary.errors > 0 ? "nxkpi bad" : "nxkpi"}>
              <span>Errores</span>
              <b>{analysis.summary.errors}</b>
            </div>
            <div className="nxkpi">
              <span>Nuevos / actualizados</span>
              <b>
                {analysis.summary.create} / {analysis.summary.update}
              </b>
            </div>
          </div>

          {analysis.summary.errors > 0 ? (
            <p className="mxnotice bad" role="alert">
              <span>
                El archivo tiene {analysis.summary.errors}{" "}
                {analysis.summary.errors === 1 ? "error" : "errores"} que impiden la importación.
                <small>Corregí las filas marcadas en rojo en tu archivo CSV y volvé a subirlo.</small>
              </span>
            </p>
          ) : (
            <p className="mxnotice ok" role="status">
              <span>
                Validación terminada sin errores que bloqueen.
                <small>
                  Todo está listo para cargar los {analysis.rows.length} productos en el catálogo
                  de {branch.name}.
                </small>
              </span>
            </p>
          )}

          <NxPanel title="Revisión por fila">
            <div className="mxsearch" style={{ justifyContent: "space-between" }}>
              <div className="mxchips" style={{ margin: 0 }}>
                {(["TODOS", "OK", "ADVERTENCIA", "ERROR"] as FilterStatus[]).map((st) => (
                  <button
                    key={st}
                    type="button"
                    className={filterStatus === st ? "on" : undefined}
                    aria-pressed={filterStatus === st}
                    onClick={() => setFilterStatus(st)}
                  >
                    {st === "TODOS"
                      ? `Todas (${analysis.rows.length})`
                      : st === "OK"
                        ? `OK (${analysis.summary.ok})`
                        : st === "ADVERTENCIA"
                          ? `Advertencias (${analysis.summary.warnings})`
                          : `Errores (${analysis.summary.errors})`}
                  </button>
                ))}
              </div>
              <div className="mxchips" style={{ margin: 0 }}>
                <button type="button" onClick={backToUpload}>
                  Subir otro archivo
                </button>
              </div>
            </div>

            <div className="mxscroll">
              <NxTable
                head={
                  <>
                    <th>Fila</th>
                    <th>Estado</th>
                    <th>Acción</th>
                    <th>Nombre</th>
                    <th>SKU / código</th>
                    <th>Categoría</th>
                    <th className="num">Precio</th>
                    <th className="num">Costo</th>
                    <th className="num">Cant. inicial</th>
                    <th>Observaciones</th>
                  </>
                }
                cols={10}
                isEmpty={filteredRows.length === 0}
                empty="No hay filas con este estado."
              >
                {filteredRows.map((row) => (
                  <tr
                    key={row.line}
                    className={
                      row.status === "ERROR"
                        ? "rowbad"
                        : row.status === "ADVERTENCIA"
                          ? "rowwarn"
                          : undefined
                    }
                  >
                    <td className="mxmuted">{row.line}</td>
                    <td>
                      <span className={STATUS_BADGE[row.status]}>{STATUS_LABEL[row.status]}</span>
                    </td>
                    <td>
                      <span className={row.action === "CREAR" ? "mxbadge" : "mxbadge off"}>
                        {ACTION_LABEL[row.action] ?? row.action}
                      </span>
                    </td>
                    <td>
                      {row.data.nombre}
                      {row.data.sku_padre && (
                        <small style={{ display: "block" }}>Variante de: {row.data.sku_padre}</small>
                      )}
                    </td>
                    <td>
                      {row.data.sku || "—"}
                      {row.data.codigo_barras && (
                        <small style={{ display: "block" }}>{row.data.codigo_barras}</small>
                      )}
                    </td>
                    <td>{row.data.categoria || "—"}</td>
                    <td className="num">
                      {row.data.precio ? formatCOP(Number(row.data.precio)) : "—"}
                    </td>
                    <td className="num">
                      {row.data.costo ? formatCOP(Number(row.data.costo)) : "—"}
                    </td>
                    <td className="num">
                      {row.data.cantidad_inicial ? formatQty(row.data.cantidad_inicial) : "0"}
                    </td>
                    <td>
                      {row.messages.length > 0 ? (
                        <ul className={row.status === "ERROR" ? "mxmsgs bad" : "mxmsgs warn"}>
                          {row.messages.map((m, i) => (
                            <li key={i}>{m}</li>
                          ))}
                        </ul>
                      ) : (
                        "—"
                      )}
                    </td>
                  </tr>
                ))}
              </NxTable>
            </div>
          </NxPanel>

          <div className="stickySave">
            <span>
              {analysis.summary.errors > 0
                ? "Corregí los errores para poder importar."
                : `${analysis.summary.create} nuevos y ${analysis.summary.update} para actualizar.`}
            </span>
            <div className="mxactions">
              <button type="button" onClick={backToUpload}>
                Cancelar
              </button>
              <button
                type="button"
                className="primary"
                disabled={analysis.summary.errors > 0}
                onClick={handleCommit}
              >
                Importar {analysis.rows.length} productos
              </button>
            </div>
          </div>
        </>
      )}

      {/* Paso 3: avance */}
      {step === "COMMITTING" && (
        <NxPanel title="Importando productos…">
          <p role="status">
            Procesando fila {committedCount} de {totalToCommit} ({pct}%)
          </p>
          <div
            className="mxprogress"
            role="progressbar"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={pct}
          >
            <i style={{ width: `${pct}%` }} />
          </div>
        </NxPanel>
      )}

      {/* Paso 4: terminado */}
      {step === "COMPLETED" && (
        <NxPanel>
          <div className="mxdone" role="status">
            <span className="mxbadge ok">Importación terminada</span>
            <b>Listo, el catálogo quedó cargado</b>
            <p>Se crearon y actualizaron {committedCount} productos en el inventario.</p>
            <div className="mxactions">
              <Link className="nxbtn primary" href="/inventario">
                Ver inventario
              </Link>
            </div>
          </div>
        </NxPanel>
      )}
    </NxPage>
  );
}
