"use client";

import { useState } from "react";

import {
  api,
  friendlyError,
  type CreatePriceTierInput,
  type PriceTier,
  type TierAdjustment,
  type TierKind,
  type UpdatePriceTierInput,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP } from "@/lib/format";
import { useSession } from "@/lib/stores/session";
import { NxDialog, NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

function formatAdjustment(adj: TierAdjustment, val: string | number): string {
  const num = Number(val);
  switch (adj) {
    case "NINGUNO":
      return "Sin ajuste";
    case "DESCUENTO_PCT":
      return `−${num}%`;
    case "RECARGO_PCT":
      return `+${num}%`;
    case "DESCUENTO_FIJO":
      return `−${formatCOP(num)}`;
    case "RECARGO_FIJO":
      return `+${formatCOP(num)}`;
    case "PRECIO_FIJO":
      return `Precio fijo ${formatCOP(num)}`;
    default:
      return String(val);
  }
}

export function TiersScreen() {
  const can = useSession((s) => s.can);
  const canWrite = can("settings:write");

  const [toast, setToast] = useState<string | null>(null);

  const { data: tiers, loading, error, reload } = useApi(() => api.tiers.list(), "tiers");

  // Estado del diálogo
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingTier, setEditingTier] = useState<PriceTier | null>(null);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<TierKind>("CLIENTE");
  const [adjustment, setAdjustment] = useState<TierAdjustment>("DESCUENTO_PCT");
  const [value, setValue] = useState("10");
  const [unitsPerPackage, setUnitsPerPackage] = useState("");
  const [active, setActive] = useState(true);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  function openCreate() {
    setEditingTier(null);
    setName("");
    setKind("CLIENTE");
    setAdjustment("DESCUENTO_PCT");
    setValue("10");
    setUnitsPerPackage("");
    setActive(true);
    setFormError(null);
    setDialogOpen(true);
  }

  function openEdit(tier: PriceTier) {
    setEditingTier(tier);
    setName(tier.name);
    setKind(tier.kind);
    setAdjustment(tier.adjustment);
    setValue(tier.value);
    setUnitsPerPackage(tier.units_per_package ? String(Number(tier.units_per_package)) : "");
    setActive(tier.active);
    setFormError(null);
    setDialogOpen(true);
  }

  async function handleSubmit() {
    if (!name.trim()) {
      setFormError("El nombre es obligatorio");
      return;
    }
    if (kind === "PRESENTACION" && unitsPerPackage && Number(unitsPerPackage) <= 0) {
      setFormError("Las unidades por empaque deben ser mayores a cero");
      return;
    }

    setSaving(true);
    setFormError(null);

    try {
      if (editingTier) {
        const payload: UpdatePriceTierInput = {
          name: name.trim(),
          kind: editingTier.kind,
          adjustment,
          value: value || "0",
          units_per_package: kind === "PRESENTACION" && unitsPerPackage ? unitsPerPackage : null,
          active,
        };
        await api.tiers.update(editingTier.id, payload);
        setToast("Tarifa actualizada");
      } else {
        const payload: CreatePriceTierInput = {
          name: name.trim(),
          kind,
          adjustment,
          value: value || "0",
          units_per_package: kind === "PRESENTACION" && unitsPerPackage ? unitsPerPackage : null,
        };
        await api.tiers.create(payload);
        setToast("Tarifa creada");
      }
      setDialogOpen(false);
      reload();
    } catch (err) {
      setFormError(friendlyError(err));
    } finally {
      setSaving(false);
    }
  }

  const list = tiers ?? [];
  const clientTiers = list.filter((t) => t.kind === "CLIENTE");
  const presentationTiers = list.filter((t) => t.kind === "PRESENTACION");

  return (
    <NxPage
      title="Tarifas y presentaciones"
      subtitle="Precios por tipo de cliente (mayoristas) y presentaciones por empaque (pacas, bultos, cajas)."
      actions={
        canWrite && (
          <button type="button" className="primary" onClick={openCreate}>
            Nueva tarifa
          </button>
        )
      }
    >
      {toast && (
        <p className="mxnotice ok" role="status">
          <span>{toast}</span>
          <button type="button" aria-label="Cerrar aviso" onClick={() => setToast(null)}>
            ×
          </button>
        </p>
      )}
      {error && (
        <p className="mxnotice bad" role="alert">
          <span>{friendlyError(error)}</span>
        </p>
      )}

      <div className="nxkpis">
        <div className="nxkpi">
          <span>Total de tarifas</span>
          <b>{list.length}</b>
        </div>
        <div className="nxkpi">
          <span>Tarifas de cliente</span>
          <b>{clientTiers.length}</b>
        </div>
        <div className="nxkpi">
          <span>Presentaciones</span>
          <b>{presentationTiers.length}</b>
        </div>
      </div>

      <NxPanel title="Tarifas">
        <NxTable
          head={
            <>
              <th>Nombre</th>
              <th>Tipo</th>
              <th>Ajuste o regla</th>
              <th>Unidades</th>
              <th>Estado</th>
              {canWrite && <th />}
            </>
          }
          cols={canWrite ? 6 : 5}
          isEmpty={loading || list.length === 0}
          empty={
            loading
              ? "Cargando tarifas…"
              : "Todavía no hay tarifas. Crea la primera tarifa de cliente o presentación de producto."
          }
        >
          {list.map((tier) => (
            <tr key={tier.id}>
              <td>
                <b>{tier.name}</b>
              </td>
              <td>
                <span className="mxbadge">
                  {tier.kind === "CLIENTE" ? "Cliente" : "Presentación"}
                </span>
              </td>
              <td>{formatAdjustment(tier.adjustment, tier.value)}</td>
              <td>{tier.units_per_package ? `${Number(tier.units_per_package)} und` : "—"}</td>
              <td>
                <span className={tier.active ? "mxbadge ok" : "mxbadge off"}>
                  {tier.active ? "Activa" : "Inactiva"}
                </span>
              </td>
              {canWrite && (
                <td>
                  <div className="mxrowactions">
                    <button type="button" onClick={() => openEdit(tier)}>
                      Editar
                    </button>
                  </div>
                </td>
              )}
            </tr>
          ))}
        </NxTable>
      </NxPanel>

      <NxDialog
        open={dialogOpen}
        title={editingTier ? "Editar tarifa" : "Nueva tarifa"}
        onClose={() => setDialogOpen(false)}
        onSubmit={handleSubmit}
        submitLabel={editingTier ? "Guardar cambios" : "Crear tarifa"}
        busy={saving}
      >
        {formError && (
          <p className="mxerror" role="alert">
            {formError}
          </p>
        )}

        <div className="tfgrid">
          <label className="mxspan">
            Nombre
            <input
              type="text"
              required
              maxLength={40}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Ej. Mayorista, Paca x12, Bulto 50 kg"
            />
          </label>
          <label className="mxspan">
            Tipo de tarifa
            <select
              disabled={!!editingTier}
              value={kind}
              onChange={(e) => setKind(e.target.value as TierKind)}
            >
              <option value="CLIENTE">Cliente (se asigna al cliente o en la venta)</option>
              <option value="PRESENTACION">Presentación (empaque con unidades)</option>
            </select>
            {editingTier && <small>El tipo de tarifa no se puede cambiar.</small>}
          </label>
          <label>
            Tipo de ajuste
            <select
              value={adjustment}
              onChange={(e) => setAdjustment(e.target.value as TierAdjustment)}
            >
              <option value="DESCUENTO_PCT">Descuento %</option>
              <option value="RECARGO_PCT">Recargo %</option>
              <option value="DESCUENTO_FIJO">Descuento fijo ($)</option>
              <option value="RECARGO_FIJO">Recargo fijo ($)</option>
              <option value="PRECIO_FIJO">Precio fijo ($)</option>
              <option value="NINGUNO">Sin ajuste</option>
            </select>
          </label>
          <label>
            Valor
            <input
              type="number"
              step="0.01"
              min="0"
              disabled={adjustment === "NINGUNO"}
              value={value}
              onChange={(e) => setValue(e.target.value)}
              placeholder="0"
            />
          </label>
          {kind === "PRESENTACION" && (
            <label className="mxspan">
              Unidades por empaque (por defecto)
              <input
                type="number"
                step="1"
                min="1"
                value={unitsPerPackage}
                onChange={(e) => setUnitsPerPackage(e.target.value)}
                placeholder="Ej. 12 para docena, 50 para bulto"
              />
              <small>Puedes dejarlo vacío si cada producto tiene su propia cantidad de unidades.</small>
            </label>
          )}
        </div>

        {editingTier && (
          <label className="check">
            <input type="checkbox" checked={active} onChange={(e) => setActive(e.target.checked)} />
            Tarifa activa
          </label>
        )}
      </NxDialog>
    </NxPage>
  );
}
