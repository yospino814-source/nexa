"use client";

import { useEffect, useState } from "react";

import { NxDialog } from "@/components/nexa/nx";
import { api, friendlyError, USE_MOCKS, type ProductInput, type StockLevel } from "@/lib/api";
import { preparePhoto, productImageUrl } from "@/lib/product-image";
import { ProductArt } from "@/components/pos/product-art";
import { useSession } from "@/lib/stores/session";

interface ProductFormDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  product?: StockLevel | null;
  branchId: string;
  onSaved: (message: string) => void;
}

const CATEGORIES = [
  "Abarrotes",
  "Bebidas",
  "Lácteos",
  "Panadería",
  "Aseo y Hogar",
  "Snacks y Dulces",
  "Licores y Cervezas",
  "Comidas Rápidas",
];

const UNITS: [string, string][] = [
  ["UND", "und"],
  ["KG", "kg"],
  ["LB", "lb"],
  ["L", "litro"],
  ["M", "metro"],
  ["CAJA", "caja"],
  ["PAQUETE", "paquete"],
  ["BULTO", "bulto"],
];

/** Alta y edición rápida de un producto (diálogo «Editar producto» del diseño). */
function ProductFormContent({
  product,
  branchId,
  onSaved,
  onCancel,
}: {
  product?: StockLevel | null;
  branchId: string;
  onSaved: (message: string) => void;
  onCancel: () => void;
}) {
  const isNew = !product;
  const { feature } = useSession();

  const [name, setName] = useState(() => product?.name || "");
  const [category, setCategory] = useState(() => product?.category || "Abarrotes");
  const [price, setPrice] = useState(() => (product?.price ? String(Math.round(Number(product.price))) : ""));
  const [costPrice, setCostPrice] = useState(() =>
    product?.cost_price ? String(Math.round(Number(product.cost_price))) : "",
  );
  const [barcode, setBarcode] = useState(() => product?.barcode || product?.sku || "");
  const [taxCode, setTaxCode] = useState("IVA19");
  const [alcoholDegrees, setAlcoholDegrees] = useState("");
  const [volumeMl, setVolumeMl] = useState("750");
  const [unitMeasureCode, setUnitMeasureCode] = useState("UND");
  const [available, setAvailable] = useState(() => (product?.available ? String(Number(product.available)) : "10"));
  const [minQty, setMinQty] = useState(() => (product?.min_qty ? String(Number(product.min_qty)) : "5"));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // Foto: la que ya tiene (URL), una nueva (data URI) o "quitar".
  const [photoUrl, setPhotoUrl] = useState<string | null>(null);
  const [photoChange, setPhotoChange] = useState<{ kind: "set"; data: string } | { kind: "remove" } | null>(null);
  const [photoBusy, setPhotoBusy] = useState(false);

  useEffect(() => {
    if (product?.product_id) {
      api.products
        .get(product.product_id, branchId)
        .then((detail) => {
          if (detail.tax_code) setTaxCode(detail.tax_code);
          if (detail.alcohol_degrees) setAlcoholDegrees(String(detail.alcohol_degrees));
          if (detail.volume_ml) setVolumeMl(String(detail.volume_ml));
          if (detail.unit_measure_code) setUnitMeasureCode(detail.unit_measure_code);
          setPhotoUrl(productImageUrl(product.product_id, detail.image_version));
        })
        .catch(() => {});
    }
  }, [product?.product_id, branchId]);

  async function handleSubmit() {
    if (!name.trim()) {
      setError("El nombre del producto es obligatorio.");
      return;
    }
    if (!price || Number(price) <= 0) {
      setError("El precio de venta debe ser mayor a 0.");
      return;
    }
    if (alcoholDegrees.trim()) {
      const deg = Number(alcoholDegrees);
      if (isNaN(deg) || deg < 0 || deg > 100) {
        setError("Los grados de alcohol van de 0 a 100.");
        return;
      }
    }
    if (volumeMl.trim()) {
      const vol = Number(volumeMl);
      if (isNaN(vol) || vol <= 0) {
        setError("El contenido en ml debe ser mayor a 0.");
        return;
      }
    }

    setBusy(true);
    setError(null);

    try {
      const basePriceFormatted = Number(price).toFixed(2);
      const costPriceNum = costPrice ? Number(costPrice) : null;
      const costPriceFormatted = costPriceNum !== null && costPriceNum > 0 ? costPriceNum.toFixed(2) : null;

      const input: ProductInput = {
        name: name.trim(),
        barcode: barcode.trim() || null,
        base_price: basePriceFormatted,
        cost_price: costPriceFormatted,
        tax_code: taxCode,
        alcohol_degrees: alcoholDegrees.trim() || null,
        volume_ml: alcoholDegrees.trim() && volumeMl.trim() ? volumeMl.trim() : null,
        unit_measure_code: unitMeasureCode,
      };

      if (USE_MOCKS) {
        if (category) {
          input.category = category.trim();
        }
        if (minQty) {
          input.reorder_qty = minQty;
        }
      }

      if (isNew) {
        const created = await api.products.create(input);
        let successMsg = "Producto creado.";
        const availNum = Number(available);
        if (availNum > 0) {
          const adj = await api.inventory.adjust({
            branch_id: branchId,
            product_id: created.id,
            qty_delta: String(availNum),
            reason_code: "CARGA_INICIAL",
            notes: "Carga inicial",
            unit_cost: costPriceFormatted,
          });
          if (adj.status === "PENDIENTE") {
            successMsg = "Producto creado. El stock inicial quedó pendiente de aprobación por superar el umbral.";
          }
        }
        await savePhoto(created.id);
        onSaved(successMsg);
      } else {
        await api.products.update(product.product_id, input);
        await savePhoto(product.product_id);
        onSaved("Producto actualizado.");
      }
    } catch (err: unknown) {
      setError(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }

  async function savePhoto(id: string) {
    if (!photoChange) return;
    if (photoChange.kind === "set") await api.products.setImage(id, photoChange.data);
    else await api.products.removeImage(id);
  }

  async function pickPhoto(file: File | undefined) {
    if (!file) return;
    setPhotoBusy(true);
    setError(null);
    try {
      const data = await preparePhoto(file);
      setPhotoChange({ kind: "set", data });
      setPhotoUrl(data);
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudo leer la foto.");
    } finally {
      setPhotoBusy(false);
    }
  }

  function generateRandomBarcode() {
    const randomSuffix = Math.floor(100000000 + Math.random() * 900000000);
    setBarcode(`770${randomSuffix}`);
  }

  const showLiquor = feature("uses_alcohol") || Boolean(alcoholDegrees) || Boolean(product?.alcohol_degrees);

  return (
    <NxDialog
      open
      wide
      title={isNew ? "Nuevo producto" : "Editar producto"}
      onClose={onCancel}
      onSubmit={() => void handleSubmit()}
      busy={busy}
    >
      {error && <p className="mxerror">{error}</p>}

      <div className="mxphoto">
        <div className="mxphotoart">
          {photoUrl ? (
            // eslint-disable-next-line @next/next/no-img-element
            <img src={photoUrl} alt="" />
          ) : (
            <ProductArt name={name || "Producto"} category={product?.category ?? null} height={88} />
          )}
          {photoBusy && <span className="mxphotobusy">Leyendo…</span>}
        </div>
        <div>
          <b>Foto del producto</b>
          <small>Mejor con fondo blanco y el producto de frente. Sale así en el POS y en el catálogo del bot.</small>
          <div className="mxphotoactions">
            <label className="mxfilebtn">
              {photoUrl ? "Cambiar foto" : "Subir foto"}
              <input
                type="file"
                accept="image/jpeg,image/png,image/webp"
                capture="environment"
                onChange={(e) => {
                  void pickPhoto(e.target.files?.[0]);
                  e.target.value = "";
                }}
              />
            </label>
            {photoUrl && (
              <button
                type="button"
                className="mxdanger"
                onClick={() => {
                  setPhotoUrl(null);
                  setPhotoChange(isNew ? null : { kind: "remove" });
                }}
              >
                Quitar
              </button>
            )}
          </div>
        </div>
      </div>

      <div className="tfgrid">
        <label>
          Nombre
          <input
            name="name"
            type="text"
            required
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="Ej. Café Juan Valdez 500 g molido"
          />
        </label>
        {USE_MOCKS ? (
          <label>
            Categoría
            <select name="category" value={category} onChange={(e) => setCategory(e.target.value)}>
              {CATEGORIES.map((cat) => (
                <option key={cat} value={cat}>
                  {cat}
                </option>
              ))}
            </select>
          </label>
        ) : (
          <label>
            Impuesto
            <TaxSelect value={taxCode} onChange={setTaxCode} />
          </label>
        )}
        <label>
          Código de barras (opcional)
          <span className="mxinline">
            <input
              name="barcode"
              type="text"
              value={barcode}
              onChange={(e) => setBarcode(e.target.value)}
              placeholder="770210098…"
            />
            <button type="button" onClick={generateRandomBarcode} title="Generar un código interno">
              Generar
            </button>
          </span>
        </label>
        <label>
          Unidad de venta
          <select name="unit" value={unitMeasureCode} onChange={(e) => setUnitMeasureCode(e.target.value)}>
            {UNITS.map(([code, label]) => (
              <option key={code} value={code}>
                {label}
              </option>
            ))}
          </select>
        </label>
        <label>
          Precio de venta (sin IVA)
          <input
            name="price"
            type="number"
            min="0"
            step="any"
            required
            value={price}
            onChange={(e) => setPrice(e.target.value)}
            placeholder="12000"
          />
        </label>
        <label>
          Costo unitario
          <input
            name="cost"
            type="number"
            min="0"
            step="any"
            value={costPrice}
            onChange={(e) => setCostPrice(e.target.value)}
            placeholder="8500"
          />
        </label>
        {USE_MOCKS && (
          <label>
            Impuesto
            <TaxSelect value={taxCode} onChange={setTaxCode} />
          </label>
        )}
        {isNew && (
          <label>
            Existencias iniciales
            <input
              name="stock"
              type="number"
              min="0"
              step="any"
              value={available}
              onChange={(e) => setAvailable(e.target.value)}
              placeholder="0"
            />
          </label>
        )}
        {USE_MOCKS && (
          <label>
            Avisar cuando queden
            <input
              name="min"
              type="number"
              min="0"
              step="any"
              value={minQty}
              onChange={(e) => setMinQty(e.target.value)}
              placeholder="5"
            />
          </label>
        )}
        {showLiquor && (
          <>
            <label>
              Grados de alcohol (°)
              <input
                type="number"
                step="0.1"
                min="0.1"
                max="100"
                value={alcoholDegrees}
                onChange={(e) => setAlcoholDegrees(e.target.value)}
                placeholder="Ej. 29"
              />
            </label>
            <label>
              Contenido (ml)
              <input
                type="number"
                step="1"
                min="1"
                value={volumeMl}
                onChange={(e) => setVolumeMl(e.target.value)}
                placeholder="Ej. 750"
              />
            </label>
          </>
        )}
      </div>
      {showLiquor && <p>Grados y contenido son solo para licores. Dejalos vacíos si el producto no tiene alcohol.</p>}
    </NxDialog>
  );
}

function TaxSelect({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  return (
    <select name="tax" value={value} onChange={(e) => onChange(e.target.value)}>
      <option value="IVA19">IVA general (19 %)</option>
      <option value="IVA5">IVA reducido (5 %)</option>
      <option value="INC8">Impoconsumo (8 %)</option>
      <option value="EXENTO">Exento o excluido (0 %)</option>
    </select>
  );
}

export function ProductFormDialog({ open, onOpenChange, product, branchId, onSaved }: ProductFormDialogProps) {
  if (!open) return null;
  return (
    <ProductFormContent
      key={product ? product.product_id : "new-product"}
      product={product}
      branchId={branchId}
      onSaved={(msg) => {
        onSaved(msg);
        onOpenChange(false);
      }}
      onCancel={() => onOpenChange(false)}
    />
  );
}
