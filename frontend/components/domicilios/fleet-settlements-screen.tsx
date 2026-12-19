"use client";

import { useCallback, useEffect, useState } from "react";
import "./delivery-layout.css";
import Link from "next/link";
import {
  Users, Truck, Search,
  Coins,
  ChevronDown,
  Banknote,
  Bike,
  PauseCircle,
  PlayCircle,
  Plus,
  Power,
  RefreshCw,
} from "lucide-react";

import {
  deliveryApi,
  type DeliveryCourier,
  type DeliverySettlement,
  type SettlementPreview,
} from "@/lib/api/delivery";
import { useSession } from "@/lib/stores/session";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { formatCop, VEHICLE_LABEL } from "./status";

export function FleetSettlementsScreen() {
  const branchId = useSession(s=>s.branchId);
  return <FleetByBranch key={branchId} />;
}

function FleetByBranch() {
  const { branchId, can } = useSession();
  const cash = can("delivery:cash");
  const [history, showHistory] = useState(false);
  const [query, search] = useState("");
  const [filter, select] = useState("");
  const [expanded, expand] = useState("");
  const [balances, update] = useState<Record<string, number>>({});
  function status(c: DeliveryCourier) {
    if (!c.active) return "Inactivo";
    if (c.shift_status === "PAUSED") return "Pausado";
    if (c.active_jobs) return "En ruta";
    return c.shift_status === "ACTIVE" ? "Disponible" : "Fuera de turno";
  }
  function amount(id: string) {
    return balances[id] === undefined ? "—" : formatCop(balances[id]);
  }

  const [couriers, setCouriers] = useState<DeliveryCourier[]>([]);
  const [settlements, setSettlements] = useState<DeliverySettlement[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Modal nuevo domiciliario
  const [createOpen, setCreateOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [form, setForm] = useState({
    display_name: "",
    document_last4: "",
    phone: "",
    vehicle_type: "MOTORCYCLE",
    vehicle_plate: "",
    commission_fixed: "0",
    commission_pct: "0",
  });

  // Modal liquidación COD
  const [preview, setPreview] = useState<SettlementPreview | null>(null);
  const [countedCash, setCountedCash] = useState("");
  const [settleNote, setSettleNote] = useState("");
  const [closeShift, setCloseShift] = useState(true);

  const [reloadKey, setReloadKey] = useState(0);
  const loadAll = useCallback(() => {
    setReloadKey((k) => k + 1);
  }, []);

  useEffect(() => {
    if (!branchId) return;
    let cancelled = false;
    Promise.all([
      deliveryApi.listCouriers(branchId),
      cash ? deliveryApi.listSettlements(branchId) : Promise.resolve([]),
    ])
      .then(async ([c, s]) => {
        if (cancelled) return;
        setCouriers(c);
        setSettlements(s);
        setError(null);
        update({});
        setLoading(false);
        if (!cash) return;
        const values: Record<string, number> = {};
        for (let i = 0; i < c.length && !cancelled; i += 4) {
          await Promise.all(
            c.slice(i, i + 4).map(async (courier) => {
              try {
                const info = await deliveryApi.settlementPreview(courier.id, branchId);
                values[courier.id] = Number(info.expected_cash);
              } catch {
                /* A missing balance stays unknown. */
              }
            }),
          );
          if (!cancelled) update({ ...values });
        }
      })
      .catch((e) => {
        if (cancelled) return;
        setError(e instanceof Error ? e.message : "No se pudo cargar la flota");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [branchId, reloadKey, cash]);

  async function handleCreateCourier(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId) return;
    setSaving(true);
    setError(null);
    try {
      const payload = {
        branch_id: branchId,
        display_name: form.display_name,
        document_last4: form.document_last4,
        phone: form.phone || "",
        vehicle_type: form.vehicle_type,
        vehicle_plate: form.vehicle_plate || "",
        commission_fixed: form.commission_fixed || "0",
        commission_pct: form.commission_pct || "0",
      };
      if (editing) await deliveryApi.updateCourier(editing, payload);
      else await deliveryApi.createCourier(payload);
      setCreateOpen(false);
      setForm({
        display_name: "",
        document_last4: "",
        phone: "",
        vehicle_type: "MOTORCYCLE",
        vehicle_plate: "",
        commission_fixed: "0",
        commission_pct: "0",
      });
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo crear el domiciliario");
    } finally {
      setSaving(false);
    }
  }

  async function handleShift(courierId: string, action: "START" | "PAUSE" | "RESUME" | "CLOSE") {
    if (!branchId) return;
    setError(null);
    try {
      await deliveryApi.manageShift(courierId, { branch_id: branchId, action });
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo actualizar el turno");
    }
  }

  async function openSettlement(courierId: string) {
    if (!branchId) return;
    setError(null);
    try {
      const p = await deliveryApi.settlementPreview(courierId, branchId);
      setPreview(p);
      setCountedCash(String(p.expected_cash));
      setSettleNote("");
      setCloseShift(true);
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo calcular el recaudo");
    }
  }

  async function handleCreateSettlement(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId || !preview) return;
    setSaving(true);
    setError(null);
    try {
      await deliveryApi.createSettlement({
        branch_id: branchId,
        courier_id: preview.courier_id,
        counted_cash: countedCash || "0",
        note: settleNote || "",
        close_shift: closeShift,
      });
      setPreview(null);
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo cerrar la liquidación");
    } finally {
      setSaving(false);
    }
  }

  const visible = couriers.filter(
    (c) =>
      (!filter || status(c) === filter) &&
      [c.display_name, c.phone, c.vehicle_plate].some((v) =>
        v?.toLowerCase().includes(query.toLowerCase().trim()),
      ),
  );
  const total = couriers.every((c) => balances[c.id] !== undefined)
    ? formatCop(couriers.reduce((sum, c) => sum + balances[c.id], 0))
    : "—";
  const diffPreview = preview ? Number(countedCash || 0) - Number(preview.expected_cash || 0) : 0;

  return (
    <div className="dx">
      <div className="dx-head">
        <h1>Domiciliarios y recaudos</h1>
        <Link href="/domicilios/repartidor"><Truck size={17}/>Mis entregas</Link>
        <div className="flex items-center gap-2">
          <Button aria-label="Actualizar" title="Actualizar" variant="outline" size="sm" onClick={() => void loadAll()} disabled={loading}>
            <RefreshCw className={`size-4 ${loading ? "animate-spin" : ""}`} />
          </Button>
          <Button
            size="sm"
            disabled={!can("delivery:manage")}
            onClick={() => {
              setEditing(null);
              setForm({
                display_name: "",
                document_last4: "",
                phone: "",
                vehicle_type: "MOTORCYCLE",
                vehicle_plate: "",
                commission_fixed: "0",
                commission_pct: "0",
              });
              setCreateOpen(true);
            }}
          >
            <Plus className="mr-2 size-4" />
            Agregar
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">{error}</div>
      )}

      <div className="dx-stats">
        <div>
          <Users />
          <span>
            En turno<b>{loading ? "—" : couriers.filter((c) => c.shift_status === "ACTIVE").length}</b>
          </span>
        </div>
        <div>
          <Bike />
          <span>
            Entregas activas<b>{loading ? "—" : couriers.reduce((n, c) => n + c.active_jobs, 0)}</b>
          </span>
        </div>
        {cash && (
          <div>
            <Coins />
            <span>
              Por entregar<b>{loading || error ? "—" : total}</b>
            </span>
          </div>
        )}
      </div>
      <section className="dx-box">
        <div className="dx-tabs">
          <button aria-pressed={!history} onClick={() => showHistory(false)}>
            Domiciliarios
          </button>
          {cash && (
            <button aria-pressed={history} onClick={() => showHistory(true)}>
              Historial de recaudos
            </button>
          )}
        </div>
        {!history || !cash ? (
          <>
            <div className="dx-tools">
              <label className="dx-search"><Search size={18}/><input
                type="search"
                aria-label="Buscar domiciliario"
                placeholder="Buscar por nombre, celular o placa"
                value={query}
                onChange={(e) => search(e.target.value)}
              />
              </label><select aria-label="Estado" value={filter} onChange={(e) => select(e.target.value)}>
                <option value="">Todos los estados</option>
                {["Disponible", "En ruta", "Pausado", "Fuera de turno", "Inactivo"].map((t) => (
                  <option key={t}>{t}</option>
                ))}
              </select>
            </div>
            <div className="dx-row dx-label">
              <span>Domiciliario</span>
              <span>Estado</span>
              <span>Activas</span>
              <span>{cash ? "Por entregar" : "Vehículo"}</span>
              <span>Acciones</span>
            </div>
            {!visible.length && (
              <div className="dx-empty">
                <Bike size={31} />
                <strong>
                  {loading
                    ? "Cargando equipo…"
                    : error
                      ? "No se pudo cargar el equipo"
                      : couriers.length
                        ? "Sin coincidencias"
                        : "Agrega tu primer domiciliario"}
                </strong>
                {!couriers.length && !loading && !error && (
                  <span>Usa Agregar para registrar un repartidor propio o externo.</span>
                )}
              </div>
            )}
            {visible.map((c) => (
              <div key={c.id} className="dx-person">
                <div className="dx-row">
                  <div className="dx-name">
                    <i>
                      {c.display_name
                        .trim()
                        .split(/\s+/)
                        .slice(0, 2)
                        .map((v) => v[0])
                        .join("")
                        .toUpperCase()}
                    </i>
                    <span>
                      <b>{c.display_name}</b>
                      <small>
                        {VEHICLE_LABEL[c.vehicle_type]} {c.vehicle_plate}
                      </small>
                    </span>
                  </div>
                  <span className="dx-pill" data-state={status(c)}>
                    {status(c)}
                  </span>
                  <span>
                    <span className="dx-mobile">Activas · </span>
                    {c.active_jobs}
                  </span>
                  <b>
                    <span className="dx-mobile">{cash ? "Por entregar · " : ""}</span>
                    {cash ? amount(c.id) : VEHICLE_LABEL[c.vehicle_type]}
                  </b>
                  <div className="dx-actions">
                    {cash && (
                      <Button
                        size="sm"
                        variant={balances[c.id] > 0 ? "default" : "outline"}
                        onClick={() => void openSettlement(c.id)}
                      >
                        {balances[c.id] > 0 ? "Recibir dinero" : "Revisar"}
                      </Button>
                    )}
                    <button
                      aria-expanded={expanded === c.id}
                      aria-label={"Gestionar " + c.display_name}
                      onClick={() => expand(expanded === c.id ? "" : c.id)}
                    >
                      <ChevronDown size={18} />
                    </button>
                  </div>
                </div>
                {expanded === c.id && (
                  <div className="dx-more">
                    <p>
                      {c.phone} · Comisión:{" "}
                      {Number(c.commission_fixed) || Number(c.commission_pct)
                        ? formatCop(c.commission_fixed) + " + " + Number(c.commission_pct) + "%"
                        : "Tarifa de envío"}
                    </p>
                    <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-2">
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => {
                          setEditing(c.id);
                          setForm({
                            display_name: c.display_name,
                            document_last4: c.document_last4 ?? "",
                            phone: c.phone ?? "",
                            vehicle_type: c.vehicle_type,
                            vehicle_plate: c.vehicle_plate ?? "",
                            commission_fixed: c.commission_fixed,
                            commission_pct: c.commission_pct,
                          });
                          setCreateOpen(true);
                        }}
                      >
                        Editar
                      </Button>
                      <Button
                        size="sm"
                        variant="outline"
                        disabled={!!c.shift_status || c.active_jobs > 0}
                        onClick={async () => {
                          if (!branchId) return;
                          try {
                            await deliveryApi.updateCourier(c.id, { branch_id: branchId, active: !c.active });
                            loadAll();
                          } catch {
                            setError("No se pudo actualizar el domiciliario.");
                          }
                        }}
                      >
                        {c.active ? "Desactivar" : "Reactivar"}
                      </Button>
                      {c.active && !c.shift_status && (
                        <Button size="sm" variant="outline" onClick={() => void handleShift(c.id, "START")}>
                          <PlayCircle className="mr-1 size-3.5" />
                          Abrir turno
                        </Button>
                      )}
                      {c.shift_status === "ACTIVE" && (
                        <Button size="sm" variant="outline" onClick={() => void handleShift(c.id, "PAUSE")}>
                          <PauseCircle className="mr-1 size-3.5" />
                          Pausar
                        </Button>
                      )}
                      {c.shift_status === "PAUSED" && (
                        <Button size="sm" variant="outline" onClick={() => void handleShift(c.id, "RESUME")}>
                          <PlayCircle className="mr-1 size-3.5" />
                          Reanudar
                        </Button>
                      )}
                      {c.shift_status && (
                        <Button
                          size="sm"
                          variant="ghost"
                          className="text-rose-600"
                          onClick={() => void handleShift(c.id, "CLOSE")}
                        >
                          <Power className="mr-1 size-3.5" />
                          Cerrar
                        </Button>
                      )}
                    </div>
                  </div>
                )}
              </div>
            ))}
          </>
        ) : (
          <Card className="overflow-hidden">
            <div className="border-b border-slate-100 px-4 py-3">
              <h2 className="text-sm font-semibold text-slate-900">Últimos cierres de recaudo</h2>
            </div>
            {settlements.length === 0 ? (
              <p className="p-6 text-center text-sm text-slate-500">
                Todavía no hay cierres de recaudo registrados.
              </p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full text-left text-sm">
                  <thead className="bg-slate-50 text-xs uppercase text-slate-500">
                    <tr>
                      <th className="px-4 py-2.5">Fecha</th>
                      <th className="px-4 py-2.5">Domiciliario</th>
                      <th className="px-4 py-2.5">Entregas</th>
                      <th className="px-4 py-2.5">Esperado</th>
                      <th className="px-4 py-2.5">Contado</th>
                      <th className="px-4 py-2.5">Diferencia</th>
                      <th className="px-4 py-2.5">Comisión</th>
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-slate-100">
                    {settlements.map((s) => (
                      <tr key={s.id}>
                        <td data-label="Fecha" className="px-4 py-2.5 text-xs text-slate-500">
                          {new Date(s.closed_at).toLocaleString("es-CO")}
                        </td>
                        <td data-label="Domiciliario" className="px-4 py-2.5 font-medium text-slate-900">{s.courier_name}</td>
                        <td data-label="Entregas" className="px-4 py-2.5">{s.jobs_delivered}</td>
                        <td data-label="Esperado" className="px-4 py-2.5">{formatCop(s.expected_cash)}</td>
                        <td data-label="Contado" className="px-4 py-2.5">{formatCop(s.counted_cash)}</td>
                        <td data-label="Diferencia"
                          className={`px-4 py-2.5 font-medium ${
                            Number(s.difference) < 0
                              ? "text-rose-600"
                              : Number(s.difference) > 0
                                ? "text-amber-600"
                                : "text-emerald-600"
                          }`}
                        >
                          {formatCop(s.difference)}
                        </td>
                        <td data-label="Comisión" className="px-4 py-2.5">{formatCop(s.commission_total)}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            )}
          </Card>
        )}
      </section>
      {!history && cash && settlements[0] && (
        <button className="dx-last" onClick={() => showHistory(true)}>
          <Banknote />
          Último recaudo · {settlements[0].courier_name} ·{" "}
          {new Date(settlements[0].closed_at).toLocaleString("es-CO")}{" "}
          <b>{formatCop(settlements[0].counted_cash)}</b>
        </button>
      )}
      {/* Modal crear domiciliario */}
      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>{editing ? "Editar domiciliario" : "Nuevo domiciliario"}</DialogTitle>
            <DialogDescription>
              Registra un repartidor propio o externo autorizado para esta sede.
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={handleCreateCourier} className="space-y-3">
            <label className="block text-sm">
              Cédula (últimos 4 dígitos)
              <Input
                required
                pattern="[0-9]{4}"
                maxLength={4}
                inputMode="numeric"
                value={form.document_last4}
                onChange={(e) => setForm({ ...form, document_last4: e.target.value })}
              />
            </label>
            <p className="text-xs">Si ambas comisiones son cero, se paga la tarifa de envío cobrada.</p>
            {error && (
              <p role="alert" className="text-rose-700">
                {error}
              </p>
            )}
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Nombre *</label>
              <Input
                required
                maxLength={80}
                value={form.display_name}
                onChange={(e) => setForm({ ...form, display_name: e.target.value })}
                placeholder="Ej: Carlos Moto"
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Teléfono</label>
                <Input
                  minLength={5}
                  maxLength={30}
                  value={form.phone}
                  onChange={(e) => setForm({ ...form, phone: e.target.value })}
                  placeholder="3001234567"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Vehículo</label>
                <select
                  className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                  value={form.vehicle_type}
                  onChange={(e) => setForm({ ...form, vehicle_type: e.target.value })}
                >
                  <option value="MOTORCYCLE">Moto</option>
                  <option value="BICYCLE">Bicicleta</option>
                  <option value="CAR">Carro</option>
                  <option value="WALKING">A pie</option>
                  <option value="OTHER">Otro</option>
                </select>
              </div>
            </div>
            <div className="grid gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Placa</label>
                <Input
                  value={form.vehicle_plate}
                  onChange={(e) => setForm({ ...form, vehicle_plate: e.target.value })}
                  placeholder="ABC12D"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Comisión fija</label>
                <Input
                  type="number"
                  min="0"
                  value={form.commission_fixed}
                  onChange={(e) => setForm({ ...form, commission_fixed: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">% del envío</label>
                <Input
                  type="number"
                  min="0"
                  max="100"
                  step="0.01"
                  value={form.commission_pct}
                  onChange={(e) => setForm({ ...form, commission_pct: e.target.value })}
                />
              </div>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={() => setCreateOpen(false)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={saving}>
                {saving ? "Guardando..." : "Guardar"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>

      {/* Modal cierre de recaudo */}
      <Dialog open={Boolean(preview)} onOpenChange={(o) => !o && setPreview(null)}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>Cuadrar recaudo · {preview?.courier_name}</DialogTitle>
            <DialogDescription>
              Verifica el efectivo que entrega el domiciliario frente a lo cobrado en sus entregas.
            </DialogDescription>
          </DialogHeader>
          {preview && (
            <form onSubmit={handleCreateSettlement} className="space-y-3">
              <div className="grid grid-cols-2 gap-2 rounded-lg bg-slate-50 p-3 text-sm">
                <div>
                  <p className="text-xs text-slate-500">Entregas completadas</p>
                  <p className="font-semibold">{preview.jobs_delivered}</p>
                </div>
                <div>
                  <p className="text-xs text-slate-500">Efectivo esperado</p>
                  <p className="font-semibold text-slate-900">{formatCop(preview.expected_cash)}</p>
                </div>
                <div>
                  <p className="text-xs text-slate-500">Propinas</p>
                  <p className="font-semibold">{formatCop(preview.tips_total)}</p>
                </div>
                <div>
                  <p className="text-xs text-slate-500">Comisión calculada</p>
                  <p className="font-semibold text-emerald-700">{formatCop(preview.commission_total)}</p>
                </div>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Efectivo contado recibido ($)
                </label>
                <Input
                  type="number"
                  required
                  value={countedCash}
                  onChange={(e) => setCountedCash(e.target.value)}
                />
                <p
                  className={`mt-1 text-xs font-medium ${
                    diffPreview < 0 ? "text-rose-600" : diffPreview > 0 ? "text-amber-600" : "text-emerald-600"
                  }`}
                >
                  Diferencia: {formatCop(diffPreview)}
                </p>
              </div>

              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Observación</label>
                <Input
                  value={settleNote}
                  onChange={(e) => setSettleNote(e.target.value)}
                  placeholder="Ej: Cuadre de turno tarde"
                />
              </div>

              <label className="flex items-center gap-2 text-sm text-slate-700">
                <input type="checkbox" checked={closeShift} onChange={(e) => setCloseShift(e.target.checked)} />
                Cerrar también el turno activo del domiciliario
              </label>

              <div className="flex justify-end gap-2 pt-2">
                <Button type="button" variant="outline" onClick={() => setPreview(null)}>
                  Cancelar
                </Button>
                <Button type="submit" disabled={saving}>
                  {saving ? "Cerrando..." : "Confirmar cierre"}
                </Button>
              </div>
            </form>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
