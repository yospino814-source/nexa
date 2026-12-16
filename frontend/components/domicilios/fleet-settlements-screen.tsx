"use client";

import { useCallback, useEffect, useState } from "react";
import { Banknote, Bike, PauseCircle, PlayCircle, Plus, Power, RefreshCw } from "lucide-react";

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
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { formatCop, VEHICLE_LABEL } from "./status";

export function FleetSettlementsScreen() {
  const { branchId } = useSession();
  const [couriers, setCouriers] = useState<DeliveryCourier[]>([]);
  const [settlements, setSettlements] = useState<DeliverySettlement[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Modal nuevo domiciliario
  const [createOpen, setCreateOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [form, setForm] = useState({
    display_name: "", document_last4: "",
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
    Promise.all([deliveryApi.listCouriers(branchId), deliveryApi.listSettlements(branchId)])
      .then(([c, s]) => {
        if (cancelled) return;
        setCouriers(c);
        setSettlements(s);
        setError(null);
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
  }, [branchId, reloadKey]);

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
        display_name: "", document_last4: "",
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

  const diffPreview = preview ? Number(countedCash || 0) - Number(preview.expected_cash || 0) : 0;

  return (
    <div className="space-y-6 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-slate-900">Domiciliarios y recaudos</h1>
          <p className="text-sm text-slate-500">
            Administra tu flota, controla turnos activos y cuadra el dinero contraentrega (COD).
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => void loadAll()} disabled={loading}>
            <RefreshCw className={`mr-2 size-4 ${loading ? "animate-spin" : ""}`} />
            Actualizar
          </Button>
          <Button size="sm" onClick={() => { setEditing(null); setForm({
    display_name: "", document_last4: "",
    phone: "",
    vehicle_type: "MOTORCYCLE",
    vehicle_plate: "",
    commission_fixed: "0",
    commission_pct: "0",
  }); setCreateOpen(true); }}>
            <Plus className="mr-2 size-4" />
            Nuevo domiciliario
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      )}

      {/* Flota */}
      <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
        {couriers.length === 0 ? (
          <Card className="col-span-full p-8 text-center text-sm text-slate-500">
            Aún no tienes domiciliarios registrados en esta sede.
          </Card>
        ) : (
          couriers.map((c) => (
            <Card key={c.id} className="space-y-3 p-4">
              <div className="flex items-start justify-between gap-2">
                <div>
                  <h3 className="font-semibold text-slate-900">{c.display_name}</h3>
                  <p className="text-xs text-slate-500">
                    {VEHICLE_LABEL[c.vehicle_type] ?? c.vehicle_type}
                    {c.vehicle_plate ? ` · ${c.vehicle_plate}` : ""}
                    {c.phone ? ` · ${c.phone}` : ""}
                  </p>
                </div>
                <span
                  className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                    c.shift_status === "ACTIVE"
                      ? "bg-emerald-50 text-emerald-700"
                      : c.shift_status === "PAUSED"
                        ? "bg-amber-50 text-amber-700"
                        : "bg-slate-100 text-slate-600"
                  }`}
                >
                  {c.shift_status === "ACTIVE"
                    ? "En turno"
                    : c.shift_status === "PAUSED"
                      ? "Pausado"
                      : "Sin turno"}
                </span>
              </div>

              <div className="flex flex-wrap gap-3 rounded-lg bg-slate-50 px-3 py-2 text-xs text-slate-700">
                <span className="flex items-center gap-1">
                  <Bike className="size-3.5 text-slate-400" />
                  Activas: <strong>{c.active_jobs}</strong>
                </span>
                <span>
                  Comisión: <strong>{Number(c.commission_fixed) || Number(c.commission_pct) ? formatCop(c.commission_fixed) : "Tarifa de envío"}</strong>
                  {Number(c.commission_pct) > 0 ? ` + ${c.commission_pct}%` : ""}
                </span>
              </div>

              <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-2">
                <Button size="sm" variant="outline" onClick={() => {
                  setEditing(c.id);
                  setForm({display_name: c.display_name, document_last4: c.document_last4 ?? "", phone: c.phone ?? "",
                    vehicle_type: c.vehicle_type, vehicle_plate: c.vehicle_plate ?? "",
                    commission_fixed: c.commission_fixed, commission_pct: c.commission_pct});
                  setCreateOpen(true);
                }}>Editar</Button>
                <Button size="sm" variant="outline" disabled={!!c.shift_status || c.active_jobs > 0} onClick={async () => {
                  if (!branchId) return;
                  try {
                    await deliveryApi.updateCourier(c.id, {branch_id: branchId, active: !c.active});
                    loadAll();
                  } catch { setError("No se pudo actualizar el domiciliario."); }
                }}>{c.active ? "Desactivar" : "Reactivar"}</Button>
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
                <Button
                  size="sm"
                  className="ml-auto"
                  onClick={() => void openSettlement(c.id)}
                >
                  <Banknote className="mr-1.5 size-3.5" />
                  Cuadrar COD
                </Button>
              </div>
            </Card>
          ))
        )}
      </div>

      {/* Historial de liquidaciones */}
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
                    <td className="px-4 py-2.5 text-xs text-slate-500">
                      {new Date(s.closed_at).toLocaleString("es-CO")}
                    </td>
                    <td className="px-4 py-2.5 font-medium text-slate-900">{s.courier_name}</td>
                    <td className="px-4 py-2.5">{s.jobs_delivered}</td>
                    <td className="px-4 py-2.5">{formatCop(s.expected_cash)}</td>
                    <td className="px-4 py-2.5">{formatCop(s.counted_cash)}</td>
                    <td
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
                    <td className="px-4 py-2.5">{formatCop(s.commission_total)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </Card>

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
            <label className="block text-sm">Cédula (últimos 4 dígitos)
              <Input required pattern="[0-9]{4}" maxLength={4} inputMode="numeric" value={form.document_last4}
                onChange={e => setForm({...form, document_last4: e.target.value})} />
            </label>
            <p className="text-xs">Si ambas comisiones son cero, se paga la tarifa de envío cobrada.</p>
            {error && <p role="alert" className="text-rose-700">{error}</p>}
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Nombre *</label>
              <Input
                required
                maxLength={80} value={form.display_name}
                onChange={(e) => setForm({ ...form, display_name: e.target.value })}
                placeholder="Ej: Carlos Moto"
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Teléfono</label>
                <Input
                  minLength={5} maxLength={30} value={form.phone}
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
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Comisión fija
                </label>
                <Input
                  type="number"
                  min="0"
                  value={form.commission_fixed}
                  onChange={(e) => setForm({ ...form, commission_fixed: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  % del envío
                </label>
                <Input
                  type="number"
                  min="0"
                  max="100"
                  step="0.01" value={form.commission_pct}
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
                  <p className="font-semibold text-emerald-700">
                    {formatCop(preview.commission_total)}
                  </p>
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
                    diffPreview < 0
                      ? "text-rose-600"
                      : diffPreview > 0
                        ? "text-amber-600"
                        : "text-emerald-600"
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
                <input
                  type="checkbox"
                  checked={closeShift}
                  onChange={(e) => setCloseShift(e.target.checked)}
                />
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
