"use client";

import { useEffect, useState } from "react";
import Link from "next/link";
import { useRouter } from "next/navigation";

import { NxDialog, NxPage, NxPanel, NxTable, NxTabs } from "@/components/nexa/nx";
import {
  api,
  ApiError,
  type ArchiveNeedsConfirmData,
  type OptionGroupDetail,
  type ProductDetail,
  type ProductInput,
  type ProductKind,
  type ProductUsage,
} from "@/lib/api";
import { useCurrentBranch } from "@/lib/stores/session";
import { formatCOP, formatQty } from "@/lib/format";

type TabId = "general" | "precios" | "bodegas" | "variantes" | "modificadores";

/** Ficha completa de un producto (alta y edición), con el lenguaje del diseño. */
export function ProductScreen({ productId }: { productId: string }) {
  const isNew = productId === "nuevo";
  const branch = useCurrentBranch();
  const router = useRouter();

  const [activeTab, setActiveTab] = useState<TabId>("general");
  const [loading, setLoading] = useState(!isNew);
  const [saving, setSaving] = useState(false);
  const [toast, setToast] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Form State
  const [name, setName] = useState("");
  const [sku, setSku] = useState("");
  const [barcode, setBarcode] = useState("");
  const [kind, setKind] = useState<ProductKind>("FISICO");
  const [usage, setUsage] = useState<ProductUsage>("VENTA");
  const [unitMeasureCode, setUnitMeasureCode] = useState("UND");
  const [purchaseUomCode, setPurchaseUomCode] = useState("");
  const [purchaseFactor, setPurchaseFactor] = useState("1.0000");
  const [taxCode, setTaxCode] = useState("IVA19");
  const [basePrice, setBasePrice] = useState("");
  const [costPrice, setCostPrice] = useState("");
  const [reorderQty, setReorderQty] = useState("");
  const [maxQty, setMaxQty] = useState("");
  const [trackLots, setTrackLots] = useState(false);
  const [allowPriceOverride, setAllowPriceOverride] = useState(true);
  const [hasVariants, setHasVariants] = useState(false);
  const [description, setDescription] = useState("");

  // Branch Custom Price State
  const [customBranchPriceEnabled, setCustomBranchPriceEnabled] = useState(false);
  const [branchPrice, setBranchPrice] = useState("");

  // Variant Form State
  const [showVariantForm, setShowVariantForm] = useState(false);
  const [variantSku, setVariantSku] = useState("");
  const [variantBarcode, setVariantBarcode] = useState("");
  const [variantPrice, setVariantPrice] = useState("");
  const [variantCost, setVariantCost] = useState("");
  const [variantAttrs, setVariantAttrs] = useState<Array<{ key: string; value: string }>>([
    { key: "Talla", value: "" },
  ]);

  // Full product detail if editing
  const [detail, setDetail] = useState<ProductDetail | null>(null);

  // Modificadores / Option Groups State
  const [allOptionGroups, setAllOptionGroups] = useState<OptionGroupDetail[]>([]);
  const [assignedOptionGroups, setAssignedOptionGroups] = useState<Array<{ group_id: string; sort_order: number }>>(
    [],
  );
  const [savingModifiers, setSavingModifiers] = useState(false);

  // Archive State
  const [archivePlan, setArchivePlan] = useState<ArchiveNeedsConfirmData | null>(null);
  const [archiving, setArchiving] = useState(false);

  async function handleArchive(confirm: boolean) {
    if (isNew) return;
    setArchiving(true);
    setErrorMsg(null);
    try {
      await api.products.archive(productId, confirm);
      setArchivePlan(null);
      setToast("Producto archivado.");
      const refreshed = await api.products.get(productId, branch.id);
      setDetail(refreshed);
      setTimeout(() => setToast(null), 3000);
    } catch (err: unknown) {
      if (err instanceof ApiError && err.code === "ARCHIVE_NEEDS_CONFIRM" && err.data) {
        setArchivePlan(err.data as ArchiveNeedsConfirmData);
      } else {
        const msg = err instanceof Error ? err.message : "No se pudo archivar el producto.";
        setErrorMsg(msg);
      }
    } finally {
      setArchiving(false);
    }
  }

  async function handleUnarchive() {
    if (isNew) return;
    setArchiving(true);
    setErrorMsg(null);
    try {
      await api.products.unarchive(productId);
      setToast("Producto reactivado.");
      const refreshed = await api.products.get(productId, branch.id);
      setDetail(refreshed);
      setTimeout(() => setToast(null), 3000);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo reactivar el producto.";
      setErrorMsg(msg);
    } finally {
      setArchiving(false);
    }
  }

  useEffect(() => {
    if (isNew) return;
    let mounted = true;
    Promise.all([api.products.get(productId, branch.id), api.options.listGroups()])
      .then(([data, groups]) => {
        if (!mounted) return;
        setDetail(data);
        setAllOptionGroups(groups);
        setAssignedOptionGroups(
          (data.option_groups ?? []).map((g, idx) => ({
            group_id: g.id,
            sort_order: idx + 1,
          })),
        );
        setName(data.name);
        setSku(data.sku ?? "");
        setBarcode(data.barcode ?? "");
        setKind(data.kind);
        setUsage(data.usage);
        setUnitMeasureCode(data.unit_measure_code);
        setPurchaseUomCode(data.purchase_uom_code ?? "");
        setPurchaseFactor(data.purchase_factor);
        setTaxCode(data.tax_code);
        setBasePrice(data.price ?? "");
        setCostPrice(data.cost_price ?? "");
        setReorderQty(data.reorder_qty ?? "");
        setMaxQty(data.max_qty ?? "");
        setTrackLots(data.track_lots);
        setAllowPriceOverride(data.allow_price_override);
        setHasVariants(data.has_variants);
        setDescription(data.description ?? "");

        if (data.price) {
          setBranchPrice(data.price);
        }
      })
      .catch((err) => {
        if (!mounted) return;
        setErrorMsg(err.message || "No se pudo cargar el producto.");
      })
      .finally(() => {
        if (mounted) setLoading(false);
      });

    return () => {
      mounted = false;
    };
  }, [productId, isNew, branch.id]);

  async function handleSaveGeneral(e: React.FormEvent) {
    e.preventDefault();
    setErrorMsg(null);
    setSaving(true);

    const input: ProductInput = {
      name: name.trim(),
      sku: sku.trim() || null,
      barcode: barcode.trim() || null,
      kind,
      usage,
      unit_measure_code: unitMeasureCode,
      purchase_uom_code: purchaseUomCode.trim() || null,
      purchase_factor: purchaseFactor || "1.0000",
      tax_code: taxCode,
      base_price: basePrice ? basePrice : null,
      cost_price: costPrice ? costPrice : null,
      reorder_qty: reorderQty ? reorderQty : null,
      max_qty: maxQty ? maxQty : null,
      track_lots: trackLots,
      allow_price_override: allowPriceOverride,
      has_variants: hasVariants,
      description: description.trim() || null,
    };

    try {
      if (isNew) {
        const created = await api.products.create(input);
        setToast("Producto creado.");
        router.push(`/inventario/producto/${created.id}`);
      } else {
        const updated = await api.products.update(productId, input);
        setDetail(updated);
        setToast("Producto actualizado.");
        setTimeout(() => setToast(null), 3000);
      }
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo guardar el producto.";
      setErrorMsg(msg);
    } finally {
      setSaving(false);
    }
  }

  async function handleSaveBranchPrice() {
    if (!detail) return;
    setErrorMsg(null);
    try {
      await api.products.updateBranchProduct(detail.id, {
        branch_id: branch.id,
        price: branchPrice,
        is_available: true,
      });
      setToast("Precio de la sucursal actualizado.");
      setTimeout(() => setToast(null), 3000);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo actualizar el precio.";
      setErrorMsg(msg);
    }
  }

  async function handleCreateVariant() {
    if (!detail) return;
    setErrorMsg(null);

    const attrsMap: Record<string, string> = {};
    for (const attr of variantAttrs) {
      if (attr.key.trim() && attr.value.trim()) {
        attrsMap[attr.key.trim()] = attr.value.trim();
      }
    }

    if (Object.keys(attrsMap).length === 0) {
      setErrorMsg("Escribí al menos un atributo (ej. Talla: M).");
      return;
    }

    try {
      const updated = await api.products.createVariant(detail.id, {
        sku: variantSku.trim() || null,
        barcode: variantBarcode.trim() || null,
        attrs: attrsMap,
        price: variantPrice || detail.price || "0.00",
        cost_price: variantCost ? variantCost : null,
      });
      setDetail(updated);
      setShowVariantForm(false);
      setVariantSku("");
      setVariantBarcode("");
      setVariantPrice("");
      setVariantCost("");
      setVariantAttrs([{ key: "Talla", value: "" }]);
      setToast("Variante creada.");
      setTimeout(() => setToast(null), 3000);
    } catch (err: unknown) {
      const msg = err instanceof Error ? err.message : "No se pudo crear la variante.";
      setErrorMsg(msg);
    }
  }

  async function handleSaveModifiers() {
    setSavingModifiers(true);
    setErrorMsg(null);
    try {
      await api.options.setProductOptionGroups(productId, assignedOptionGroups);
      setToast("Modificadores guardados.");
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudieron guardar los modificadores.");
    } finally {
      setSavingModifiers(false);
    }
  }

  if (loading) {
    return (
      <NxPage title="Ficha de producto">
        <NxPanel>
          <p className="mxempty">Cargando producto…</p>
        </NxPanel>
      </NxPage>
    );
  }

  const archived = Boolean(detail?.archived);
  const tabs: { id: TabId; label: string }[] = [
    { id: "general", label: "General" },
    { id: "precios", label: "Precios y presentaciones" },
    { id: "bodegas", label: "Stock por bodega" },
    ...(hasVariants ? [{ id: "variantes" as const, label: `Variantes (${detail?.variants.length ?? 0})` }] : []),
    { id: "modificadores", label: `Modificadores (${assignedOptionGroups.length})` },
  ];
  const planHasAvg = archivePlan?.plan.some((item) => item.avg_cost !== null) ?? false;
  const planHasVal = archivePlan?.plan.some((item) => item.value !== null) ?? false;
  const locHasAvg = detail?.stock_by_location.some((l) => l.avg_cost !== null) ?? false;
  const variantHasCost = detail?.variants.some((v) => v.cost_price !== null) ?? false;

  return (
    <NxPage
      title={isNew ? "Nuevo producto" : name || "Ficha de producto"}
      subtitle={
        isNew
          ? "Completá la información básica y los precios del catálogo."
          : `Código: ${sku || barcode || "sin código"} · Sucursal: ${branch.name}`
      }
      actions={
        <>
          <Link href="/inventario" className="nxbtn">
            Volver al catálogo
          </Link>
          {!isNew && (
            <Link href={`/inventario/movimientos?producto=${productId}`} className="nxbtn">
              Kardex del producto
            </Link>
          )}
          {!isNew && !archived && (
            <button type="button" className="mxdanger" onClick={() => handleArchive(false)} disabled={archiving}>
              Archivar
            </button>
          )}
        </>
      }
    >
      {archived && detail && (
        <div className="mxflash warn">
          <span>
            <b>
              Producto archivado
              {detail.archived_at
                ? ` el ${new Date(detail.archived_at).toLocaleDateString("es-CO", { day: "numeric", month: "long", year: "numeric" })}`
                : ""}
            </b>
            <small>
              No está disponible para ventas ni movimientos. Sus existencias se dieron de baja al archivarlo.
            </small>
          </span>
          <button type="button" className="nxbtn" onClick={handleUnarchive} disabled={archiving}>
            {archiving ? "Reactivando…" : "Desarchivar"}
          </button>
        </div>
      )}

      {toast && <p className="mxflash ok">{toast}</p>}
      {errorMsg && !showVariantForm && <p className="mxflash bad">{errorMsg}</p>}

      {!isNew && <NxTabs tabs={tabs} value={activeTab} onChange={setActiveTab} />}

      {/* Pestaña General */}
      {activeTab === "general" && (
        <form onSubmit={handleSaveGeneral}>
          <fieldset disabled={archived} className="mxfieldset">
            <NxPanel title="Información básica">
              <div className="mxform mxstack">
                <div className="tfgrid">
                  <label className="mxspan">
                    Nombre del producto
                    <input
                      type="text"
                      required
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      placeholder="Ej. Café especial molido 500 g"
                    />
                  </label>
                  <label>
                    SKU (código interno)
                    <input type="text" value={sku} onChange={(e) => setSku(e.target.value)} placeholder="Ej. CAF-ESP-500" />
                  </label>
                  <label>
                    Código de barras
                    <input
                      type="text"
                      value={barcode}
                      onChange={(e) => setBarcode(e.target.value)}
                      placeholder="Ej. 7701234567890"
                    />
                  </label>
                  <label>
                    Tipo de producto
                    <select value={kind} onChange={(e) => setKind(e.target.value as ProductKind)}>
                      <option value="FISICO">Físico (lleva inventario)</option>
                      <option value="SERVICIO">Servicio (no mueve inventario)</option>
                      <option value="PREPARADO">Preparado (compuesto por receta)</option>
                    </select>
                  </label>
                  <label>
                    Uso en el sistema
                    <select value={usage} onChange={(e) => setUsage(e.target.value as ProductUsage)}>
                      <option value="VENTA">Venta (visible en el POS y la tienda)</option>
                      <option value="INSUMO">Insumo (solo producción o compras)</option>
                      <option value="INTERNO">Uso interno (dotación o consumo)</option>
                    </select>
                  </label>
                  <label>
                    Unidad de venta
                    <select value={unitMeasureCode} onChange={(e) => setUnitMeasureCode(e.target.value)}>
                      <option value="UND">Unidad (UND)</option>
                      <option value="KG">Kilogramo (KG)</option>
                      <option value="LB">Libra (LB)</option>
                      <option value="L">Litro (L)</option>
                      <option value="M">Metro (M)</option>
                      <option value="CAJA">Caja (CAJA)</option>
                      <option value="PAQUETE">Paquete (PAQUETE)</option>
                      <option value="BULTO">Bulto (BULTO)</option>
                    </select>
                  </label>
                  <label>
                    Impuesto (IVA o INC)
                    <select value={taxCode} onChange={(e) => setTaxCode(e.target.value)}>
                      <option value="IVA19">IVA general (19 %)</option>
                      <option value="IVA5">IVA reducido (5 %)</option>
                      <option value="INC8">Impoconsumo (8 %)</option>
                      <option value="EXENTO">Exento o excluido (0 %)</option>
                    </select>
                  </label>
                  <label className="mxspan">
                    Descripción
                    <textarea
                      rows={2}
                      value={description}
                      onChange={(e) => setDescription(e.target.value)}
                      placeholder="Detalles del producto, presentación, ingredientes…"
                    />
                  </label>
                </div>
              </div>
            </NxPanel>

            <NxPanel title="Precios, costos y existencias">
              <div className="mxform mxstack">
                <div className="tfgrid">
                  <label>
                    Precio de venta (sin IVA)
                    <input
                      type="number"
                      step="0.01"
                      required={usage === "VENTA"}
                      value={basePrice}
                      onChange={(e) => setBasePrice(e.target.value)}
                      placeholder="0"
                    />
                  </label>
                  <label>
                    Costo de referencia (sin IVA)
                    <input
                      type="number"
                      step="0.01"
                      value={costPrice}
                      onChange={(e) => setCostPrice(e.target.value)}
                      placeholder="0"
                    />
                  </label>
                  <label>
                    Punto de reorden (stock mínimo)
                    <input
                      type="number"
                      step="0.0001"
                      value={reorderQty}
                      onChange={(e) => setReorderQty(e.target.value)}
                      placeholder="Ej. 10"
                    />
                  </label>
                  <label>
                    Stock máximo
                    <input
                      type="number"
                      step="0.0001"
                      value={maxQty}
                      onChange={(e) => setMaxQty(e.target.value)}
                      placeholder="Ej. 100"
                    />
                  </label>
                </div>
                <label className="settoggle">
                  <span>
                    <b>Este producto tiene variantes</b>
                    <small>Permite crear tallas, colores o presentaciones como productos hijos.</small>
                  </span>
                  <input type="checkbox" checked={hasVariants} onChange={(e) => setHasVariants(e.target.checked)} />
                </label>
                <label className="settoggle">
                  <span>
                    <b>Permitir cambiar el precio en el POS</b>
                    <small>El cajero puede cambiarlo si tiene el permiso de cambiar precios.</small>
                  </span>
                  <input
                    type="checkbox"
                    checked={allowPriceOverride}
                    onChange={(e) => setAllowPriceOverride(e.target.checked)}
                  />
                </label>
                <label className="settoggle">
                  <span>
                    <b>Controlar lotes y vencimientos</b>
                    <small>Pide lote y fecha de vencimiento al recibir compras.</small>
                  </span>
                  <input type="checkbox" checked={trackLots} onChange={(e) => setTrackLots(e.target.checked)} />
                </label>
              </div>
            </NxPanel>
          </fieldset>

          <div className="setactions">
            <button type="button" onClick={() => router.push("/inventario")}>
              {archived ? "Volver" : "Cancelar"}
            </button>
            {!archived && (
              <button type="submit" className="primary" disabled={saving}>
                {saving ? "Guardando…" : "Guardar producto"}
              </button>
            )}
          </div>
        </form>
      )}

      {/* Pestaña Precios y presentaciones */}
      {activeTab === "precios" && detail && (
        <fieldset disabled={archived} className="mxfieldset">
          <NxPanel title={`Precio para la sucursal ${branch.name}`}>
            <label className="settoggle">
              <span>
                <b>Personalizar el precio en esta sucursal</b>
                <small>
                  Si lo dejás apagado, se usa el precio base del catálogo ({formatCOP(Number(detail.price ?? 0))}, sin
                  IVA).
                </small>
              </span>
              <input
                type="checkbox"
                checked={customBranchPriceEnabled}
                onChange={(e) => setCustomBranchPriceEnabled(e.target.checked)}
              />
            </label>
            {customBranchPriceEnabled && (
              <div className="mxform mxstack">
                <div className="tfgrid">
                  <label>
                    Precio de la sucursal (sin IVA)
                    <input
                      type="number"
                      step="0.01"
                      value={branchPrice}
                      onChange={(e) => setBranchPrice(e.target.value)}
                      placeholder="0"
                    />
                  </label>
                </div>
                <div className="setactions">
                  <button type="button" className="primary" onClick={handleSaveBranchPrice}>
                    Actualizar precio
                  </button>
                </div>
              </div>
            )}
          </NxPanel>

          <NxPanel
            title="Presentaciones y tarifas mayoristas"
            actions={
              <Link href="/configuracion/tarifas" className="nxbtn">
                Tarifas y presentaciones
              </Link>
            }
          >
            <p className="mxpanelsub">Precios especiales por volumen o empaque.</p>
            <NxTable
              cols={3}
              head={
                <>
                  <th>Tarifa</th>
                  <th>Presentación</th>
                  <th className="num">Precio</th>
                </>
              }
              isEmpty={detail.tier_prices.length === 0}
              empty="Este producto todavía no tiene tarifas ni presentaciones."
            >
              {detail.tier_prices.map((tp) => (
                <tr key={tp.tier_id}>
                  <td>Tarifa {tp.tier_id.slice(0, 8)}</td>
                  <td>{tp.units_per_package ? `Paquete x ${tp.units_per_package} und` : "Precio fijo"}</td>
                  <td className="num">{tp.price ? formatCOP(Number(tp.price)) : "Calculado"}</td>
                </tr>
              ))}
            </NxTable>
          </NxPanel>
        </fieldset>
      )}

      {/* Pestaña Stock por bodega */}
      {activeTab === "bodegas" && detail && (
        <NxPanel title="Disponibilidad en bodegas">
          <p className="mxpanelsub">Existencias registradas por ubicación y costo promedio.</p>
          <NxTable
            cols={locHasAvg ? 5 : 4}
            head={
              <>
                <th>Ubicación o bodega</th>
                <th className="num">Físico</th>
                <th className="num">Reservado</th>
                <th className="num">Disponible</th>
                {locHasAvg && <th className="num">Costo prom.</th>}
              </>
            }
            isEmpty={detail.stock_by_location.length === 0}
            empty="Todavía no hay existencias en ninguna bodega."
          >
            {detail.stock_by_location.map((loc) => (
              <tr key={loc.location_id}>
                <td>{loc.location_name}</td>
                <td className="num">{formatQty(loc.on_hand)}</td>
                <td className="num">{formatQty(loc.reserved)}</td>
                <td className="num">
                  <b>{formatQty(String(Number(loc.on_hand) - Number(loc.reserved)))}</b>
                </td>
                {locHasAvg && <td className="num">{formatCOP(Number(loc.avg_cost))}</td>}
              </tr>
            ))}
          </NxTable>
        </NxPanel>
      )}

      {/* Pestaña Variantes */}
      {activeTab === "variantes" && detail && (
        <NxPanel
          title="Variantes"
          actions={
            !detail.archived && (
              <button
                type="button"
                className="primary"
                onClick={() => {
                  setErrorMsg(null);
                  setShowVariantForm(true);
                }}
              >
                Nueva variante
              </button>
            )
          }
        >
          <p className="mxpanelsub">Comparten unidad, impuesto y control de lotes con el producto principal.</p>
          <NxTable
            cols={variantHasCost ? 5 : 4}
            head={
              <>
                <th>Variante</th>
                <th>SKU o barras</th>
                <th className="num">Precio</th>
                {variantHasCost && <th className="num">Costo</th>}
                <th className="num">Stock</th>
              </>
            }
            isEmpty={detail.variants.length === 0}
            empty="Todavía no hay variantes."
          >
            {detail.variants.map((v) => (
              <tr key={v.id}>
                <td>{v.name}</td>
                <td>{v.sku ?? v.barcode ?? "—"}</td>
                <td className="num">{v.price ? formatCOP(Number(v.price)) : "—"}</td>
                {variantHasCost && <td className="num">{v.cost_price ? formatCOP(Number(v.cost_price)) : "—"}</td>}
                <td className="num">
                  <b>{formatQty(v.on_hand)}</b>
                </td>
              </tr>
            ))}
          </NxTable>
        </NxPanel>
      )}

      {/* Pestaña Modificadores */}
      {!isNew && activeTab === "modificadores" && (
        <fieldset disabled={archived} className="mxfieldset">
          <NxPanel
            title="Grupos de modificadores asignados"
            actions={
              !archived && (
                <Link href="/inventario/modificadores" className="nxbtn">
                  Gestionar modificadores
                </Link>
              )
            }
          >
            <p className="mxpanelsub">Elegí los grupos de opciones que se le ofrecen al cajero al vender este producto.</p>
            <NxTable
              cols={4}
              head={
                <>
                  <th>Usar</th>
                  <th>Grupo</th>
                  <th>Opciones</th>
                  <th className="num">Orden</th>
                </>
              }
              isEmpty={allOptionGroups.length === 0}
              empty={
                <>
                  Todavía no hay grupos de modificadores.{" "}
                  <Link href="/inventario/modificadores" className="mxlink">
                    Crear grupos de modificadores
                  </Link>
                </>
              }
            >
              {allOptionGroups.map((group) => {
                const assigned = assignedOptionGroups.find((g) => g.group_id === group.id);
                return (
                  <tr key={group.id}>
                    <td>
                      <input
                        type="checkbox"
                        id={`group-${group.id}`}
                        aria-label={`Usar ${group.name}`}
                        checked={!!assigned}
                        onChange={(e) => {
                          if (e.target.checked) {
                            setAssignedOptionGroups([
                              ...assignedOptionGroups,
                              { group_id: group.id, sort_order: assignedOptionGroups.length + 1 },
                            ]);
                          } else {
                            setAssignedOptionGroups(assignedOptionGroups.filter((g) => g.group_id !== group.id));
                          }
                        }}
                      />
                    </td>
                    <td>
                      <label htmlFor={`group-${group.id}`} className="mxname">
                        {group.name}
                      </label>
                      <small className="mxsub">
                        {group.min_select === 0 ? "Opcional" : `Obligatorio (mín. ${group.min_select})`} · Máx.{" "}
                        {group.max_select}
                      </small>
                    </td>
                    <td>
                      <span className="mxtags">
                        {group.options.map((opt) => (
                          <span key={opt.id} className="mxbadge">
                            {opt.name}
                            {Number(opt.price_delta) > 0 && ` (+${formatCOP(Number(opt.price_delta))})`}
                          </span>
                        ))}
                      </span>
                    </td>
                    <td className="num">
                      {assigned ? (
                        <input
                          type="number"
                          min={1}
                          aria-label={`Orden de ${group.name}`}
                          className="mxorder"
                          value={assigned.sort_order}
                          onChange={(e) => {
                            const val = Number(e.target.value);
                            setAssignedOptionGroups(
                              assignedOptionGroups.map((g) => (g.group_id === group.id ? { ...g, sort_order: val } : g)),
                            );
                          }}
                        />
                      ) : (
                        "—"
                      )}
                    </td>
                  </tr>
                );
              })}
            </NxTable>
            {!archived && (
              <div className="setactions">
                <button type="button" className="primary" disabled={savingModifiers} onClick={handleSaveModifiers}>
                  {savingModifiers ? "Guardando…" : "Guardar modificadores"}
                </button>
              </div>
            )}
          </NxPanel>
        </fieldset>
      )}

      {/* Nueva variante */}
      <NxDialog
        open={showVariantForm && Boolean(detail)}
        title="Nueva variante"
        wide
        onClose={() => {
          setShowVariantForm(false);
          setErrorMsg(null);
        }}
        onSubmit={() => void handleCreateVariant()}
        submitLabel="Guardar variante"
      >
        <p>Atributos de la variante (hasta 3, ej. Talla, Color).</p>
        <div className="mxwide mxattrs">
          {variantAttrs.map((attr, idx) => (
            <div key={idx} className="mxattr">
              <input
                type="text"
                placeholder="Atributo (ej. Talla)"
                aria-label={`Atributo ${idx + 1}`}
                value={attr.key}
                onChange={(e) => {
                  const next = [...variantAttrs];
                  next[idx].key = e.target.value;
                  setVariantAttrs(next);
                }}
              />
              <input
                type="text"
                placeholder="Valor (ej. M)"
                aria-label={`Valor del atributo ${idx + 1}`}
                value={attr.value}
                onChange={(e) => {
                  const next = [...variantAttrs];
                  next[idx].value = e.target.value;
                  setVariantAttrs(next);
                }}
              />
              {variantAttrs.length > 1 && (
                <button
                  type="button"
                  aria-label="Quitar atributo"
                  onClick={() => setVariantAttrs(variantAttrs.filter((_, i) => i !== idx))}
                >
                  ×
                </button>
              )}
            </div>
          ))}
          {variantAttrs.length < 3 && (
            <button type="button" onClick={() => setVariantAttrs([...variantAttrs, { key: "", value: "" }])}>
              Agregar otro atributo
            </button>
          )}
        </div>
        <label>
          Precio (sin IVA)
          <input
            type="number"
            step="0.01"
            required
            value={variantPrice}
            onChange={(e) => setVariantPrice(e.target.value)}
            placeholder={detail?.price ?? "0"}
          />
        </label>
        <label>
          Costo unitario
          <input
            type="number"
            step="0.01"
            value={variantCost}
            onChange={(e) => setVariantCost(e.target.value)}
            placeholder="Opcional"
          />
        </label>
        <label>
          SKU
          <input type="text" value={variantSku} onChange={(e) => setVariantSku(e.target.value)} placeholder="Opcional" />
        </label>
        <label>
          Código de barras
          <input
            type="text"
            value={variantBarcode}
            onChange={(e) => setVariantBarcode(e.target.value)}
            placeholder="Opcional"
          />
        </label>
        {errorMsg && <p className="mxerror">{errorMsg}</p>}
      </NxDialog>

      {/* Confirmar baja para archivar */}
      <NxDialog
        open={Boolean(archivePlan)}
        title="Confirmar baja para archivar"
        wide
        busy={archiving}
        onClose={() => setArchivePlan(null)}
        footer={
          <>
            <button type="button" onClick={() => setArchivePlan(null)} disabled={archiving}>
              Cancelar
            </button>
            <button type="button" className="primary mxdangerfill" onClick={() => handleArchive(true)} disabled={archiving}>
              {archiving ? "Procesando…" : "Confirmar baja y archivar"}
            </button>
          </>
        }
      >
        {archivePlan && (
          <>
            <p className="mxflash warn">
              <span>
                Se registra una baja de inventario por <b>{formatCOP(Number(archivePlan.total_value))}</b> en{" "}
                <b>{archivePlan.plan.length}</b> {archivePlan.plan.length === 1 ? "ubicación" : "ubicaciones"} para
                archivar el producto. No se puede deshacer: las existencias no vuelven al desarchivar. ¿Seguís?
              </span>
            </p>
            <div className="mxtable mxwide">
              <table>
                <thead>
                  <tr>
                    <th>Ubicación</th>
                    <th className="num">Existencias</th>
                    {planHasAvg && <th className="num">Costo promedio</th>}
                    {planHasVal && <th className="num">Valor total</th>}
                  </tr>
                </thead>
                <tbody>
                  {archivePlan.plan.map((item) => (
                    <tr key={item.location_id}>
                      <td>{item.location_name}</td>
                      <td className="num">{formatQty(item.on_hand)}</td>
                      {planHasAvg && <td className="num">{formatCOP(Number(item.avg_cost))}</td>}
                      {planHasVal && (
                        <td className="num">
                          <b>{formatCOP(Number(item.value))}</b>
                        </td>
                      )}
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </>
        )}
      </NxDialog>
    </NxPage>
  );
}
