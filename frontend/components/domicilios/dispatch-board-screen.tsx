"use client";
import "./delivery-layout.css";
import Link from "next/link";
import { RouteButton } from "./route-button";
import { deliveryPrice } from "@/lib/delivery-price";

import { useCallback, useEffect, useMemo, useState } from "react";
import { Bike, CheckCircle2, Clock, MapPin, Phone, Plus, RefreshCw, UserCheck, XCircle } from "lucide-react";

import {
  deliveryApi,
  type CourierRecommendation,
  type DeliveryJob,
  type DeliveryJobDetail,
  type DeliveryJobStatus,
  type DeliverySettings,
  type DeliveryZone,
} from "@/lib/api/delivery";
import { useSession } from "@/lib/stores/session";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { CashSummary, difference, movementCash } from "./cash";
import { formatCop, JOB_STATUS_BADGE, JOB_STATUS_LABEL, VEHICLE_LABEL } from "./status";

const lanes = ["Por asignar", "Asignados", "En camino", "Incidencias", "Finalizados"];
function stage(status: DeliveryJobStatus) {
  if (["CREATED", "WAITING_FOR_ASSIGNMENT"].includes(status)) return 0;
  if (["ASSIGNED", "ACCEPTED"].includes(status)) return 1;
  if (["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(status)) return 2;
  if (["DELIVERED", "CANCELLED", "RETURNED_TO_STORE"].includes(status)) return 4;
  return 3;
}
const channels = { POS: "POS", WEB: "Web", PHONE: "Teléfono", WHATSAPP: "WhatsApp", MANUAL: "Manual" };
const kinds = { IMMEDIATE: "Domicilio", SCHEDULED: "Programado", PICKUP: "Recogida" };

export function DispatchBoardScreen() {
  const branchId = useSession(s=>s.branchId);
  return <DispatchByBranch key={branchId} />;
}

function DispatchByBranch() {
  const { branchId, can } = useSession();
  const [jobs, setJobs] = useState<DeliveryJob[]>([]);
  const [pricing, setPricing] = useState<DeliverySettings>();
  const [entry, setEntry] = useState("");
  const [zones, setZones] = useState<DeliveryZone[]>([]);
  const [recs, setRecs] = useState<CourierRecommendation[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState(false);
  const [lane, setLane] = useState<number | null>(null);
  const [channel, setChannel] = useState("");
  const [kind, setKind] = useState("");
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
      deliveryApi.getSettings(branchId),
      deliveryApi.listJobs(branchId),
      deliveryApi.listZones(branchId),
      deliveryApi.recommendations(branchId),
    ])
      .then(([pricingData, j, z, r]) => {
        if (cancelled) return;
        setPricing(pricingData);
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
      if ((channel && j.source_channel !== channel) || (kind && j.delivery_type !== kind)) return false;
      if (!q) return true;
      return (
        j.code.toLowerCase().includes(q) ||
        j.customer_name.toLowerCase().includes(q) ||
        j.address_text.toLowerCase().includes(q) ||
        (j.assigned_courier_name ?? "").toLowerCase().includes(q)
      );
    });
  }, [jobs, channel, kind, search]);

  const activeCount = filtered.filter((j) => stage(j.status) !== 4).length;
  const groups = lanes.map((name, i) => ({ name, i, rows: filtered.filter((j) => stage(j.status) === i) }));
  const currentLane = lane ?? groups.find((g) => g.i < 4 && g.rows.length)?.i ?? 0;
  async function handleCreate(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId) return;
    setSaving(true);
    setError(null);
    try {
      if (!pricing || estimatedFee === null) throw new Error("Revisa el valor de envío y el mínimo de la zona.");
      await deliveryApi.createJob({
        branch_id: branchId,
        source_channel: form.source_channel,
        customer_name: form.customer_name,
        customer_phone: form.customer_phone || undefined,
        address_text: form.address_text,
        neighborhood: form.neighborhood || undefined,
        address_reference: form.address_reference || undefined,
        zone_id: selectedZone?.id ?? null,
        quoted_fee: String(estimatedFee),
        distance_km: pricing.fee_mode === "DISTANCE" && entry ? entry : undefined,
        manual_fee: pricing.fee_mode === "MANUAL" && entry ? entry : undefined,
        order_total: form.order_total || "0",
        cod_expected: form.cod_expected || "0",
        instructions: form.instructions || undefined,
      });
      setEntry("");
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

  const selectedZone = pricing?.fee_mode === "ZONE" ? zones.find((zone) => zone.id === form.zone_id) : undefined;
  const estimatedFee =
    pricing?.branch_id === branchId ? deliveryPrice(pricing, Number(form.order_total), entry, selectedZone) : null;
  const [saleError, setSaleError] = useState("");
  const [reason, setReason] = useState<{ job: DeliveryJob; status: DeliveryJobStatus } | null>(null);
  async function handleQuickTransition(job: DeliveryJob, toStatus: DeliveryJobStatus, note?: string) {
    if (!branchId) return;
    setError(null);
    if (!note && (toStatus === "CANCELLED" || toStatus === "DELIVERY_FAILED")) {
      setReason({ job, status: toStatus });
      return;
    }
    setSaving(true);
    try {
      await deliveryApi.transitionJob(job.id, {
        branch_id: branchId,
        to_status: toStatus,
        note,
        expected_version: job.version,
      });
      await loadAll();
      setReason(null);
      if (detail?.job.id === job.id) {
        const refreshed = await deliveryApi.getJob(job.id, branchId);
        setDetail(refreshed);
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo cambiar el estado");
    } finally {
      setSaving(false);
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
    <div className="dx">
      <Dialog open={!!reason} onOpenChange={(open) => !open && setReason(null)}>
        <DialogContent className="sm:max-w-md">
          <DialogHeader>
            <DialogTitle>{reason?.status === "CANCELLED" ? "Cancelar domicilio" : "Reportar incidencia"} · {reason?.job.code}
            </DialogTitle>
            <DialogDescription>
              {reason?.job.customer_name} · {reason?.job.address_text}
            </DialogDescription>
          </DialogHeader>
          <form
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              const note = String(new FormData(e.currentTarget).get("note")).trim();
              if (reason && note) void handleQuickTransition(reason.job, reason.status, note);
              else setError("Escribe el motivo.");
            }}
          >
            <label className="block text-sm">
              Motivo
              <textarea
                required
                name="note"
                maxLength={500}
                rows={3}
                className="mt-2 w-full rounded-xl border p-3"
              />
            </label>
            {error && (
              <p role="alert" className="text-rose-700">
                {error}
              </p>
            )}
            <div className="flex justify-end gap-2">
              <Button type="button" variant="outline" onClick={() => setReason(null)}>
                Volver
              </Button>
              <Button type="submit" disabled={saving} className="bg-rose-700 text-white">
                Confirmar
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
      <div className="dx-head">
        <h1>Domicilios y recogidas</h1>
        <Link href="/domicilios/zonas">Zonas y tarifas</Link>
        <Link href="/domicilios/repartidor">Mis entregas</Link>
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
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">{error}</div>
      )}

      <div className="dx-tabs">
        <button aria-pressed={!done} onClick={() => setDone(false)}>
          Activos ({activeCount})
        </button>
        <button aria-pressed={done} onClick={() => setDone(true)}>
          Finalizados ({filtered.length - activeCount})
        </button>
        <Link href="/pedidos">Pedidos de WhatsApp</Link>
      </div>
      <div className="dx-tools">
        <input
          type="search"
          aria-label="Buscar pedido"
          placeholder="Buscar pedido, cliente o dirección"
          value={search}
          onChange={(e) => {
            setSearch(e.target.value);
            setLane(null);
          }}
        />
        <select
          aria-label="Tipo de entrega"
          value={kind}
          onChange={(e) => {
            setKind(e.target.value);
            setLane(null);
          }}
        >
          <option value="">Tipo de entrega</option>
          {Object.entries(kinds).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
        <select
          aria-label="Canal"
          value={channel}
          onChange={(e) => {
            setChannel(e.target.value);
            setLane(null);
          }}
        >
          <option value="">Canal</option>
          {Object.entries(channels).map(([k, v]) => (
            <option key={k} value={k}>
              {v}
            </option>
          ))}
        </select>
      </div>
      {!done && (
        <div className="dx-switch">
          {groups.slice(0, 4).map((g) => (
            <button key={g.i} aria-pressed={currentLane === g.i} onClick={() => setLane(g.i)}>
              {g.name} · {g.rows.length}
            </button>
          ))}
        </div>
      )}
      <div className={done ? "dx-board dx-done" : "dx-board"}>
        {groups
          .filter((g) => (done ? g.i === 4 : g.i < 4))
          .map((g) => (
            <section key={g.i} data-visible={done || g.i === currentLane}>
              <h2>
                {g.name}
                <span>{g.rows.length}</span>
              </h2>
              {!g.rows.length && (
                <div className="dx-blank">{loading ? "Cargando…" : error ? "Sin datos" : "Sin pedidos"}</div>
              )}
              <div className="dx-deck">
                {g.rows.map((job) => (
                  <Card key={job.id} className="dx-job">
                    <div className="space-y-2">
                      <div className="flex items-start justify-between gap-2">
                        <div>
                          <span className="font-mono text-xs font-semibold text-slate-500">
                            {job.code} · {channels[job.source_channel]}
                            <br />
                            {kinds[job.delivery_type]} ·{" "}
                            {new Date(job.created_at).toLocaleTimeString("es-CO", {
                              hour: "2-digit",
                              minute: "2-digit",
                            })}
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
                          Por cobrar: <strong>{formatCop(job.cod_expected)}</strong>
                        </span>
                      </div>
                    </div>

                    <div className="flex flex-wrap items-center gap-2 border-t border-slate-100 pt-3">
                      {["WAITING_FOR_ASSIGNMENT", "ASSIGNED", "ACCEPTED", "ON_HOLD"].includes(job.status) && (
                        <Button size="sm" variant="default" onClick={() => setAssignJob(job)}>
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
                          {["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(job.status) ? "Incidencia" : "Cancelar"}
                        </Button>
                      )}

                      <Button
                        size="sm"
                        variant="ghost"
                        className="ml-auto"
                        onClick={() => {
                          setSaleError("");
                          void openDetail(job);
                        }}
                      >
                        <Clock className="mr-1 size-3.5" />
                        {job.status === "DELIVERED" && !job.source_order_id ? "Detalle y venta" : "Detalle"}
                      </Button>
                    </div>
                  </Card>
                ))}
              </div>
            </section>
          ))}
      </div>

      {/* Modal crear domicilio */}
      <Dialog open={createOpen} onOpenChange={setCreateOpen}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>Nuevo domicilio</DialogTitle>
            <DialogDescription>Confirma el costo del envío antes de asignar el pedido.</DialogDescription>
          </DialogHeader>
          <form onSubmit={handleCreate} className="space-y-3">
            {error && (
              <p className="text-rose-700" role="alert">
                {error}
              </p>
            )}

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
                onChange={(e) => {
                  if (pricing?.fee_mode === "DISTANCE") setEntry("");
                  setForm({ ...form, address_text: e.target.value, cod_expected: "" });
                }}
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
              {pricing?.fee_mode === "ZONE" ? (
                <div>
                  <label className="mb-1 block text-xs font-medium text-slate-700">Zona de tarifa</label>
                  <select
                    className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                    value={form.zone_id}
                    onChange={(e) => setForm({ ...form, cod_expected: "", zone_id: e.target.value })}
                  >
                    <option value="">Tarifa por defecto de sede</option>
                    {zones.map((z) => (
                      <option key={z.id} value={z.id}>
                        {z.name} ({formatCop(z.fee)})
                      </option>
                    ))}
                  </select>
                </div>
              ) : pricing && pricing.fee_mode !== "FIXED" ? (
                <label className="text-sm">
                  {pricing.fee_mode === "DISTANCE" ? "Distancia de la ruta (km)" : "Valor del envío ($)"}
                  <Input
                    type="number"
                    min="0"
                    step="0.01"
                    value={entry}
                    onChange={(e) => {
                      setEntry(e.target.value);
                      setForm({ ...form, cod_expected: "" });
                    }}
                  />
                </label>
              ) : null}
              {pricing?.fee_mode === "DISTANCE" && pricing.maps_daily_limit > 0 && (
                <RouteButton
                  key={pricing.branch_id + form.address_text}
                  branch={pricing.branch_id}
                  address={form.address_text}
                  km={entry}
                  onRoute={(value) => {
                    setEntry(value);
                    setForm((prev) => ({ ...prev, cod_expected: "" }));
                  }}
                />
              )}
            </div>

            <div className="grid gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Pedido sin envío</label>
                <Input
                  type="number"
                  min="0"
                  required
                  value={form.order_total}
                  onChange={(e) => setForm({ ...form, cod_expected: "", order_total: e.target.value })}
                  placeholder="25000"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Total por cobrar *</label>
                <Input
                  type="number"
                  min="0"
                  required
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

            <div className="rounded-xl bg-indigo-50 p-3 text-sm text-indigo-950">
              {estimatedFee === null && (
                <p role="alert">
                  {selectedZone
                    ? "Mínimo de zona: " + formatCop(selectedZone.min_order)
                    : "Completa la tarifa de envío."}
                </p>
              )}
              <p>Incluye el envío en el saldo por cobrar. Si ya pagaron todo, escribe 0.</p>
              {estimatedFee !== null && form.order_total && (
                <div className="mt-2 flex flex-wrap items-center justify-between gap-2">
                  <span>
                    Envío {formatCop(estimatedFee)} · Total{" "}
                    <strong>{formatCop(Number(form.order_total) + estimatedFee)}</strong>
                  </span>
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    onClick={() =>
                      setForm({ ...form, cod_expected: (Number(form.order_total) + estimatedFee).toFixed(2) })
                    }
                  >
                    Usar total
                  </Button>
                </div>
              )}
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Referencia / instrucciones</label>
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
              <Button type="submit" disabled={saving || estimatedFee === null}>
                {saving ? "Guardando..." : "Crear domicilio"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>

      {/* Modal asignar domiciliario */}
      <Dialog open={Boolean(assignJob)} onOpenChange={(o) => !o && setAssignJob(null)}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>Asignar domiciliario · {assignJob?.code}</DialogTitle>
            <DialogDescription>
              Ordenados por menor carga activa entre quienes tienen turno abierto en esta sede.
            </DialogDescription>
          </DialogHeader>
          {recs.length === 0 ? (
            <p className="py-4 text-sm text-slate-500">
              No hay domiciliarios con turno activo en esta sede. Abre un turno en{" "}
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
                      {VEHICLE_LABEL[r.vehicle_type] ?? r.vehicle_type} · {r.active_jobs}/{r.max_open_deliveries}{" "}
                      entregas activas
                    </p>
                  </div>
                  <Button
                    size="sm"
                    disabled={!r.available || !assignJob}
                    onClick={() =>
                      assignJob && void handleAssign(assignJob, r.courier_id, idx === 0 ? "SUGGESTED" : "MANUAL")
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
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>Confirmar entrega · {deliverModal?.code}</DialogTitle>
            <DialogDescription>
              Registra quién recibió y el dinero contraentrega cobrado (si aplica).
            </DialogDescription>
          </DialogHeader>
          {deliverModal && <CashSummary expected={deliverModal.cod_expected} cash={deliverForm} />}
          {error && (
            <p role="alert" className="text-rose-700">
              {error}
            </p>
          )}
          <form onSubmit={handleDeliverSubmit} className="space-y-3">
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Nota / quién recibe</label>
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
                <label className="mb-1 block text-xs font-medium text-slate-700">Recibido ($)</label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.cash_collected}
                  onChange={(e) => setDeliverForm({ ...deliverForm, cash_collected: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Vueltos ($)</label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.change_given}
                  onChange={(e) => setDeliverForm({ ...deliverForm, change_given: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Propina ($)</label>
                <Input
                  type="number"
                  min="0"
                  value={deliverForm.tip_collected}
                  onChange={(e) => setDeliverForm({ ...deliverForm, tip_collected: e.target.value })}
                />
              </div>
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={() => setDeliverModal(null)}>
                Cancelar
              </Button>
              <Button
                type="submit"
                disabled={saving || !deliverModal || difference(deliverModal.cod_expected, deliverForm) !== 0}
              >
                {saving ? "Guardando..." : "Marcar entregado"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>

      {/* Modal detalle y timeline */}
      <Dialog open={Boolean(detail)} onOpenChange={(o) => !o && setDetail(null)}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-2xl">
          <DialogHeader>
            <DialogTitle>
              {detail?.job.code} · {detail?.job.customer_name}
            </DialogTitle>
            <DialogDescription>{detail?.job.address_text}</DialogDescription>
          </DialogHeader>
          {detail && (
            <div className="space-y-4">
              <p>
                Pedido {formatCop(detail.job.order_total)} · Envío {formatCop(detail.job.delivery_fee)}
              </p>
              {detail.job.source_order_id ? (
                <p className="text-sm font-semibold text-emerald-700">Pedido vinculado al POS</p>
              ) : (
                detail.job.status === "DELIVERED" && (
                  <section className="rounded-xl border border-indigo-100 bg-indigo-50 p-4 text-sm">
                    <strong>Sin venta vinculada en el POS</strong>
                    {Number(detail.job.order_total) > 0 &&
                    Number(detail.job.cod_expected) ===
                      Number(detail.job.order_total) + Number(detail.job.delivery_fee) &&
                    can("pos:sell") &&
                    can("pos:custom_item") ? (
                      <form
                        className="mt-2 space-y-3"
                        onSubmit={async (event) => {
                          event.preventDefault();
                          if (!branchId || saving) return;
                          const data = new FormData(event.currentTarget);
                          setSaving(true);
                          setSaleError("");
                          try {
                            const job = await deliveryApi.registerSale(
                              detail.job.id,
                              branchId,
                              String(data.get("order_tax")),
                              data.get("fee_tax")?.toString(),
                            );
                            setDetail((current) => (current?.job.id === job.id ? { ...current, job } : current));
                            await loadAll();
                          } catch (err) {
                            setSaleError(err instanceof Error ? err.message : "No se pudo registrar la venta.");
                          } finally {
                            setSaving(false);
                          }
                        }}
                      >
                        <p>
                          Registra el efectivo recibido en la caja abierta. Las líneas libres no descuentan
                          inventario. Si vendiste productos del catálogo, usa el POS.
                        </p>
                        <div className="grid gap-2 sm:grid-cols-2">
                          {["order_tax", ...(Number(detail.job.delivery_fee) > 0 ? ["fee_tax"] : [])].map(
                            (field) => (
                              <label key={field}>
                                Impuesto del {field === "order_tax" ? "pedido" : "envío"}
                                <select
                                  required
                                  name={field}
                                  defaultValue=""
                                  className="block w-full rounded-lg border bg-white p-2"
                                >
                                  <option value="">Selecciona</option>
                                  <option value="IVA19">IVA 19 %</option>
                                  <option value="IVA5">IVA 5 %</option>
                                  <option value="INC8">INC 8 %</option>
                                  <option value="EXENTO">Exento</option>
                                </select>
                              </label>
                            ),
                          )}
                        </div>
                        <label className="block">
                          <input type="checkbox" required /> Confirmo que esta venta aún no está registrada.
                        </label>
                        {saleError && (
                          <p role="alert" className="text-rose-700">
                            {saleError}
                          </p>
                        )}
                        <Button type="submit" disabled={saving}>
                          Registrar venta · {formatCop(detail.job.cod_expected)}
                        </Button>
                      </form>
                    ) : (
                      <p>
                        Verifica el pago en el POS con el encargado de caja. El registro desde aquí requiere
                        permisos de venta y cobro completo en efectivo.
                      </p>
                    )}
                  </section>
                )
              )}
              {detail.job.status === "DELIVERED" ? (
                <CashSummary expected={detail.job.cod_expected} cash={movementCash(detail.cash_movements)} />
              ) : (
                <p>Por cobrar {formatCop(detail.job.cod_expected)}</p>
              )}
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
