"use client";

import { useCallback, useEffect, useMemo, useState } from "react";
import {
  Bike,
  CheckCircle2,
  Clock,
  MapPin,
  Phone,
  Plus,
  RefreshCw,
  UserCheck,
  XCircle,
} from "lucide-react";

import {
  deliveryApi,
  type CourierRecommendation,
  type DeliveryJob,
  type DeliveryJobDetail,
  type DeliveryJobStatus,
  type DeliveryZone,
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
import { formatCop, JOB_STATUS_BADGE, JOB_STATUS_LABEL, VEHICLE_LABEL } from "./status";

type TabKey = "ALL" | "PENDING" | "ACTIVE" | "DONE" | "ISSUES";

const TABS: { key: TabKey; label: string }[] = [
  { key: "ALL", label: "Todos" },
  { key: "PENDING", label: "Por asignar" },
  { key: "ACTIVE", label: "En curso" },
  { key: "DONE", label: "Entregados" },
  { key: "ISSUES", label: "Incidencias" },
];

function matchesTab(status: DeliveryJobStatus, tab: TabKey): boolean {
  if (tab === "ALL") return true;
  if (tab === "PENDING") return status === "CREATED" || status === "WAITING_FOR_ASSIGNMENT";
  if (tab === "ACTIVE") {
    return (
      status === "ASSIGNED" ||
      status === "ACCEPTED" ||
      status === "PICKED_UP" ||
      status === "IN_TRANSIT" ||
      status === "ARRIVED"
    );
  }
  if (tab === "DONE") return status === "DELIVERED";
  return (
    status === "DELIVERY_FAILED" ||
    status === "RETURNING" ||
    status === "RETURNED_TO_STORE" ||
    status === "ON_HOLD" ||
    status === "CANCELLED"
  );
}

export function DispatchBoardScreen() {
  const { branchId } = useSession();
  const [jobs, setJobs] = useState<DeliveryJob[]>([]);
  const [zones, setZones] = useState<DeliveryZone[]>([]);
  const [recs, setRecs] = useState<CourierRecommendation[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [tab, setTab] = useState<TabKey>("ALL");
  const [search, setSearch] = useState("");

  // Modal nuevo domicilio
  const [createOpen, setCreateOpen] = useState(false);
  const [saving, setSaving] = useState(false);
  const [form, setForm] = useState({
    customer_name: "",
    customer_phone: "",
    address_text: "",
    neighborhood: "",
    address_reference: "",
    zone_id: "",
    order_total: "",
    cod_expected: "",
    source_channel: "WHATSAPP",
    instructions: "",
  });

  // Modal asignar domiciliario
  const [assignJob, setAssignJob] = useState<DeliveryJob | null>(null);

  // Modal detalle y timeline
  const [detail, setDetail] = useState<DeliveryJobDetail | null>(null);
  const [deliverModal, setDeliverModal] = useState<DeliveryJob | null>(null);
  const [deliverForm, setDeliverForm] = useState({
    proof_note: "",
    otp_code: "",
    cash_collected: "",
    change_given: "",
    tip_collected: "",
  });

  const [reloadKey, setReloadKey] = useState(0);
  const loadAll = useCallback(() => {
    setReloadKey((k) => k + 1);
  }, []);

  useEffect(() => {
    if (!branchId) return;
    let cancelled = false;
    Promise.all([
      deliveryApi.listJobs(branchId),
      deliveryApi.listZones(branchId),
      deliveryApi.recommendations(branchId),
    ])
      .then(([j, z, r]) => {
        if (cancelled) return;
        setJobs(j);
        setZones(z.filter((item) => item.active));
        setRecs(r);
        setError(null);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(e instanceof Error ? e.message : "No se pudo cargar el tablero de domicilios");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [branchId, reloadKey]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return jobs.filter((j) => {
      if (!matchesTab(j.status, tab)) return false;
      if (!q) return true;
      return (
        j.code.toLowerCase().includes(q) ||
        j.customer_name.toLowerCase().includes(q) ||
        j.address_text.toLowerCase().includes(q) ||
        (j.assigned_courier_name ?? "").toLowerCase().includes(q)
      );
    });
  }, [jobs, tab, search]);

  const kpis = useMemo(() => {
    const pending = jobs.filter(
      (j) => j.status === "CREATED" || j.status === "WAITING_FOR_ASSIGNMENT",
    ).length;
    const active = jobs.filter((j) =>
      ["ASSIGNED", "ACCEPTED", "PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(j.status),
    ).length;
    const delivered = jobs.filter((j) => j.status === "DELIVERED").length;
    const codPending = jobs
      .filter((j) => !["DELIVERED", "CANCELLED", "RETURNED_TO_STORE"].includes(j.status))
      .reduce((acc, j) => acc + Number(j.cod_expected || 0), 0);
    return { pending, active, delivered, codPending };
  }, [jobs]);

  async function handleCreate(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId) return;
    setSaving(true);
    setError(null);
    try {
      await deliveryApi.createJob({
        branch_id: branchId,
        source_channel: form.source_channel,
        customer_name: form.customer_name,
        customer_phone: form.customer_phone || undefined,
        address_text: form.address_text,
        neighborhood: form.neighborhood || undefined,
        address_reference: form.address_reference || undefined,
        zone_id: form.zone_id || null,
        order_total: form.order_total || "0",
        cod_expected: form.cod_expected || "0",
        instructions: form.instructions || undefined,
      });
      setCreateOpen(false);
      setForm({
        customer_name: "",
        customer_phone: "",
        address_text: "",
        neighborhood: "",
        address_reference: "",
        zone_id: "",
        order_total: "",
        cod_expected: "",
        source_channel: "WHATSAPP",
        instructions: "",
      });
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo crear el domicilio");
    } finally {
      setSaving(false);
    }
  }

  async function handleAssign(job: DeliveryJob, courierId: string, mode: "MANUAL" | "SUGGESTED") {
    if (!branchId) return;
    setError(null);
    try {
      await deliveryApi.assignJob(job.id, {
        branch_id: branchId,
        courier_id: courierId,
        mode,
        expected_version: job.version,
      });
      setAssignJob(null);
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo asignar el domiciliario");
    }
  }

  async function handleQuickTransition(job: DeliveryJob, toStatus: DeliveryJobStatus) {
    if (!branchId) return;
    setError(null);
    try {
      let note: string | undefined;
      if (toStatus === "CANCELLED" || toStatus === "DELIVERY_FAILED") {
        const promptText =
          toStatus === "CANCELLED" ? "Motivo de la cancelación:" : "Motivo de la incidencia:";
        const input = window.prompt(promptText);
        if (!input?.trim()) return;
        note = input.trim();
      }
      await deliveryApi.transitionJob(job.id, {
        branch_id: branchId,
        to_status: toStatus,
        note,
        expected_version: job.version,
      });
      await loadAll();
      if (detail?.job.id === job.id) {
        const refreshed = await deliveryApi.getJob(job.id, branchId);
        setDetail(refreshed);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo cambiar el estado");
    }
  }

  async function handleDeliverSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId || !deliverModal) return;
    setSaving(true);
    setError(null);
    try {
      await deliveryApi.transitionJob(deliverModal.id, {
        branch_id: branchId,
        to_status: "DELIVERED",
        proof_note: deliverForm.proof_note || undefined,
        otp_code: deliverForm.otp_code || undefined,
        cash_collected: deliverForm.cash_collected || undefined,
        change_given: deliverForm.change_given || undefined,
        tip_collected: deliverForm.tip_collected || undefined,
        expected_version: deliverModal.version,
      });
      setDeliverModal(null);
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo cerrar la entrega");
    } finally {
      setSaving(false);
    }
  }

  async function openDetail(job: DeliveryJob) {
    if (!branchId) return;
    try {
      const d = await deliveryApi.getJob(job.id, branchId);
      setDetail(d);
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo cargar el detalle");
    }
  }

  return (
    <div className="space-y-6 p-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-semibold text-slate-900">Tablero de despacho</h1>
          <p className="text-sm text-slate-500">
            Creá entregas, asigná domiciliarios disponibles y seguí cada pedido hasta su recaudo.
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Button variant="outline" size="sm" onClick={() => void loadAll()} disabled={loading}>
            <RefreshCw className={`mr-2 size-4 ${loading ? "animate-spin" : ""}`} />
            Actualizar
          </Button>
          <Button size="sm" onClick={() => setCreateOpen(true)}>
            <Plus className="mr-2 size-4" />
            Nuevo domicilio
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      )}

      {/* KPIs */}
      <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <Card className="p-4">
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">Por asignar</p>
          <p className="mt-1 text-2xl font-bold text-amber-600">{kpis.pending}</p>
        </Card>
        <Card className="p-4">
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">En curso</p>
          <p className="mt-1 text-2xl font-bold text-indigo-600">{kpis.active}</p>
        </Card>
        <Card className="p-4">
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">Entregados</p>
          <p className="mt-1 text-2xl font-bold text-emerald-600">{kpis.delivered}</p>
        </Card>
        <Card className="p-4">
          <p className="text-xs font-medium uppercase tracking-wide text-slate-500">
            Contraentrega activo
          </p>
          <p className="mt-1 text-2xl font-bold text-slate-900">{formatCop(kpis.codPending)}</p>
        </Card>
      </div>

      {/* Filtros */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex flex-wrap gap-1.5">
          {TABS.map((t) => (
            <button
              key={t.key}
              type="button"
              onClick={() => setTab(t.key)}
              className={`rounded-lg px-3 py-1.5 text-sm font-medium transition ${
                tab === t.key
                  ? "bg-slate-900 text-white"
                  : "bg-white text-slate-600 hover:bg-slate-100 border border-slate-200"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
        <Input
          placeholder="Buscar por código, cliente, dirección o repartidor..."
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          className="w-full sm:w-72"
        />
      </div>

      {/* Lista de entregas */}
      {loading && jobs.length === 0 ? (
        <Card className="p-8 text-center text-sm text-slate-500">Cargando domicilios...</Card>
      ) : filtered.length === 0 ? (
        <Card className="p-8 text-center text-sm text-slate-500">
          No hay domicilios en esta vista. Creá uno nuevo con el botón superior.
        </Card>
      ) : (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {filtered.map((job) => (
            <Card key={job.id} className="flex flex-col justify-between gap-3 p-4">
              <div className="space-y-2">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <span className="font-mono text-xs font-semibold text-slate-500">
                      {job.code} · {job.source_channel}
                    </span>
                    <h3 className="text-base font-semibold text-slate-900">{job.customer_name}</h3>
                  </div>
                  <span
                    className={`rounded-full border px-2.5 py-0.5 text-xs font-medium ${JOB_STATUS_BADGE[job.status]}`}
                  >
                    {JOB_STATUS_LABEL[job.status]}
                  </span>
                </div>

                <div className="space-y-1 text-sm text-slate-600">
                  <p className="flex items-start gap-1.5">
                    <MapPin className="mt-0.5 size-4 shrink-0 text-slate-400" />
                    <span>
                      {job.address_text}
                      {job.neighborhood ? ` · ${job.neighborhood}` : ""}
                      {job.zone_name ? ` (${job.zone_name})` : ""}
                    </span>
                  </p>
                  {job.customer_phone && (
                    <p className="flex items-center gap-1.5">
                      <Phone className="size-3.5 text-slate-400" />
                      <span>{job.customer_phone}</span>
                    </p>
                  )}
                  <p className="flex items-center gap-1.5">
                    <Bike className="size-3.5 text-slate-400" />
                    <span>
                      {job.assigned_courier_name ? (
                        <strong>{job.assigned_courier_name}</strong>
                      ) : (
                        <span className="text-amber-600">Sin domiciliario asignado</span>
                      )}
                    </span>
                  </p>
                </div>

                <div className="flex flex-wrap gap-3 rounded-lg bg-slate-50 px-3 py-2 text-xs text-slate-700">
                  <span>
                    Pedido: <strong>{formatCop(job.order_total)}</strong>
                  </span>
                  <span>
                    Envío: <strong>{formatCop(job.delivery_fee)}</strong>
                  </span>
                  <span>
                    COD: <strong>{formatCop(job.cod_expected)}</strong>
                  </span>
                </div>
              </div>

              <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-3">
                {["WAITING_FOR_ASSIGNMENT", "ASSIGNED", "ACCEPTED", "ON_HOLD"].includes(
                  job.status,
                ) && (
                  <Button
                    size="sm"
                    variant="default"
                    onClick={() => setAssignJob(job)}
                  >
                    <UserCheck className="mr-1.5 size-3.5" />
                    {job.assigned_courier_id ? "Reasignar" : "Asignar"}
                  </Button>
                )}

                {job.status === "ASSIGNED" && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => void handleQuickTransition(job, "ACCEPTED")}
                  >
                    Aceptar
                  </Button>
                )}
                {job.status === "ACCEPTED" && (
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => void handleQuickTransition(job, "PICKED_UP")}
                  >
                    Recogido
                  </Button>
                )}
                {["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(job.status) && (
                  <Button
                    size="sm"
                    className="bg-emerald-600 hover:bg-emerald-700 text-white"
                    onClick={() => {
                      setDeliverModal(job);
                      setDeliverForm({
                        proof_note: "",
                        otp_code: "",
                        cash_collected: Number(job.cod_expected) > 0 ? String(job.cod_expected) : "",
                        change_given: "",
                        tip_collected: "",
                      });
                    }}
                  >
                    <CheckCircle2 className="mr-1.5 size-3.5" />
                    Entregar
                  </Button>
                )}

                {!["DELIVERED", "CANCELLED", "RETURNED_TO_STORE"].includes(job.status) && (
                  <Button
                    size="sm"
                    variant="ghost"
                    className="text-rose-600 hover:text-rose-700"
                    onClick={() =>
                      void handleQuickTransition(
                        job,
                        ["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(job.status)
                          ? "DELIVERY_FAILED"
                          : "CANCELLED",
                      )
                    }
                  >
                    <XCircle className="mr-1 size-3.5" />
                    {["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(job.status)
                      ? "Incidencia"
                      : "Cancelar"}
                  </Button>
                )}

                <Button
                  size="sm"
                  variant="ghost"
                  className="ml-auto"
                  onClick={() => void openDetail(job)}
                >
                  <Clock className="mr-1 size-3.5" />
                  Detalle
                </Button>
              </div>
            </Card>
          ))}
        </div>
      )}

      {/* Modal crear domicilio */}
      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>Nuevo domicilio</DialogTitle>
            <DialogDescription>
              La tarifa de envío se calcula automáticamente en el servidor según la zona elegida.
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={handleCreate} className="space-y-3">
            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Cliente *</label>
                <Input
                  required
                  value={form.customer_name}
                  onChange={(e) => setForm({ ...form, customer_name: e.target.value })}
                  placeholder="Nombre del cliente"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Teléfono</label>
                <Input
                  value={form.customer_phone}
                  onChange={(e) => setForm({ ...form, customer_phone: e.target.value })}
                  placeholder="3001234567"
                />
              </div>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Dirección *</label>
              <Input
                required
                value={form.address_text}
                onChange={(e) => setForm({ ...form, address_text: e.target.value })}
                placeholder="Cra 7 # 12-34 Apto 301"
              />
            </div>

            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Barrio</label>
                <Input
                  value={form.neighborhood}
                  onChange={(e) => setForm({ ...form, neighborhood: e.target.value })}
                  placeholder="Centro"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Zona de tarifa
                </label>
                <select
                  className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                  value={form.zone_id}
                  onChange={(e) => setForm({ ...form, zone_id: e.target.value })}
                >
                  <option value="">Tarifa por defecto de sede</option>
                  {zones.map((z) => (
                    <option key={z.id} value={z.id}>
                      {z.name} ({formatCop(z.fee)})
                    </option>
                  ))}
                </select>
              </div>
            </div>

            <div className="grid gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Valor pedido
                </label>
                <Input
                  type="number"
                  min="0"
                  value={form.order_total}
                  onChange={(e) => setForm({ ...form, order_total: e.target.value })}
                  placeholder="25000"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Contraentrega (COD)
                </label>
                <Input
                  type="number"
                  min="0"
                  value={form.cod_expected}
                  onChange={(e) => setForm({ ...form, cod_expected: e.target.value })}
                  placeholder="0 si ya pagó"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Canal</label>
                <select
                  className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                  value={form.source_channel}
                  onChange={(e) => setForm({ ...form, source_channel: e.target.value })}
                >
                  <option value="WHATSAPP">WhatsApp</option>
                  <option value="POS">POS</option>
                  <option value="PHONE">Teléfono</option>
                  <option value="WEB">Web</option>
                  <option value="MANUAL">Manual</option>
                </select>
              </div>
            </div>

            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                Referencia / instrucciones
              </label>
              <Input
                value={form.instructions}
                onChange={(e) => setForm({ ...form, instructions: e.target.value })}
                placeholder="Llamar al llegar a portería"
              />
            </div>

            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={() => setCreateOpen(false)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={saving}>
                {saving ? "Guardando..." : "Crear domicilio"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>

      {/* Modal asignar domiciliario */}
      <Dialog open={Boolean(assignJob)} onOpenChange={(o) => !o && setAssignJob(null)}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>Asignar domiciliario · {assignJob?.code}</DialogTitle>
            <DialogDescription>
              Ordenados por menor carga activa entre quienes tienen turno abierto en esta sede.
            </DialogDescription>
          </DialogHeader>
          {recs.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">
              No hay domiciliarios con turno activo en esta sede. Abrí un turno en{" "}
              <strong>Domiciliarios y recaudos</strong>.
            </p>
          ) : (
            <div className="space-y-2">
              {recs.map((r, idx) => (
                <div
                  key={r.courier_id}
                  className="flex items-center justify-between rounded-lg border border-slate-200 p-3"
                >
                  <div>
                    <p className="font-medium text-slate-900">
                      {r.display_name}{" "}
                      {idx === 0 && r.available && (
                        <span className="ml-1 rounded bg-emerald-100 px-1.5 py-0.5 text-[11px] text-emerald-800">
                          Sugerido
                        </span>
                      )}
                    </p>
                    <p className="text-xs text-slate-500">
                      {VEHICLE_LABEL[r.vehicle_type] ?? r.vehicle_type} · {r.active_jobs}/
                      {r.max_open_deliveries} entregas activas
                    </p>
                  </div>
                  <Button
                    size="sm"
                    disabled={!r.available || !assignJob}
                    onClick={() =>
                      assignJob &&
                      void handleAssign(assignJob, r.courier_id, idx === 0 ? "SUGGESTED" : "MANUAL")
                    }
                  >
                    Asignar
                  </Button>
                </div>
              ))}
            </div>
          )}
        </DialogContent>
      </Dialog>

      {/* Modal confirmar entrega + recaudo COD */}
      <Dialog open={Boolean(deliverModal)} onOpenChange={(o) => !o && setDeliverModal(null)}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>Confirmar entrega · {deliverModal?.code}</DialogTitle>
            <DialogDescription>
              Registrá quién recibió y el dinero contraentrega cobrado (si aplica).
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={handleDeliverSubmit} className="space-y-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                Nota / quién recibe
              </label>
              <Input
                value={deliverForm.proof_note}
                onChange={(e) => setDeliverForm({ ...deliverForm, proof_note: e.target.value })}
                placeholder="Ej: Recibió en portería"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                PIN OTP (solo si tu sede lo exige)
              </label>
              <Input
                value={deliverForm.otp_code}
                onChange={(e) => setDeliverForm({ ...deliverForm, otp_code: e.target.value })}
                placeholder="4 dígitos"
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Recibido ($)
                </label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.cash_collected}
                  onChange={(e) =>
                    setDeliverForm({ ...deliverForm, cash_collected: e.target.value })
                  }
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Vueltos ($)
                </label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.change_given}
                  onChange={(e) => setDeliverForm({ ...deliverForm, change_given: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">
                  Propina ($)
                </label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.tip_collected}
                  onChange={(e) =>
                    setDeliverForm({ ...deliverForm, tip_collected: e.target.value })
                  }
                />
              </div>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={() => setDeliverModal(null)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={saving}>
                {saving ? "Guardando..." : "Marcar entregado"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>

      {/* Modal detalle y timeline */}
      <Dialog open={Boolean(detail)} onOpenChange={(o) => !o && setDetail(null)}>
        <DialogContent className="max-w-lg">
          <DialogHeader>
            <DialogTitle>
              {detail?.job.code} · {detail?.job.customer_name}
            </DialogTitle>
            <DialogDescription>{detail?.job.address_text}</DialogDescription>
          </DialogHeader>
          {detail && (
            <div className="space-y-4">
              <div>
                <h4 className="mb-2 text-xs font-semibold uppercase tracking-wide text-slate-500">
                  Bitácora de estados
                </h4>
                <ol className="space-y-2 border-l-2 border-slate-200 pl-3 text-sm">
                  {detail.events.map((ev) => (
                    <li key={ev.id}>
                      <span className="font-medium text-slate-900">
                        {JOB_STATUS_LABEL[ev.to_status as DeliveryJobStatus] ?? ev.to_status}
                      </span>
                      <span className="ml-2 text-xs text-slate-400">
                        {new Date(ev.occurred_at).toLocaleString("es-CO")}
                      </span>
                      {ev.note && <p className="text-xs text-slate-600">{ev.note}</p>}
                    </li>
                  ))}
                </ol>
              </div>
              {detail.proofs.length > 0 && (
                <div>
                  <h4 className="mb-1 text-xs font-semibold uppercase tracking-wide text-slate-500">
                    Pruebas de entrega
                  </h4>
                  {detail.proofs.map((p) => (
                    <p key={p.id} className="text-sm text-slate-700">
                      <strong>{p.proof_type}</strong>
                      {p.otp_verified ? " (OTP verificado)" : ""}
                      {p.note ? ` · ${p.note}` : ""}
                    </p>
                  ))}
                </div>
              )}
            </div>
          )}
        </DialogContent>
      </Dialog>
    </div>
  );
}
