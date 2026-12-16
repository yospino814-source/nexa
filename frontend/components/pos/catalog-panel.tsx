"use client";

import { useMemo, useRef, useState, type RefObject } from "react";

import Link from "next/link";
import { useSession } from "@/lib/stores/session";
import { Nexi } from "@/components/nexa/nexi";
import { NxIcon } from "@/components/nexa/nx";
import type { CatalogItem } from "@/lib/api";
import { formatCOP, formatQty, toNumber } from "@/lib/format";
import { useCart, type AddItemTier } from "@/lib/stores/cart";

import { productImageUrl } from "@/lib/product-image";

import { ProductArt } from "./product-art";
import { formatKg, isWeighed } from "@/lib/weight";

const LOW_STOCK = 10;

function ScanIcon() {
  return (
    <svg
      width={14}
      height={14}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      aria-hidden="true"
    >
      <path d="M4 6v12M8 6v12M11 6v12M15 6v12M18 6v12M21 6v12" />
    </svg>
  );
}

/** Catálogo del POS (diseño definitivo): buscador con lector, categorías y tarjetas. */
export function CatalogPanel({
  items,
  loading,
  onAdd,
  searchRef,
  onCustomItem,
}: {
  items: CatalogItem[];
  loading: boolean;
  onAdd: (item: CatalogItem, tier?: AddItemTier) => void;
  searchRef: RefObject<HTMLInputElement | null>;
  /** F1.9: abre el diálogo de ítem libre. Si no se pasa, el botón no aparece. */
  onCustomItem?: () => void;
}) {
  const canManage = useSession((s) => s.can("inventory:adjust"));
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<string | null>(null);
  const [scanMessage, setScanMessage] = useState<string | null>(null);
  // F1.14: marcas de tiempo de las teclas, para distinguir el lector del tecleo humano.
  const keyTimes = useRef<number[]>([]);

  const categories = useMemo(
    () => [...new Set(items.map((item) => item.category).filter((c): c is string => !!c))],
    [items],
  );

  const visible = useMemo(() => {
    const q = query.trim().toLowerCase();
    return items.filter(
      (item) =>
        (!category || item.category === category) &&
        (!q ||
          item.name.toLowerCase().includes(q) ||
          item.product_id === q ||
          item.barcode?.toLowerCase().includes(q) ||
          item.tier_barcodes?.some((tb) => tb.barcode.toLowerCase().includes(q))),
    );
  }, [items, query, category]);

  /** Lector: 6 o más caracteres con menos de 50 ms entre teclas, terminados en Enter. */
  function isScannerBurst(code: string): boolean {
    // La primera tecla puede llegar por "escribir para buscar" (fuera del
    // buscador), así que se aceptan code.length − 1 marcas de tiempo.
    const times = keyTimes.current;
    const n = Math.min(times.length, code.length);
    if (code.length < 6 || n < code.length - 1) return false;
    const last = times.slice(-n);
    return last.every((t, i) => i === 0 || t - last[i - 1] < 50);
  }

  /** Busca el código exacto en productos y presentaciones y agrega una unidad. */
  function addByBarcode(code: string) {
    for (const item of items) {
      if (item.barcode === code) {
        onAdd(item);
        return true;
      }
      const tb = item.tier_barcodes?.find((b) => b.barcode === code);
      if (tb) {
        onAdd(item, { tierId: tb.tier_id, tierName: "Presentación" });
        return true;
      }
    }
    return false;
  }

  // Enter: código del lector, o el primer resultado disponible al teclear a mano.
  function handleEnter() {
    const code = query.trim();
    keyTimes.current = [];
    if (isScannerBurst(code)) {
      setQuery("");
      setScanMessage(addByBarcode(code) ? null : `Código no encontrado: ${code}`);
      return;
    }
    const q = code.toLowerCase();
    for (const item of items) {
      const tb = item.tier_barcodes?.find((b) => b.barcode.toLowerCase() === q);
      if (tb && (toNumber(item.available) ?? 1) > 0) {
        onAdd(item, { tierId: tb.tier_id, tierName: "Presentación" });
        setQuery("");
        return;
      }
    }
    const match = visible.find((item) => (toNumber(item.available) ?? 1) > 0);
    if (match) {
      onAdd(match);
      setQuery("");
    }
  }

  return (
    <section className="pvcat" aria-label="Catálogo">
      <div className="pvsearch">
        <NxIcon name="search" size={18} />
        <input
          ref={searchRef}
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") handleEnter();
            else if (e.key.length === 1) keyTimes.current = [...keyTimes.current.slice(-40), performance.now()];
          }}
          placeholder="Buscar o escanear código"
          aria-label="Buscar producto o escanear código de barras (F2)"
          autoComplete="off"
        />
        <span className="pvscan">
          <ScanIcon /> Escáner · F2
        </span>
      </div>

      {scanMessage && (
        <p className="pvwarn" role="status">
          {scanMessage}{" "}
          <button type="button" className="pvlink" onClick={() => setScanMessage(null)}>
            Cerrar
          </button>
        </p>
      )}

      <div className="pvchips" role="group" aria-label="Categorías">
        {[null, ...categories].map((name) => (
          <button
            key={name ?? "all"}
            type="button"
            className={category === name ? "on" : ""}
            aria-pressed={category === name}
            onClick={() => setCategory(name)}
          >
            {name ?? "Todos"}
          </button>
        ))}
        {onCustomItem && (
          <button type="button" onClick={onCustomItem}>
            + Ítem libre
          </button>
        )}
      </div>

      <div className="pvgrid">
        {loading &&
          Array.from({ length: 8 }).map((_, i) => (
            <div key={i} className="pvcard" aria-hidden style={{ height: 176, background: "#f3f4f8" }} />
          ))}
        {!loading && visible.length === 0 && (
          <div className="pvempty">
            {items.length === 0 ? (
              <>
                <Nexi size={72} expr="happy" />
                <b>Tu catálogo está vacío</b>
                <span>{canManage ? "Creá tu primer producto o importá tu catálogo." : "Pedile al administrador que agregue productos a esta sede."}</span>
                {canManage && <div className="pvemptyacts">
                  <Link href="/inventario/producto/nuevo">Crear producto</Link>
                  <Link href="/inventario/importar">Importar catálogo</Link>
                </div>}
              </>
            ) : (
              <>
                <NxIcon name="search" size={28} />
                <b>Sin resultados</b>
                <span>{query ? `No hay coincidencias para “${query}”.` : "No hay productos en esta categoría."}</span>
                <button className="pvlink" type="button" onClick={() => { setQuery(""); setCategory(null); }}>Ver todos</button>
              </>
            )}
          </div>
        )}
        {!loading && visible.map((item) => <ProductCard key={item.product_id} item={item} onAdd={onAdd} />)}
      </div>
    </section>
  );
}

function ProductCard({ item, onAdd }: { item: CatalogItem; onAdd: (item: CatalogItem) => void }) {
  const available = toNumber(item.available);
  const soldOut = available != null && available <= 0;
  const low = available != null && available > 0 && available <= LOW_STOCK;
  const photo = productImageUrl(item.product_id, item.image_version);
  const price = toNumber(item.price) ?? 0;
  const weighed = isWeighed(item.unit_measure_code);
  // Lo pesado cuenta pesadas (líneas), no kilos.
  const inCart = useCart((st) =>
    st.lines.reduce((n, l) => n + (l.productId === item.product_id ? (weighed ? 1 : l.qty) : 0), 0),
  );

  return (
    <button
      type="button"
      className={`pvcard${inCart > 0 ? " in" : ""}`}
      disabled={soldOut}
      onClick={() => onAdd(item)}
      aria-label={`Agregar ${item.name}, ${formatCOP(price)}${weighed ? " el kilo" : ""}`}
    >
      <span className="pvimg">
        {photo ? (
          // eslint-disable-next-line @next/next/no-img-element
          <img
            src={photo}
            alt=""
            loading="lazy"
            decoding="async"
            style={soldOut ? { filter: "grayscale(1)" } : undefined}
          />
        ) : (
          <ProductArt name={item.name} category={item.category} muted={soldOut} height={96} bare />
        )}
        {inCart > 0 && <span className="pvbadge">{inCart}</span>}
      </span>
      <span className="pvname">{item.name}{!soldOut && <span aria-hidden="true" className="pv-add">+</span>}</span>
      <span className="pvfoot">
        <b>
          {formatCOP(price)}
          {weighed && <small style={{ fontWeight: 600 }}>/kg</small>}
        </b>
        {available != null && (
          <small className={soldOut ? "out" : low ? "low" : ""}>
            {soldOut ? "Agotado" : weighed ? formatKg(available) : `${formatQty(available)} und`}
          </small>
        )}
      </span>
    </button>
  );
}
