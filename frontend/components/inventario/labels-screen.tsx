"use client";

import { useEffect, useRef, useState } from "react";
import JsBarcode from "jsbarcode";

import { api, type ProductRow } from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

interface LabelItem {
  product: ProductRow;
  quantity: number;
}

type LabelFormat = "ROLL_50_25" | "A4_3_8";

const FORMATS: { id: LabelFormat; label: string; hint: string }[] = [
  { id: "ROLL_50_25", label: "Rollo 50 × 25 mm", hint: "Impresora térmica de etiquetas" },
  { id: "A4_3_8", label: "Hoja A4 (3 × 8)", hint: "24 etiquetas por página" },
];

const TAX_RATES: Record<string, number> = {
  IVA19: 0.19,
  IVA5: 0.05,
  INC8: 0.08,
  EXENTO: 0,
};

function getTaxRate(taxCode?: string): number {
  if (!taxCode) return 0;
  return TAX_RATES[taxCode.toUpperCase()] ?? 0;
}

/** Los precios se guardan sin IVA; la etiqueta muestra el precio con el impuesto encima. */
function calculatePriceWithTax(priceStr?: string | null, taxCode?: string): number {
  if (!priceStr) return 0;
  const basePrice = parseFloat(priceStr) || 0;
  const rate = getTaxRate(taxCode);
  return Math.round(basePrice * (1 + rate));
}

function BarcodeSvg({ value }: { value: string }) {
  const svgRef = useRef<SVGSVGElement | null>(null);

  useEffect(() => {
    if (!svgRef.current || !value) return;
    try {
      const isEan13 = value.length === 13 && /^\d{13}$/.test(value);
      JsBarcode(svgRef.current, value, {
        format: isEan13 ? "EAN13" : "CODE128",
        width: 1.3,
        height: 36,
        displayValue: true,
        fontSize: 10,
        margin: 1,
        textMargin: 1,
      });
    } catch {
      try {
        if (svgRef.current) {
          JsBarcode(svgRef.current, value, {
            format: "CODE128",
            width: 1.1,
            height: 36,
            displayValue: true,
            fontSize: 10,
            margin: 1,
          });
        }
      } catch (err) {
        console.error("Barcode error:", err);
      }
    }
  }, [value]);

  return <svg ref={svgRef} className="lblbar" />;
}

export function LabelsScreen() {
  const [format, setFormat] = useState<LabelFormat>("ROLL_50_25");
  const [items, setItems] = useState<LabelItem[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [searchResults, setSearchResults] = useState<ProductRow[]>([]);
  const [searching, setSearching] = useState(false);
  const [generatingId, setGeneratingId] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Búsqueda de productos
  useEffect(() => {
    const q = searchQuery.trim();
    const timer = setTimeout(async () => {
      if (!q) {
        setSearchResults([]);
        return;
      }
      setSearching(true);
      try {
        const res = await api.products.list({ q, page_size: 8 });
        setSearchResults(res.items);
      } catch (err) {
        console.error(err);
      } finally {
        setSearching(false);
      }
    }, 250);
    return () => clearTimeout(timer);
  }, [searchQuery]);

  function handleAddProduct(product: ProductRow) {
    setItems((prev) => {
      const existing = prev.find((i) => i.product.id === product.id);
      if (existing) {
        return prev.map((i) =>
          i.product.id === product.id ? { ...i, quantity: i.quantity + 1 } : i,
        );
      }
      return [...prev, { product, quantity: 1 }];
    });
    setSearchQuery("");
    setSearchResults([]);
  }

  function handleQuantityChange(id: string, qty: number) {
    if (qty <= 0) {
      handleRemoveItem(id);
      return;
    }
    setItems((prev) => prev.map((i) => (i.product.id === id ? { ...i, quantity: qty } : i)));
  }

  function handleRemoveItem(id: string) {
    setItems((prev) => prev.filter((i) => i.product.id !== id));
  }

  async function handleGenerateBarcode(product: ProductRow) {
    setGeneratingId(product.id);
    setErrorMsg(null);
    try {
      const res = await api.products.generateBarcode(product.id);
      const updatedProduct = { ...product, barcode: res.barcode };
      setItems((prev) =>
        prev.map((i) => (i.product.id === product.id ? { ...i, product: updatedProduct } : i)),
      );
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo generar el código";
      setErrorMsg(msg);
    } finally {
      setGeneratingId(null);
    }
  }

  function handlePrint() {
    window.print();
  }

  // Lista plana de etiquetas para imprimir
  const flattenedLabels: ProductRow[] = [];
  items.forEach((item) => {
    for (let k = 0; k < item.quantity; k++) {
      flattenedLabels.push(item.product);
    }
  });

  return (
    <>
      {/* CSS de impresión: solo se imprime #print-area */}
      <style jsx global>{`
        #print-area {
          display: none;
        }
        @media print {
          body * {
            visibility: hidden;
          }
          .nxpage {
            display: none !important;
          }
          #print-area,
          #print-area * {
            visibility: visible;
          }
          #print-area {
            display: block;
            position: absolute;
            left: 0;
            top: 0;
            width: 100%;
            margin: 0;
            padding: 0;
          }
          @page {
            size: ${format === "ROLL_50_25" ? "50mm 25mm" : "A4 portrait"};
            margin: ${format === "ROLL_50_25" ? "0" : "10mm"};
          }
        }
      `}</style>

      <NxPage
        title="Etiquetas con código de barras"
        subtitle="Armá e imprimí etiquetas de góndola con precio y código de barras."
        actions={
          <button
            type="button"
            className="primary"
            onClick={handlePrint}
            disabled={flattenedLabels.length === 0}
          >
            Imprimir ({flattenedLabels.length})
          </button>
        }
      >
        {errorMsg && (
          <p className="mxnotice bad" role="alert">
            <span>{errorMsg}</span>
          </p>
        )}

        <NxPanel title="Formato de etiqueta">
          <div className="mxchips" role="radiogroup" aria-label="Formato de etiqueta">
            {FORMATS.map((f) => (
              <button
                key={f.id}
                type="button"
                role="radio"
                aria-checked={format === f.id}
                className={format === f.id ? "on" : undefined}
                onClick={() => setFormat(f.id)}
              >
                {f.label} · {f.hint}
              </button>
            ))}
          </div>
        </NxPanel>

        <NxPanel title="Agregar productos">
          <div className="mxsearch">
            <input
              type="search"
              placeholder="Buscá por nombre o SKU…"
              aria-label="Buscar productos para agregar"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
            />
          </div>
          {searching && <p className="mxmuted">Buscando productos…</p>}
          {searchResults.length > 0 && (
            <NxTable
              head={
                <>
                  <th>Producto</th>
                  <th>SKU</th>
                  <th className="num">Precio con IVA</th>
                  <th />
                </>
              }
              cols={4}
            >
              {searchResults.map((prod) => (
                <tr key={prod.id}>
                  <td>{prod.name}</td>
                  <td>{prod.sku || "Sin SKU"}</td>
                  <td className="num">
                    {formatCOP(calculatePriceWithTax(prod.price, prod.tax_code))}
                  </td>
                  <td>
                    <div className="mxrowactions">
                      <button type="button" onClick={() => handleAddProduct(prod)}>
                        Agregar
                      </button>
                    </div>
                  </td>
                </tr>
              ))}
            </NxTable>
          )}
        </NxPanel>

        <NxPanel title={`Productos seleccionados (${items.length})`}>
          <NxTable
            head={
              <>
                <th>Producto</th>
                <th className="num">Precio con IVA</th>
                <th>Código de barras</th>
                <th>Cantidad</th>
                <th />
              </>
            }
            cols={5}
            isEmpty={items.length === 0}
            empty="Todavía no elegiste productos. Usá el buscador para agregarlos a la lista de etiquetas."
          >
            {items.map(({ product, quantity }) => (
              <tr key={product.id}>
                <td>{product.name}</td>
                <td className="num">
                  {formatCOP(calculatePriceWithTax(product.price, product.tax_code))}
                </td>
                <td>
                  {product.barcode ? (
                    <span className="mxcode">{product.barcode}</span>
                  ) : (
                    <button
                      type="button"
                      onClick={() => handleGenerateBarcode(product)}
                      disabled={generatingId === product.id}
                    >
                      {generatingId === product.id ? "Generando…" : "Generar código"}
                    </button>
                  )}
                </td>
                <td>
                  <div className="mxqty">
                    <button
                      type="button"
                      aria-label="Disminuir"
                      onClick={() => handleQuantityChange(product.id, quantity - 1)}
                    >
                      −
                    </button>
                    <input
                      type="number"
                      min="1"
                      aria-label={`Cantidad de etiquetas de ${product.name}`}
                      value={quantity}
                      onChange={(e) =>
                        handleQuantityChange(product.id, parseInt(e.target.value) || 1)
                      }
                    />
                    <button
                      type="button"
                      aria-label="Aumentar"
                      onClick={() => handleQuantityChange(product.id, quantity + 1)}
                    >
                      +
                    </button>
                  </div>
                </td>
                <td>
                  <div className="mxrowactions">
                    <button type="button" onClick={() => handleRemoveItem(product.id)}>
                      Quitar
                    </button>
                  </div>
                </td>
              </tr>
            ))}
          </NxTable>
        </NxPanel>

        {flattenedLabels.length > 0 && (
          <NxPanel title={`Vista previa (${flattenedLabels.length} etiquetas)`}>
            <div className="lblpreview">
              <div className={format === "ROLL_50_25" ? "lblgrid" : "lblgrid a4"}>
                {flattenedLabels.slice(0, 12).map((prod, idx) => (
                  <div key={`${prod.id}-${idx}`} className="lblcard">
                    <div className="lblname">{prod.name}</div>
                    <div className="lblfoot">
                      <div>
                        {prod.barcode ? (
                          <BarcodeSvg value={prod.barcode} />
                        ) : (
                          <span className="lblnocode">[Sin código]</span>
                        )}
                      </div>
                      <div className="lblprice">
                        {formatCOP(calculatePriceWithTax(prod.price, prod.tax_code))}
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </div>
            {flattenedLabels.length > 12 && (
              <p className="mxmuted" style={{ textAlign: "center", marginTop: 10 }}>
                Se muestran las primeras 12 de {flattenedLabels.length} etiquetas.
              </p>
            )}
          </NxPanel>
        )}
      </NxPage>

      {/* Área de impresión (solo visible con window.print) */}
      <div id="print-area">
        {format === "ROLL_50_25" ? (
          <div>
            {flattenedLabels.map((prod, idx) => (
              <div
                key={`print-roll-${prod.id}-${idx}`}
                style={{
                  width: "50mm",
                  height: "25mm",
                  padding: "1.5mm",
                  boxSizing: "border-box",
                  display: "flex",
                  flexDirection: "column",
                  justifyContent: "space-between",
                  overflow: "hidden",
                  pageBreakInside: "avoid",
                  breakInside: "avoid",
                  pageBreakAfter: "always",
                  breakAfter: "page",
                }}
              >
                <PrintLabelBody prod={prod} />
              </div>
            ))}
          </div>
        ) : (
          <div
            style={{
              display: "grid",
              gridTemplateColumns: "repeat(3, 1fr)",
              gap: "2mm",
              width: "100%",
            }}
          >
            {flattenedLabels.map((prod, idx) => (
              <div
                key={`print-a4-${prod.id}-${idx}`}
                style={{
                  border: "0.5pt dashed #ccc",
                  boxSizing: "border-box",
                  padding: "2mm",
                  height: "32mm",
                  display: "flex",
                  flexDirection: "column",
                  justifyContent: "space-between",
                  pageBreakInside: "avoid",
                  breakInside: "avoid",
                }}
              >
                <PrintLabelBody prod={prod} />
              </div>
            ))}
          </div>
        )}
      </div>
    </>
  );
}

function PrintLabelBody({ prod }: { prod: ProductRow }) {
  return (
    <>
      <div
        style={{
          fontSize: "9pt",
          fontWeight: 600,
          lineHeight: "1.1",
          maxHeight: "2.4em",
          overflow: "hidden",
        }}
      >
        {prod.name}
      </div>
      <div
        style={{
          display: "flex",
          alignItems: "flex-end",
          justifyContent: "space-between",
          gap: "2mm",
        }}
      >
        <div style={{ flex: 1, overflow: "hidden" }}>
          {prod.barcode ? (
            <BarcodeSvg value={prod.barcode} />
          ) : (
            <span style={{ fontSize: "8pt" }}>[Sin código]</span>
          )}
        </div>
        <div style={{ fontSize: "11pt", fontWeight: 700, whiteSpace: "nowrap" }}>
          {formatCOP(calculatePriceWithTax(prod.price, prod.tax_code))}
        </div>
      </div>
    </>
  );
}
