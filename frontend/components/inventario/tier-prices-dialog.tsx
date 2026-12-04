"use client";

import { useEffect, useState } from "react";

import { NxDialog } from "@/components/nexa/nx";
import {
  api,
  friendlyError,
  type PriceTier,
  type SetProductTierPriceInput,
  type StockLevel,
} from "@/lib/api";

type TierRowState = {
  tier: PriceTier;
  price: string;
  units: string;
  barcode: string;
};

export function TierPricesDialog({
  item,
  onClose,
  onSaved,
}: {
  item: StockLevel | null;
  onClose: () => void;
  onSaved: (message: string) => void;
}) {
  const [loading, setLoading] = useState(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [rows, setRows] = useState<TierRowState[]>([]);

  useEffect(() => {
    if (!item) return;
    let active = true;
    // eslint-disable-next-line react-hooks/set-state-in-effect
    setLoading(true);
    setError(null);

    Promise.all([
      api.tiers.list(),
      api.tiers.getProductPrices(item.product_id),
    ])
      .then(([allTiers, productPrices]) => {
        if (!active) return;
        const activeTiers = allTiers.filter((t) => t.active);
        const priceMap = new Map(productPrices.map((p) => [p.tier_id, p]));

        const initialRows: TierRowState[] = activeTiers.map((tier) => {
          const existing = priceMap.get(tier.id);
          return {
            tier,
            price: existing?.price ? String(Number(existing.price)) : "",
            units: existing?.units_per_package
              ? String(Number(existing.units_per_package))
              : tier.units_per_package
              ? String(Number(tier.units_per_package))
              : "",
            barcode: existing?.barcode ?? "",
          };
        });
        setRows(initialRows);
      })
      .catch((err) => {
        if (!active) return;
        setError(friendlyError(err));
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, [item]);

  if (!item) return null;

  function updateRow(tierId: string, field: "price" | "units" | "barcode", value: string) {
    setRows((prev) =>
      prev.map((r) => (r.tier.id === tierId ? { ...r, [field]: value } : r))
    );
  }

  async function handleSave() {
    if (!item) return;

    setSaving(true);
    setError(null);

    try {
      const payload: SetProductTierPriceInput[] = rows
        .filter((r) => r.price.trim() || r.units.trim() || r.barcode.trim())
        .map((r) => ({
          tier_id: r.tier.id,
          price: r.price.trim() ? r.price.trim() : null,
          units_per_package: r.units.trim() ? r.units.trim() : null,
          barcode: r.barcode.trim() ? r.barcode.trim() : null,
        }));

      await api.tiers.setProductPrices(item.product_id, payload);
      onSaved(`Precios por tarifa guardados para ${item.name}`);
      onClose();
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setSaving(false);
    }
  }

  const editable = !loading && rows.length > 0;

  return (
    <NxDialog
      open
      wide
      title="Precios por tarifa y presentación"
      onClose={onClose}
      onSubmit={editable ? () => void handleSave() : undefined}
      busy={saving}
      submitLabel="Guardar precios por tarifa"
      footer={
        editable ? undefined : (
          <button type="button" onClick={onClose}>
            Cerrar
          </button>
        )
      }
    >
      <p>
        Configurá precios específicos o códigos de barras por presentación para <b>{item.name}</b>. Los precios van
        sin IVA.
      </p>

      {error && <p className="mxerror">{error}</p>}

      {loading ? (
        <p className="mxempty">Cargando tarifas…</p>
      ) : rows.length === 0 ? (
        <p className="mxempty">Todavía no hay tarifas activas en el negocio. Crealas en Tarifas y presentaciones.</p>
      ) : (
        <div className="mxtable mxwide">
          <table>
            <thead>
              <tr>
                <th>Tarifa</th>
                <th>Precio fijo ($)</th>
                <th>Unidades por empaque</th>
                <th>Código de barras</th>
              </tr>
            </thead>
            <tbody>
              {rows.map((r) => (
                <tr key={r.tier.id}>
                  <td>
                    <b>{r.tier.name}</b>
                    <small className="mxsub">
                      <span className="mxbadge">{r.tier.kind === "CLIENTE" ? "Cliente" : "Presentación"}</span>
                    </small>
                  </td>
                  <td>
                    <input
                      type="number"
                      step="0.01"
                      min="0"
                      aria-label={`Precio fijo para ${r.tier.name}`}
                      value={r.price}
                      onChange={(e) => updateRow(r.tier.id, "price", e.target.value)}
                      placeholder="Opcional"
                    />
                  </td>
                  <td>
                    <input
                      type="number"
                      step="1"
                      min="1"
                      aria-label={`Unidades por empaque para ${r.tier.name}`}
                      disabled={r.tier.kind === "CLIENTE"}
                      value={r.units}
                      onChange={(e) => updateRow(r.tier.id, "units", e.target.value)}
                      placeholder={r.tier.kind === "CLIENTE" ? "1" : "Ej. 12"}
                    />
                  </td>
                  <td>
                    <input
                      type="text"
                      aria-label={`Código de barras para ${r.tier.name}`}
                      value={r.barcode}
                      onChange={(e) => updateRow(r.tier.id, "barcode", e.target.value)}
                      placeholder="EAN / UPC"
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </NxDialog>
  );
}
