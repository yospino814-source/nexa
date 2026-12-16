"use client";
import { CashSummary, difference } from "./cash";

import { useCallback, useEffect, useState } from "react";
import {
  CheckCircle2,
  MapPin,
  Navigation,
  PauseCircle,
  Phone,
  PlayCircle,
  Power,
  RefreshCw,
  XCircle,
} from "lucide-react";

import {
  deliveryApi,
  type DeliveryCourier,
  type DeliveryJob,
  type DeliveryJobStatus,
} from "@/lib/api/delivery";
import { useSession } from "@/lib/stores/session";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { formatCop, JOB_STATUS_BADGE, JOB_STATUS_LABEL } from "./status";

export function CourierPortalScreen() {
  const { branchId } = useSession();
  const [courier, setCourier] = useState<DeliveryCourier | null>(null);
  const [jobs, setJobs] = useState<DeliveryJob[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [closingId, setClosingId] = useState<string | null>(null);
  const [closeForm, setCloseForm] = useState({
    proof_note: "",
    otp_code: "",
    cash_collected: "",
    change_given: "",
    tip_collected: "",
  });

  const [reloadKey, setReloadKey] = useState(0);
  const load = useCallback(() => {
    setReloadKey((k) => k + 1);
  }, []);

  useEffect(() => {
    if (!branchId) return;
    let cancelled = false;
    deliveryApi
      .myJobs(branchId)
      .then((res) => {
        if (cancelled) return;
        setCourier(res.courier);
        setJobs(res.jobs);
        setError(null);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(e instanceof Error ? e.message : "No se pudieron cargar tus entregas");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [branchId, reloadKey]);

  async function handleShift(action: "START" | "PAUSE" | "RESUME" | "CLOSE") {
    if (!branchId || !courier) return;
    setError(null);
    try {
      await deliveryApi.manageShift(courier.id, { branch_id: branchId, action });
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudo actualizar tu turno");
    }
  }

  async function advance(job: DeliveryJob, toStatus: DeliveryJobStatus) {
    if (!branchId) return;
    setError(null);
    try {
      let note: string | undefined;
      if (toStatus === "WAITING_FOR_ASSIGNMENT" || toStatus === "DELIVERY_FAILED") {
        const msg =
          toStatus === "WAITING_FOR_ASSIGNMENT"
            ? "¿Por qué rechazas esta entrega?"
            : "Motivo por el que no se pudo entregar:";
        const input = window.prompt(msg);
        if (!input?.trim()) return;
        note = input.trim();
      }
      await deliveryApi.transitionJob(job.id, {
        branch_id: branchId,
        to_status: toStatus,
        note,
        expected_version: job.version,
      });
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudo actualizar la entrega");
    }
  }

  async function confirmDelivery(job: DeliveryJob) {
    if (!branchId) return;
    setError(null);
    try {
      await deliveryApi.transitionJob(job.id, {
        branch_id: branchId,
        to_status: "DELIVERED",
        proof_note: closeForm.proof_note || undefined,
        otp_code: closeForm.otp_code || undefined,
        cash_collected: closeForm.cash_collected || undefined,
        change_given: closeForm.change_given || undefined,
        tip_collected: closeForm.tip_collected || undefined,
        expected_version: job.version,
      });
      setClosingId(null);
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudo completar la entrega");
    }
  }

  return (
    <div className="mx-auto max-w-2xl space-y-5 p-4 sm:p-6">
      <div className="flex items-center justify-between">
        <div>
          <h1 className="text-xl font-semibold text-slate-900">Vista del repartidor</h1>
          <p className="text-sm text-slate-500">
            Controla tu turno y confirma recogidas, entregas y recaudos desde el celular.
          </p>
        </div>
        <Button variant="outline" size="sm" onClick={() => void load()} disabled={loading}>
          <RefreshCw className={`size-4 ${loading ? "animate-spin" : ""}`} />
        </Button>
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      )}

      {!loading && !courier ? (
        <Card className="p-6 text-center text-sm text-slate-600">
          Tu usuario aún no está vinculado a un perfil de domiciliario. Pídele a un administrador
          que te registre en <strong>Domiciliarios y recaudos</strong>.
        </Card>
      ) : courier ? (
        <>
          <Card className="flex flex-wrap items-center justify-between gap-3 p-4">
            <div>
              <p className="text-sm font-semibold text-slate-900">{courier.display_name}</p>
              <p className="text-xs text-slate-500">
                Estado de turno:{" "}
                <strong className="uppercase">
                  {courier.shift_status === "ACTIVE"
                    ? "Activo"
                    : courier.shift_status === "PAUSED"
                      ? "En pausa"
                      : "Sin turno"}
                </strong>
              </p>
            </div>
            <div className="flex flex-wrap gap-2">
              {!courier.shift_status && (
                <Button size="sm" onClick={() => void handleShift("START")}>
                  <PlayCircle className="mr-1.5 size-4" />
                  Iniciar turno
                </Button>
              )}
              {courier.shift_status === "ACTIVE" && (
                <Button size="sm" variant="outline" onClick={() => void handleShift("PAUSE")}>
                  <PauseCircle className="mr-1.5 size-4" />
                  Pausar
                </Button>
              )}
              {courier.shift_status === "PAUSED" && (
                <Button size="sm" onClick={() => void handleShift("RESUME")}>
                  <PlayCircle className="mr-1.5 size-4" />
                  Reanudar
                </Button>
              )}
              {courier.shift_status && (
                <Button
                  size="sm"
                  variant="ghost"
                  className="text-rose-600"
                  onClick={() => void handleShift("CLOSE")}
                >
                  <Power className="mr-1.5 size-4" />
                  Cerrar turno
                </Button>
              )}
            </div>
          </Card>

          {jobs.length === 0 ? (
            <Card className="p-8 text-center text-sm text-slate-500">
              No tienes entregas asignadas en este momento.
            </Card>
          ) : (
            <div className="space-y-4">
              {jobs.map((job) => (
                <Card key={job.id} className="space-y-3 p-4">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <span className="font-mono text-xs text-slate-500">{job.code}</span>
                      <h2 className="text-lg font-semibold text-slate-900">{job.customer_name}</h2>
                    </div>
                    <span
                      className={`rounded-full border px-2.5 py-0.5 text-xs font-medium ${JOB_STATUS_BADGE[job.status]}`}
                    >
                      {JOB_STATUS_LABEL[job.status]}
                    </span>
                  </div>

                  <div className="space-y-1.5 text-sm text-slate-700">
                    <p className="flex items-start gap-2">
                      <MapPin className="mt-0.5 size-4 shrink-0 text-slate-400" />
                      <span>
                        {job.address_text}
                        {job.neighborhood ? ` · ${job.neighborhood}` : ""}
                      </span>
                    </p>
                    {job.instructions && (
                      <p className="rounded bg-amber-50 px-2.5 py-1.5 text-xs text-amber-900">
                        {job.instructions}
                      </p>
                    )}
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg bg-slate-50 px-3 py-2">
                      <span className="text-xs text-slate-600">
                        Cobrar contraentrega:{" "}
                        <strong className="text-base text-slate-900">
                          {formatCop(job.cod_expected)}
                        </strong>
                      </span>
                      {job.customer_phone && (
                        <a
                          href={`tel:${job.customer_phone}`}
                          className="inline-flex items-center gap-1 rounded-md bg-white px-2.5 py-1 text-xs font-medium text-indigo-700 shadow-xs ring-1 ring-slate-200"
                        >
                          <Phone className="size-3.5" />
                          Llamar
                        </a>
                      )}
                    </div>
                  </div>

                  {/* Acciones grandes */}
                  <div className="flex flex-wrap gap-2 pt-1">
                    {job.status === "ASSIGNED" && (
                      <>
                        <Button className="flex-1" onClick={() => void advance(job, "ACCEPTED")}>
                          Aceptar entrega
                        </Button>
                        <Button
                          variant="outline"
                          className="text-rose-600"
                          onClick={() => void advance(job, "WAITING_FOR_ASSIGNMENT")}
                        >
                          Rechazar
                        </Button>
                      </>
                    )}
                    {job.status === "ACCEPTED" && (
                      <Button className="w-full" onClick={() => void advance(job, "PICKED_UP")}>
                        Marcar pedido recogido
                      </Button>
                    )}
                    {job.status === "PICKED_UP" && (
                      <Button className="flex-1" onClick={() => void advance(job, "IN_TRANSIT")}>
                        <Navigation className="mr-1.5 size-4" />
                        Iniciar recorrido
                      </Button>
                    )}
                    {["PICKED_UP", "IN_TRANSIT", "ARRIVED"].includes(job.status) && (
                      <>
                        <Button
                          className="flex-1 bg-emerald-600 hover:bg-emerald-700 text-white"
                          onClick={() => {
                            setClosingId(job.id);
                            setCloseForm({
                              proof_note: "",
                              otp_code: "",
                              cash_collected:
                                Number(job.cod_expected) > 0 ? String(job.cod_expected) : "",
                              change_given: "",
                              tip_collected: "",
                            });
                          }}
                        >
                          <CheckCircle2 className="mr-1.5 size-4" />
                          Entregado
                        </Button>
                        <Button
                          variant="outline"
                          className="text-rose-600"
                          onClick={() => void advance(job, "DELIVERY_FAILED")}
                        >
                          <XCircle className="mr-1 size-4" />
                          No entregada
                        </Button>
                      </>
                    )}
                  </div>

                  {closingId === job.id && (
                    <div className="space-y-2 rounded-lg border border-emerald-200 bg-emerald-50/50 p-3">
                      <p className="text-xs font-semibold text-emerald-900">
                        Confirmar cierre de entrega
                      </p>
                      <CashSummary expected={job.cod_expected} cash={closeForm} />
                      <Input
                        placeholder="Nota / nombre de quien recibe"
                        value={closeForm.proof_note}
                        onChange={(e) =>
                          setCloseForm({ ...closeForm, proof_note: e.target.value })
                        }
                      />
                      <div className="grid grid-cols-3 gap-2">
                        <Input
                          type="number"
                          placeholder="Recibido $"
                          value={closeForm.cash_collected}
                          onChange={(e) =>
                            setCloseForm({ ...closeForm, cash_collected: e.target.value })
                          }
                        />
                        <Input
                          type="number"
                          placeholder="Vueltos $"
                          value={closeForm.change_given}
                          onChange={(e) =>
                            setCloseForm({ ...closeForm, change_given: e.target.value })
                          }
                        />
                        <Input
                          type="number"
                          placeholder="Propina $"
                          value={closeForm.tip_collected}
                          onChange={(e) =>
                            setCloseForm({ ...closeForm, tip_collected: e.target.value })
                          }
                        />
                      </div>
                      <Input
                        placeholder="PIN OTP (si la sede lo exige)"
                        value={closeForm.otp_code}
                        onChange={(e) => setCloseForm({ ...closeForm, otp_code: e.target.value })}
                      />
                      <div className="flex justify-end gap-2">
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => setClosingId(null)}
                        >
                          Cancelar
                        </Button>
                        <Button
                          size="sm"
                          className="bg-emerald-600 hover:bg-emerald-700 text-white"
                          disabled={difference(job.cod_expected, closeForm) !== 0}
                          onClick={() => void confirmDelivery(job)}
                        >
                          Guardar entrega
                        </Button>
                      </div>
                    </div>
                  )}
                </Card>
              ))}
            </div>
          )}
        </>
      ) : null}
    </div>
  );
}
