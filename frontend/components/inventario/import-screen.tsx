"use client";

import { useRef, useState } from "react";
import Link from "next/link";

import {
  api,
  type AnalyzeResponse,
  type ImportColumnMapping,
  type ImportInspectResponse,
} from "@/lib/api";
import { useCurrentBranch } from "@/lib/stores/session";
import { formatCOP, formatQty } from "@/lib/format";
import { NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

type Step = "UPLOAD" | "MAP" | "PREVIEW" | "COMMITTING" | "COMPLETED";
type FilterStatus = "TODOS" | "OK" | "ADVERTENCIA" | "ERROR";

const STATUS_BADGE = { OK: "mxbadge ok", ADVERTENCIA: "mxbadge warn", ERROR: "mxbadge bad" } as const;
const STATUS_LABEL = { OK: "OK", ADVERTENCIA: "Advertencia", ERROR: "Error" } as const;
const ACTION_LABEL = { CREAR: "Crear", ACTUALIZAR: "Actualizar" } as const;

type MappingFieldDef = {
  key: keyof ImportColumnMapping;
  label: string;
  hint: string;
  required?: boolean;
};

const MAPPING_FIELDS: MappingFieldDef[] = [
  { key: "nombre", label: "Nombre del producto", hint: "Obligatorio", required: true },
  { key: "precio", label: "Precio de venta", hint: "Precio al público" },
  { key: "costo", label: "Costo de compra", hint: "Costo unitario" },
  { key: "cantidad_inicial", label: "Stock inicial", hint: "Existencias iniciales" },
  { key: "categoria", label: "Categoría", hint: "Si no existe se crea automáticamente" },
  { key: "sku", label: "SKU / código interno", hint: "Actualiza si ya existe en el catálogo" },
  { key: "codigo_barras", label: "Código de barras", hint: "EAN / código del empaque" },
  { key: "unidad", label: "Unidad de medida", hint: "UND, KG, PAQ, bolsa, botella…" },
  { key: "impuesto", label: "Impuesto (IVA / INC)", hint: "EXENTO, IVA5, IVA19, INC8 o %" },
];

const TAX_DEFAULTS = [
  { code: "EXENTO", label: "Exento (0%)" },
  { code: "IVA19", label: "IVA 19%" },
  { code: "IVA5", label: "IVA 5%" },
  { code: "INC8", label: "Impoconsumo 8%" },
];

const TAX_BADGE_LABEL: Record<string, string> = {
  EXENTO: "Exento",
  IVA5: "IVA 5%",
  IVA19: "IVA 19%",
  INC8: "INC 8%",
};

type TaxPreset = "NO_IVA" | "AUTO_CO" | "FIXED";

export function ImportScreen() {
  const branch = useCurrentBranch();
  const fileInputRef = useRef<HTMLInputElement>(null);

  const [step, setStep] = useState<Step>("UPLOAD");
  const [file, setFile] = useState<File | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const [analyzing, setAnalyzing] = useState(false);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Paso 2: inspección y mapeo visual
  const [inspect, setInspect] = useState<ImportInspectResponse | null>(null);
  const [mapping, setMapping] = useState<ImportColumnMapping | null>(null);
  const [taxPreset, setTaxPreset] = useState<TaxPreset>("AUTO_CO");
  const [defaultTax, setDefaultTax] = useState("IVA19");
  const [categoryTaxes, setCategoryTaxes] = useState<Record<string, string>>({});
  const [showCatTax, setShowCatTax] = useState(false);
  const [defaultUom, setDefaultUom] = useState("UND");

  // Paso 3: resultado de validación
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

  async function handleInspect() {
    if (!file) return;
    setAnalyzing(true);
    setErrorMsg(null);
    try {
      const res = await api.products.importInspect(branch.id, file);
      setInspect(res);
      setMapping(res.suggested_mapping);
      setCategoryTaxes({});
      setShowCatTax(false);
      if (res.available_uoms.length > 0 && !res.available_uoms.includes(defaultUom)) {
        setDefaultUom(res.available_uoms[0]);
      }
      setStep("MAP");
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo leer el archivo";
      setErrorMsg(msg);
    } finally {
      setAnalyzing(false);
    }
  }

  async function handleAnalyze() {
    if (!file || !mapping || !inspect) return;
    if (mapping.nombre === null) {
      setErrorMsg("Elegí cuál columna de tu archivo tiene el nombre del producto.");
      return;
    }
    setAnalyzing(true);
    setErrorMsg(null);
    try {
      const cleanedCatTaxes: Record<string, string> = {};
      for (const [k, v] of Object.entries(categoryTaxes)) {
        if (v) cleanedCatTaxes[k] = v;
      }
      const res = await api.products.importAnalyze(branch.id, file, {
        mapping,
        defaultTax: taxPreset === "NO_IVA" ? "EXENTO" : defaultTax,
        taxMode: taxPreset === "AUTO_CO" ? "AUTO_CO" : "FIXED",
        categoryTaxes: cleanedCatTaxes,
        defaultUom,
        headerRow: inspect.header_row,
      });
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
    setInspect(null);
    setMapping(null);
    setAnalysis(null);
    setErrorMsg(null);
    setStep("UPLOAD");
  }

  function sampleFor(colIndex: number | null): string {
    if (colIndex === null || !inspect) return "Sin asignar";
    const vals = inspect.sample_rows
      .map((r) => (r[colIndex] ?? "").trim())
      .filter(Boolean)
      .slice(0, 2);
    return vals.length > 0 ? `Ej: ${vals.join(" · ")}` : "Columna vacía en las primeras filas";
  }

  const filteredRows = (analysis?.rows ?? []).filter((r) => {
    if (filterStatus === "TODOS") return true;
    return r.status === filterStatus;
  });

  const pct = totalToCommit > 0 ? Math.round((committedCount / totalToCommit) * 100) : 0;

  return (
    <NxPage
      title="Importar productos"
      subtitle={`Cargá tu catálogo desde cualquier archivo Excel (.xlsx) o CSV para la sede ${branch.name}.`}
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
        <NxPanel title="1. Elegí tu archivo de productos">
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
              onClick={handleInspect}
            >
              {analyzing ? "Leyendo columnas…" : "Continuar al mapeo de columnas"}
            </button>
          </div>
        </NxPanel>
      )}

      {/* Paso 2: mapeo visual de columnas + valores por defecto */}
      {step === "MAP" && inspect && mapping && (
        <>
          <NxPanel
            title={`2. Relacioná las columnas de ${file?.name ?? "tu archivo"} (${inspect.total_rows} filas)`}
          >
            <p className="mb-4 text-sm text-slate-600">
              Detectamos automáticamente las columnas que reconocimos. Revisalas o cambiá cualquiera
              antes de validar.
            </p>

            <div className="grid gap-3 md:grid-cols-2 lg:grid-cols-3">
              {MAPPING_FIELDS.map((field) => {
                const current = mapping[field.key];
                return (
                  <div
                    key={field.key}
                    className={`rounded-xl border p-3.5 ${
                      field.required && current === null
                        ? "border-rose-300 bg-rose-50/40"
                        : current !== null
                          ? "border-indigo-200/80 bg-indigo-50/20"
                          : "border-slate-200 bg-white"
                    }`}
                  >
                    <label className="flex items-center justify-between text-xs font-semibold text-slate-800">
                      <span>
                        {field.label}
                        {field.required && <span className="ml-1 text-rose-600">*</span>}
                      </span>
                      <span className="font-normal text-slate-400">{field.hint}</span>
                    </label>
                    <select
                      className="mt-2 h-9 w-full rounded-lg border border-slate-200 bg-white px-2.5 text-sm text-slate-900"
                      value={current === null ? "" : String(current)}
                      onChange={(e) => {
                        const val = e.target.value === "" ? null : Number(e.target.value);
                        setMapping({ ...mapping, [field.key]: val });
                      }}
                    >
                      <option value="">— No importar / usar por defecto —</option>
                      {inspect.headers.map((h, idx) => (
                        <option key={idx} value={String(idx)}>
                          Columna {idx + 1}: {h}
                        </option>
                      ))}
                    </select>
                    <p className="mt-1.5 truncate text-xs text-slate-500">{sampleFor(current)}</p>
                  </div>
                );
              })}
            </div>

            {/* Configuración inteligente de IVA y unidad por defecto */}
            <div className="mt-5 space-y-4 rounded-xl border border-slate-200 bg-slate-50/80 p-4">
              <div>
                <h3 className="text-sm font-semibold text-slate-900">
                  ¿Cómo querés manejar el IVA en los productos que no lo traen?
                </h3>
                <p className="mt-0.5 text-xs text-slate-500">
                  Ahorrale trabajo manual al tendero: elegí una regla automática y NEXA completa el
                  impuesto por vos.
                </p>
              </div>

              <div className="grid gap-2.5 sm:grid-cols-3">
                <button
                  type="button"
                  onClick={() => setTaxPreset("NO_IVA")}
                  className={`rounded-xl border p-3 text-left transition ${
                    taxPreset === "NO_IVA"
                      ? "border-indigo-600 bg-indigo-50/70 ring-1 ring-indigo-600"
                      : "border-slate-200 bg-white hover:border-slate-300"
                  }`}
                >
                  <p className="text-xs font-semibold text-slate-900">No cobro IVA (Exento 0%)</p>
                  <p className="mt-0.5 text-[11px] text-slate-500">
                    Para tiendas de barrio no responsables de IVA.
                  </p>
                </button>

                <button
                  type="button"
                  onClick={() => setTaxPreset("AUTO_CO")}
                  className={`rounded-xl border p-3 text-left transition ${
                    taxPreset === "AUTO_CO"
                      ? "border-indigo-600 bg-indigo-50/70 ring-1 ring-indigo-600"
                      : "border-slate-200 bg-white hover:border-slate-300"
                  }`}
                >
                  <p className="text-xs font-semibold text-slate-900">
                    Sugerir IVA automático (Colombia)
                  </p>
                  <p className="mt-0.5 text-[11px] text-slate-500">
                    Asigna 0% canasta básica, 5% y 19% según producto.
                  </p>
                </button>

                <button
                  type="button"
                  onClick={() => setTaxPreset("FIXED")}
                  className={`rounded-xl border p-3 text-left transition ${
                    taxPreset === "FIXED"
                      ? "border-indigo-600 bg-indigo-50/70 ring-1 ring-indigo-600"
                      : "border-slate-200 bg-white hover:border-slate-300"
                  }`}
                >
                  <p className="text-xs font-semibold text-slate-900">Aplicar tarifa fija</p>
                  <p className="mt-0.5 text-[11px] text-slate-500">
                    Usar la misma tarifa para todos los productos sin IVA.
                  </p>
                </button>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                {taxPreset === "FIXED" && (
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      Tarifa fija a aplicar
                    </label>
                    <select
                      className="h-9 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm"
                      value={defaultTax}
                      onChange={(e) => setDefaultTax(e.target.value)}
                    >
                      {TAX_DEFAULTS.map((t) => (
                        <option key={t.code} value={t.code}>
                          {t.label}
                        </option>
                      ))}
                    </select>
                  </div>
                )}

                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-700">
                    Unidad por defecto (si falta o no se reconoce)
                  </label>
                  <select
                    className="h-9 w-full rounded-lg border border-slate-200 bg-white px-3 text-sm"
                    value={defaultUom}
                    onChange={(e) => setDefaultUom(e.target.value)}
                  >
                    {inspect.available_uoms.map((u) => (
                      <option key={u} value={u}>
                        {u}
                      </option>
                    ))}
                  </select>
                </div>
              </div>

              {inspect.detected_categories.length > 0 && (
                <div className="border-t border-slate-200/80 pt-3">
                  <button
                    type="button"
                    onClick={() => setShowCatTax((v) => !v)}
                    className="text-xs font-semibold text-indigo-600 hover:text-indigo-700"
                  >
                    {showCatTax
                      ? "Ocultar IVA por categoría"
                      : `Personalizar IVA por categoría (${inspect.detected_categories.length} categorías detectadas)`}
                  </button>
                  {showCatTax && (
                    <div className="mt-3 grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
                      {inspect.detected_categories.map((cat) => (
                        <div
                          key={cat}
                          className="flex items-center justify-between gap-2 rounded-lg border border-slate-200 bg-white px-3 py-2"
                        >
                          <span className="truncate text-xs font-medium text-slate-800">{cat}</span>
                          <select
                            className="h-7 rounded border border-slate-200 bg-slate-50 px-2 text-xs"
                            value={categoryTaxes[cat] ?? ""}
                            onChange={(e) =>
                              setCategoryTaxes({ ...categoryTaxes, [cat]: e.target.value })
                            }
                          >
                            <option value="">Automático</option>
                            {TAX_DEFAULTS.map((t) => (
                              <option key={t.code} value={t.code}>
                                {t.label}
                              </option>
                            ))}
                          </select>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>

            {/* Vista previa rápida de las primeras 3 filas del archivo */}
            {inspect.sample_rows.length > 0 && (
              <div className="mt-5">
                <h3 className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-500">
                  Muestra de tu archivo (primeras {inspect.sample_rows.length} filas)
                </h3>
                <div className="overflow-x-auto rounded-xl border border-slate-200">
                  <table className="w-full text-left text-xs">
                    <thead className="bg-slate-50 text-slate-600">
                      <tr>
                        {inspect.headers.map((h, i) => (
                          <th key={i} className="whitespace-nowrap px-3 py-2 font-semibold">
                            {h}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-slate-100 bg-white">
                      {inspect.sample_rows.map((row, rIdx) => (
                        <tr key={rIdx}>
                          {inspect.headers.map((_, cIdx) => (
                            <td key={cIdx} className="max-w-[180px] truncate px-3 py-2 text-slate-700">
                              {row[cIdx] || "—"}
                            </td>
                          ))}
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </div>
            )}

            <div className="setactions">
              <button type="button" onClick={backToUpload}>
                Cambiar archivo
              </button>
              <button
                type="button"
                className="primary"
                disabled={mapping.nombre === null || analyzing}
                onClick={handleAnalyze}
              >
                {analyzing ? "Validando productos…" : `Validar ${inspect.total_rows} filas`}
              </button>
            </div>
          </NxPanel>
        </>
      )}

      {/* Paso 3: revisión */}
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
                <small>
                  Podés volver a ajustar las columnas o corregir el archivo y subirlo de nuevo.
                </small>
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

          {analysis.summary.notes && analysis.summary.notes.length > 0 && (
            <div className="rounded-xl border border-indigo-200/80 bg-indigo-50/70 px-4 py-3 text-sm text-indigo-950">
              <p className="font-semibold">Resumen automático de la carga</p>
              <ul className="mt-1 list-disc space-y-0.5 pl-5 text-xs text-indigo-900">
                {analysis.summary.notes.map((n, i) => (
                  <li key={i}>{n}</li>
                ))}
              </ul>
            </div>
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
                {inspect && (
                  <button type="button" onClick={() => setStep("MAP")}>
                    Ajustar columnas
                  </button>
                )}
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
                    <th>IVA</th>
                    <th className="num">Precio</th>
                    <th className="num">Costo</th>
                    <th className="num">Cant. inicial</th>
                    <th>Observaciones</th>
                  </>
                }
                cols={11}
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
                    <td>
                      <span className="mxbadge off">
                        {TAX_BADGE_LABEL[row.data.impuesto] ?? row.data.impuesto}
                      </span>
                    </td>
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
                ? "Corregí los errores o ajustá las columnas para poder importar."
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

      {/* Paso 4: avance */}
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

      {/* Paso 5: terminado */}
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
