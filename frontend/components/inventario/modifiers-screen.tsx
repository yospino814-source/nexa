"use client";

import { useEffect, useState } from "react";

import {
  api,
  type CreateOptionGroupInput,
  type OptionGroupDetail,
  type OptionInput,
  type ProductRow,
} from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { NxDialog, NxPage, NxPanel, NxTable } from "@/components/nexa/nx";

function selectionRule(g: OptionGroupDetail): string {
  if (g.min_select === 0 && g.max_select === 1) return "Opcional (máx. 1)";
  if (g.min_select === 1 && g.max_select === 1) return "Obligatorio (exacto 1)";
  if (g.min_select === 0 && g.max_select > 1) return `Opcional (máx. ${g.max_select})`;
  if (g.min_select >= 1) return `Obligatorio (mín. ${g.min_select}, máx. ${g.max_select})`;
  return `Mín. ${g.min_select}, máx. ${g.max_select}`;
}

export function ModifiersScreen() {
  const [groups, setGroups] = useState<OptionGroupDetail[]>([]);
  const [products, setProducts] = useState<ProductRow[]>([]);
  const [loading, setLoading] = useState(true);
  const [toast, setToast] = useState<string | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  // Diálogo de edición / creación
  const [modalOpen, setModalOpen] = useState(false);
  const [editingGroupId, setEditingGroupId] = useState<string | null>(null);
  const [groupName, setGroupName] = useState("");
  const [minSelect, setMinSelect] = useState(0);
  const [maxSelect, setMaxSelect] = useState(1);
  const [groupActive, setGroupActive] = useState(true);
  const [optionsList, setOptionsList] = useState<OptionInput[]>([]);
  const [saving, setSaving] = useState(false);

  async function loadData() {
    try {
      const [groupsData, prodsRes] = await Promise.all([
        api.options.listGroups(),
        api.products.list({ page_size: 100 }),
      ]);
      setGroups(groupsData);
      setProducts(prodsRes.items);
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudieron cargar los modificadores");
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    loadData();
  }, []);

  function openCreateModal() {
    setEditingGroupId(null);
    setGroupName("");
    setMinSelect(0);
    setMaxSelect(1);
    setGroupActive(true);
    setOptionsList([
      {
        name: "",
        price_delta: "0",
        input_product_id: null,
        input_qty: null,
        sort_order: 1,
        active: true,
      },
    ]);
    setErrorMsg(null);
    setModalOpen(true);
  }

  function openEditModal(group: OptionGroupDetail) {
    setEditingGroupId(group.id);
    setGroupName(group.name);
    setMinSelect(group.min_select);
    setMaxSelect(group.max_select);
    setGroupActive(group.active);
    setOptionsList(
      group.options.map((o) => ({
        id: o.id,
        name: o.name,
        price_delta: o.price_delta,
        input_product_id: o.input_product_id ?? null,
        input_qty: o.input_qty ?? null,
        sort_order: o.sort_order,
        active: o.active,
      })),
    );
    setErrorMsg(null);
    setModalOpen(true);
  }

  function addOptionRow() {
    setOptionsList([
      ...optionsList,
      {
        name: "",
        price_delta: "0",
        input_product_id: null,
        input_qty: null,
        sort_order: optionsList.length + 1,
        active: true,
      },
    ]);
  }

  function updateOptionRow(index: number, patch: Partial<OptionInput>) {
    const updated = [...optionsList];
    updated[index] = { ...updated[index], ...patch };
    setOptionsList(updated);
  }

  function removeOptionRow(index: number) {
    setOptionsList(optionsList.filter((_, idx) => idx !== index));
  }

  async function handleSaveGroup() {
    if (!groupName.trim()) {
      setErrorMsg("El nombre del grupo es obligatorio (1 a 40 caracteres)");
      return;
    }
    if (minSelect < 0) {
      setErrorMsg("El mínimo a seleccionar no puede ser negativo");
      return;
    }
    if (maxSelect < 1) {
      setErrorMsg("El máximo a seleccionar debe ser al menos 1");
      return;
    }
    if (minSelect > maxSelect) {
      setErrorMsg("El mínimo no puede superar el máximo");
      return;
    }

    for (const opt of optionsList) {
      if (!opt.name.trim()) {
        setErrorMsg("Todas las opciones deben tener un nombre");
        return;
      }
      if (opt.input_product_id && (!opt.input_qty || Number(opt.input_qty) <= 0)) {
        setErrorMsg(
          `La opción "${opt.name}" tiene insumo seleccionado pero falta la cantidad (debe ser mayor a 0)`,
        );
        return;
      }
    }

    setSaving(true);
    setErrorMsg(null);
    try {
      const payload: CreateOptionGroupInput = {
        name: groupName.trim(),
        min_select: minSelect,
        max_select: maxSelect,
        active: groupActive,
        options: optionsList.map((o, idx) => ({
          ...o,
          name: o.name.trim(),
          sort_order: o.sort_order ?? idx + 1,
          input_qty: o.input_product_id ? o.input_qty : null,
        })),
      };

      if (editingGroupId) {
        await api.options.updateGroup(editingGroupId, payload);
        setToast("Grupo de modificadores actualizado");
      } else {
        await api.options.createGroup(payload);
        setToast("Grupo de modificadores creado");
      }
      setModalOpen(false);
      await loadData();
    } catch (err: unknown) {
      setErrorMsg(err instanceof Error ? err.message : "No se pudo guardar el grupo");
    } finally {
      setSaving(false);
    }
  }

  return (
    <NxPage
      title="Modificadores y opciones"
      subtitle="Grupos de personalización, adiciones y combos con descuento automático de insumos."
      actions={
        <button type="button" className="primary" onClick={openCreateModal}>
          Nuevo grupo
        </button>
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

      {errorMsg && !modalOpen && (
        <p className="mxnotice bad" role="alert">
          <span>{errorMsg}</span>
        </p>
      )}

      <NxPanel title="Grupos de modificadores">
        <NxTable
          head={
            <>
              <th>Grupo</th>
              <th>Regla de selección</th>
              <th>Opciones</th>
              <th>Estado</th>
              <th />
            </>
          }
          cols={5}
          isEmpty={loading || groups.length === 0}
          empty={
            loading ? (
              "Cargando grupos de modificadores…"
            ) : (
              <>
                Todavía no hay grupos. Creá el primero (por ejemplo Adiciones, Término de la carne o
                Salsas) para asignarlo a tus productos.
                <div className="mxactions" style={{ justifyContent: "center", marginTop: 12 }}>
                  <button type="button" className="primary" onClick={openCreateModal}>
                    Crear grupo
                  </button>
                </div>
              </>
            )
          }
        >
          {groups.map((g) => (
            <tr key={g.id}>
              <td>
                <b>{g.name}</b>
              </td>
              <td>{selectionRule(g)}</td>
              <td>
                <div className="mxbadges">
                  {g.options.map((opt) => (
                    <span
                      key={opt.id}
                      className={opt.active ? "mxbadge off" : "mxbadge off strike"}
                    >
                      {opt.name}
                      {Number(opt.price_delta) > 0 && ` +${formatCOP(Number(opt.price_delta))}`}
                    </span>
                  ))}
                </div>
              </td>
              <td>
                <span className={g.active ? "mxbadge ok" : "mxbadge off"}>
                  {g.active ? "Activo" : "Inactivo"}
                </span>
              </td>
              <td>
                <div className="mxrowactions">
                  <button type="button" onClick={() => openEditModal(g)}>
                    Editar
                  </button>
                </div>
              </td>
            </tr>
          ))}
        </NxTable>
      </NxPanel>

      <NxDialog
        open={modalOpen}
        title={editingGroupId ? "Editar grupo de modificadores" : "Nuevo grupo de modificadores"}
        onClose={() => setModalOpen(false)}
        onSubmit={handleSaveGroup}
        submitLabel="Guardar grupo"
        busy={saving}
        wide
      >
        {errorMsg && (
          <p className="mxerror" role="alert">
            {errorMsg}
          </p>
        )}

        <div className="tfgrid">
          <label className="mxspan">
            Nombre del grupo
            <input
              type="text"
              required
              maxLength={40}
              value={groupName}
              onChange={(e) => setGroupName(e.target.value)}
              placeholder="Ej. Adiciones, Salsas, Término…"
            />
          </label>
          <label>
            Mínimo a seleccionar
            <input
              type="number"
              min={0}
              value={minSelect}
              onChange={(e) => setMinSelect(Number(e.target.value))}
            />
            <small>0 = opcional: si el cliente no pide nada, se prepara normal. 1 o más = el cajero tiene que elegir siempre.</small>
          </label>
          <label>
            Máximo a seleccionar
            <input
              type="number"
              min={1}
              value={maxSelect}
              onChange={(e) => setMaxSelect(Number(e.target.value))}
            />
            <small>1 = una sola opción. Más de 1 = varias casillas.</small>
          </label>
        </div>

        <label className="check">
          <input
            type="checkbox"
            checked={groupActive}
            onChange={(e) => setGroupActive(e.target.checked)}
          />
          Grupo activo para elegir en el punto de venta
        </label>

        <div className="mxopthead mxwide">
          <h3>Opciones del grupo</h3>
          <button type="button" onClick={addOptionRow}>
            + Agregar opción
          </button>
        </div>

        {optionsList.length === 0 ? (
          <p>No hay opciones. Agregá al menos una opción al grupo.</p>
        ) : (
          <div className="mxoptlist mxwide">
            {optionsList.map((opt, idx) => (
              <div key={opt.id ?? idx} className="mxopt">
                <div className="mxopttop">
                  <span>Opción {idx + 1}</span>
                  <button type="button" onClick={() => removeOptionRow(idx)}>
                    Quitar
                  </button>
                </div>
                <div className="tfgrid">
                  <label>
                    Nombre de la opción
                    <input
                      type="text"
                      required
                      maxLength={40}
                      placeholder="Ej. Extra queso"
                      value={opt.name}
                      onChange={(e) => updateOptionRow(idx, { name: e.target.value })}
                    />
                  </label>
                  <label>
                    Valor adicional ($)
                    <input
                      type="number"
                      min={0}
                      placeholder="0"
                      value={opt.price_delta}
                      onChange={(e) => updateOptionRow(idx, { price_delta: e.target.value })}
                    />
                  </label>
                  <label className={opt.input_product_id ? undefined : "mxspan"}>
                    Insumo a descontar (opcional)
                    <select
                      value={opt.input_product_id ?? ""}
                      onChange={(e) =>
                        updateOptionRow(idx, {
                          input_product_id: e.target.value ? e.target.value : null,
                        })
                      }
                    >
                      <option value="">Ninguno (sin receta)</option>
                      {products.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name} ({p.sku || "Sin SKU"})
                        </option>
                      ))}
                    </select>
                  </label>
                  {opt.input_product_id && (
                    <label>
                      Cantidad a descontar por unidad
                      <input
                        type="number"
                        step="0.0001"
                        min="0.0001"
                        placeholder="Ej. 30"
                        value={opt.input_qty ?? ""}
                        onChange={(e) => updateOptionRow(idx, { input_qty: e.target.value })}
                      />
                    </label>
                  )}
                </div>
              </div>
            ))}
          </div>
        )}
      </NxDialog>
    </NxPage>
  );
}
