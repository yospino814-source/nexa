"use client";

import { useState } from "react";

import { api, friendlyError, type LocationKind, type LocationRow } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { NxDialog, NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

const KIND_LABELS: Record<LocationKind, { label: string; tone: string }> = {
  PISO_VENTA: { label: "Piso de venta", tone: "ok" },
  BODEGA: { label: "Bodega", tone: "" },
  PRODUCCION: { label: "Producción", tone: "" },
  RECEPCION: { label: "Recepción", tone: "" },
  DESPACHO: { label: "Despacho", tone: "" },
  CUARENTENA: { label: "Cuarentena", tone: "warn" },
  AVERIADOS: { label: "Averiados / Merma", tone: "bad" },
};

export function LocationsScreen() {
  const currentBranch = useCurrentBranch();
  const branches = useSession((s) => s.branches);
  const can = useSession((s) => s.can);

  const [selectedBranchId, setSelectedBranchId] = useState<string>(currentBranch.id);
  const [toast, setToast] = useState<string | null>(null);

  const {
    data: locations,
    loading,
    error,
    reload,
  } = useApi(() => api.locations.list(selectedBranchId), selectedBranchId);

  // Estado del diálogo
  const [dialogOpen, setDialogOpen] = useState(false);
  const [editingLocation, setEditingLocation] = useState<LocationRow | null>(null);
  const [name, setName] = useState("");
  const [kind, setKind] = useState<LocationKind>("BODEGA");
  const [sellable, setSellable] = useState(true);
  const [isDefault, setIsDefault] = useState(false);
  const [active, setActive] = useState(true);
  const [saving, setSaving] = useState(false);
  const [formError, setFormError] = useState<string | null>(null);

  function openCreate() {
    setEditingLocation(null);
    setName("");
    setKind("BODEGA");
    setSellable(true);
    setIsDefault(false);
    setActive(true);
    setFormError(null);
    setDialogOpen(true);
  }

  function openEdit(loc: LocationRow) {
    setEditingLocation(loc);
    setName(loc.name);
    setKind(loc.kind);
    setSellable(loc.sellable);
    setIsDefault(loc.is_default);
    setActive(loc.active);
    setFormError(null);
    setDialogOpen(true);
  }

  function handleKindChange(newKind: LocationKind) {
    setKind(newKind);
    if (newKind === "CUARENTENA" || newKind === "AVERIADOS") {
      setSellable(false);
      setIsDefault(false);
    }
  }

  async function handleSubmit() {
    const cleanName = name.trim();

    if (!cleanName || cleanName.length > 40) {
      setFormError("El nombre debe tener entre 1 y 40 caracteres");
      return;
    }

    if ((kind === "CUARENTENA" || kind === "AVERIADOS") && sellable) {
      setFormError("Una bodega en cuarentena o averiados no puede ser vendible");
      return;
    }

    if (isDefault && !sellable) {
      setFormError("La bodega por defecto debe ser vendible");
      return;
    }

    setSaving(true);
    setFormError(null);
    try {
      if (editingLocation) {
        await api.locations.update(editingLocation.id, {
          name: cleanName,
          kind,
          sellable,
          is_default: isDefault,
          active,
        });
        setToast("Bodega actualizada");
      } else {
        await api.locations.create({
          branch_id: selectedBranchId,
          name: cleanName,
          kind,
          sellable,
          is_default: isDefault,
        });
        setToast("Bodega creada");
      }
      setDialogOpen(false);
      reload();
    } catch (err: unknown) {
      const errMsg = friendlyError(err);
      if (errMsg.includes("LOCATION_HAS_STOCK") || errMsg.includes("existencias")) {
        setFormError("No se puede desactivar una bodega que tiene existencias");
      } else {
        setFormError(errMsg);
      }
    } finally {
      setSaving(false);
    }
  }

  const canWrite = can("settings:write");
  const list = locations ?? [];
  const isolated = kind === "CUARENTENA" || kind === "AVERIADOS";

  return (
    <NxPage
      title="Bodegas"
      subtitle="Ubicaciones de inventario por sede para controlar existencias, mermas y aislamiento."
      actions={
        canWrite && (
          <button type="button" className="primary" onClick={openCreate}>
            Nueva bodega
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

      <NxPanel title={`Bodegas de la sede (${list.length})`}>
        {branches.length > 1 && (
          <div className="mxsearch">
            <select
              aria-label="Sede"
              value={selectedBranchId}
              onChange={(e) => setSelectedBranchId(e.target.value)}
            >
              {branches.map((b) => (
                <option key={b.id} value={b.id}>
                  {b.name}
                </option>
              ))}
            </select>
          </div>
        )}

        <NxTable
          head={
            <>
              <th>Nombre</th>
              <th>Tipo</th>
              <th>Ventas</th>
              <th>Estado</th>
              {canWrite && <th />}
            </>
          }
          cols={canWrite ? 5 : 4}
          isEmpty={loading || list.length === 0}
          empty={
            loading
              ? "Cargando bodegas…"
              : "Todavía no hay bodegas. Creá bodegas o pisos de venta para organizar el inventario."
          }
        >
          {list.map((loc) => {
            const kindCfg = KIND_LABELS[loc.kind] ?? { label: loc.kind, tone: "" };
            return (
              <tr key={loc.id}>
                <td>
                  <b>{loc.name}</b>{" "}
                  {loc.is_default && <span className="mxbadge">Principal</span>}
                </td>
                <td>
                  <span className={`mxbadge ${kindCfg.tone}`.trim()}>{kindCfg.label}</span>
                </td>
                <td>
                  <span className={loc.sellable ? "mxbadge ok" : "mxbadge off"}>
                    {loc.sellable ? "Vendible" : "No vendible"}
                  </span>
                </td>
                <td>
                  <span className={loc.active ? "mxbadge ok" : "mxbadge bad"}>
                    {loc.active ? "Activa" : "Inactiva"}
                  </span>
                </td>
                {canWrite && (
                  <td>
                    <div className="mxrowactions">
                      <button type="button" onClick={() => openEdit(loc)}>
                        Editar
                      </button>
                    </div>
                  </td>
                )}
              </tr>
            );
          })}
        </NxTable>
      </NxPanel>

      <NxDialog
        open={dialogOpen}
        title={editingLocation ? "Editar bodega" : "Nueva bodega"}
        onClose={() => setDialogOpen(false)}
        onSubmit={handleSubmit}
        submitLabel={editingLocation ? "Guardar cambios" : "Crear bodega"}
        busy={saving}
      >
        {formError && (
          <p className="mxerror" role="alert">
            {formError}
          </p>
        )}

        <div className="tfgrid">
          <label>
            Nombre de la bodega
            <input
              type="text"
              required
              maxLength={40}
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="Ej. Bodega central, Piso de venta"
            />
          </label>
          <label>
            Tipo de ubicación
            <select
              value={kind}
              onChange={(e) => handleKindChange(e.target.value as LocationKind)}
            >
              <option value="PISO_VENTA">Piso de venta</option>
              <option value="BODEGA">Bodega</option>
              <option value="PRODUCCION">Producción</option>
              <option value="RECEPCION">Recepción</option>
              <option value="DESPACHO">Despacho</option>
              <option value="CUARENTENA">Cuarentena</option>
              <option value="AVERIADOS">Averiados / Merma</option>
            </select>
          </label>
        </div>

        <div className="mxtoggles">
          <label className="settoggle">
            <span>
              <b>Permitir ventas (vendible)</b>
              <small>
                {isolated
                  ? "Cuarentena y averiados no pueden ser vendibles."
                  : "Las cajas pueden vender lo que hay en esta bodega."}
              </small>
            </span>
            <input
              type="checkbox"
              checked={sellable}
              disabled={isolated}
              onChange={(e) => setSellable(e.target.checked)}
            />
          </label>
          <label className="settoggle">
            <span>
              <b>Bodega principal por defecto</b>
              <small>Se usa para reservas y cajas sin bodega asignada.</small>
            </span>
            <input
              type="checkbox"
              checked={isDefault}
              disabled={!sellable}
              onChange={(e) => setIsDefault(e.target.checked)}
            />
          </label>
          {editingLocation && (
            <label className="settoggle">
              <span>
                <b>Bodega activa</b>
                <small>No se puede desactivar si tiene existencias de productos.</small>
              </span>
              <input
                type="checkbox"
                checked={active}
                onChange={(e) => setActive(e.target.checked)}
              />
            </label>
          )}
        </div>
      </NxDialog>
    </NxPage>
  );
}
