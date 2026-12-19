"use client";
import "./tariffs.css";
import { PayPanel } from "./pay-panel";
import Link from "next/link";
import { ArrowLeft } from "lucide-react";
import type { DeliveryCourier } from "@/lib/api/delivery";

import { useCallback, useEffect, useState } from "react";
import { Plus, Save } from "lucide-react";

import { deliveryApi, type DeliverySettings, type DeliveryZone } from "@/lib/api/delivery";
import { useSession } from "@/lib/stores/session";
import { Button } from "@/components/ui/button";
import { Card } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Dialog, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { formatCop } from "./status";

export function ZonesSettingsScreen() {
  const { branchId } = useSession();
  const [tab, setTab] = useState("General");
  const [dirty, setDirty] = useState(false);
  const [people, setPeople] = useState<DeliveryCourier[]>([]);
  useEffect(() => {
    if (new URLSearchParams(window.location.search).get("tab") === "pay")
      queueMicrotask(() => setTab("Remuneración"));
  }, []);
  useEffect(() => {
    if (!dirty) return;
    const warn = (e: BeforeUnloadEvent) => {
      e.preventDefault();
      e.returnValue = "";
    };
    window.addEventListener("beforeunload", warn);
    return () => window.removeEventListener("beforeunload", warn);
  }, [dirty]);
  const [settings, setSettings] = useState<DeliverySettings | null>(null);
  const [zones, setZones] = useState<DeliveryZone[]>([]);
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [savedMsg, setSavedMsg] = useState<string | null>(null);

  const [zoneOpen, setZoneOpen] = useState(false);
  const [editing, setEditing] = useState<string | null>(null);
  const [zoneForm, setZoneForm] = useState({
    name: "",
    fee: "4000",
    min_order: "0",
    free_from: "",
    eta_min: "20",
    eta_max: "40",
    neighborhoods: "",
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
      deliveryApi.listZones(branchId),
      deliveryApi.listCouriers(branchId).catch(() => []),
    ])
      .then(([st, z, team]) => {
        if (cancelled) return;
        setPeople(team);
        setSettings(st);
        setDirty(false);
        setZones(z);
        setError(null);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(e instanceof Error ? e.message : "No se pudo cargar la configuración");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [branchId, reloadKey]);

  async function saveSettings(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId || !settings) return;
    setSaving(true);
    setError(null);
    setSavedMsg(null);
    try {
      const updated = await deliveryApi.updateSettings({
        branch_id: branchId,
        courier_pay: settings.courier_pay,
        enabled: settings.enabled,
        dispatch_mode: settings.dispatch_mode,
        fleet_mode: settings.fleet_mode,
        require_proof: settings.require_proof,
        max_open_deliveries: settings.max_open_deliveries,
        maps_origin: settings.maps_origin,
        maps_daily_limit: settings.maps_daily_limit,
        fee_mode: settings.fee_mode,
        fee_per_km: settings.fee_per_km || "0",
        clear_free_delivery_from: settings.free_delivery_from === null,
        default_fee: settings.default_fee || "0",
        free_delivery_from: settings.free_delivery_from,
        opens_at: settings.opens_at,
        closes_at: settings.closes_at,
      });
      setSettings(updated);
      setDirty(false);
      setSavedMsg("Configuración guardada.");
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo guardar");
    } finally {
      setSaving(false);
    }
  }

  async function handleCreateZone(e: React.FormEvent) {
    e.preventDefault();
    if (!branchId) return;
    setSaving(true);
    setError(null);
    try {
      const payload = {
        branch_id: branchId,
        name: zoneForm.name,
        fee: zoneForm.fee || "0",
        min_order: zoneForm.min_order || "0",
        clear_free_from: !zoneForm.free_from.trim(),
        free_from: zoneForm.free_from.trim() ? zoneForm.free_from : null,
        eta_min: Number(zoneForm.eta_min || 20),
        eta_max: Number(zoneForm.eta_max || 45),
        neighborhoods: zoneForm.neighborhoods
          .split(",")
          .map((s) => s.trim())
          .filter(Boolean),
      };
      if (editing) await deliveryApi.updateZone(editing, payload);
      else await deliveryApi.createZone(payload);
      setZoneOpen(false);
      setZoneForm({
        name: "",
        fee: "4000",
        min_order: "0",
        free_from: "",
        eta_min: "20",
        eta_max: "40",
        neighborhoods: "",
      });
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo crear la zona");
    } finally {
      setSaving(false);
    }
  }

  async function toggleZone(z: DeliveryZone) {
    if (!branchId) return;
    try {
      await deliveryApi.updateZone(z.id, { branch_id: branchId, active: !z.active });
      await loadAll();
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo actualizar la zona");
    }
  }
  return (
    <div className="tariff-page">
      <Link
        className="pay-ex"
        href="/domicilios"
        onClick={(e) => {
          if (dirty && !window.confirm("¿Salir sin guardar los cambios?")) e.preventDefault();
        }}
      >
        <ArrowLeft size={18} />
        Volver a pedidos
      </Link>
      <div className="flex flex-wrap items-center justify-between gap-3">
        <h1>Zonas y tarifas</h1>
        {tab === "Cobertura" && (
          <Button
            size="sm"
            onClick={() => {
              setEditing(null);
              setZoneForm({
                name: "",
                fee: "4000",
                min_order: "0",
                free_from: "",
                eta_min: "20",
                eta_max: "40",
                neighborhoods: "",
              });
              setZoneOpen(true);
            }}
          >
            <Plus size={16} />
            Nueva zona
          </Button>
        )}
      </div>
      <div className="pay-tabs">
        {["General", "Tarifas", "Remuneración", "Cobertura"].map((t) => (
          <button
            key={t}
            aria-pressed={tab === t}
            onClick={() => {
              setTab(t);
              setSavedMsg(null);
            }}
          >
            {t}
          </button>
        ))}
      </div>

      {error && (
        <div className="rounded-lg border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
          {error}
        </div>
      )}
      {savedMsg && (
        <div className="rounded-lg border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm text-emerald-700">
          {savedMsg}
        </div>
      )}
      {settings && tab === "Remuneración" && (
        <form onSubmit={saveSettings}>
          <PayPanel
            key={branchId}
            settings={settings}
            people={people}
            zones={zones}
            saving={saving}
            change={(courier_pay) => {
              setDirty(true);
              setSavedMsg(null);
              setSettings({ ...settings, courier_pay });
            }}
          />
        </form>
      )}
      {settings && ["General", "Tarifas"].includes(tab) && (
        <Card className="p-5">
          <form
            className="space-y-5"
            onSubmit={saveSettings}
            onChange={() => {
              setDirty(true);
              setSavedMsg(null);
            }}
          >
            <h2 className="font-semibold">
              {tab === "General" ? "Parámetros de la sede" : "Cobro al cliente"}
            </h2>
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {tab === "General" ? (
                <>
                  {" "}
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Modo de despacho</label>
                    <select
                      className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                      value={settings.dispatch_mode}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          dispatch_mode: e.target.value as DeliverySettings["dispatch_mode"],
                        })
                      }
                    >
                      <option value="MANUAL">Manual</option>
                      <option value="SUGGESTED">Sugerido</option>
                      <option value="AUTOMATIC">Automático</option>
                    </select>
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Tipo de flota</label>
                    <select
                      className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                      value={settings.fleet_mode}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          fleet_mode: e.target.value as DeliverySettings["fleet_mode"],
                        })
                      }
                    >
                      <option value="OWN">Flota propia</option>
                      <option value="EXTERNAL">Externos</option>
                      <option value="MIXED">Mixta</option>
                    </select>
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Prueba al entregar</label>
                    <select
                      className="h-9 w-full rounded-md border border-slate-200 bg-white px-3 text-sm"
                      value={settings.require_proof}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          require_proof: e.target.value as DeliverySettings["require_proof"],
                        })
                      }
                    >
                      <option value="NONE">Opcional</option>
                      <option value="NOTE">Nota / nombre obligatorio</option>
                      <option value="OTP">PIN OTP obligatorio</option>
                    </select>
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      Máx. entregas simultáneas
                    </label>
                    <Input
                      type="number"
                      min={1}
                      max={50}
                      value={settings.max_open_deliveries}
                      onChange={(e) =>
                        setSettings({ ...settings, max_open_deliveries: Number(e.target.value) || 1 })
                      }
                    />
                  </div>{" "}
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Hora apertura</label>
                    <Input
                      type="time"
                      value={settings.opens_at}
                      onChange={(e) => setSettings({ ...settings, opens_at: e.target.value })}
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Hora cierre</label>
                    <Input
                      type="time"
                      value={settings.closes_at}
                      onChange={(e) => setSettings({ ...settings, closes_at: e.target.value })}
                    />
                  </div>
                </>
              ) : (
                <>
                  {" "}
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">Cobro del domicilio</label>
                    <select
                      className="w-full rounded-lg border p-2"
                      value={settings.fee_mode}
                      onChange={(e) =>
                        setSettings({ ...settings, fee_mode: e.target.value as DeliverySettings["fee_mode"] })
                      }
                    >
                      <option value="ZONE">Por zona o barrio</option>
                      <option value="FIXED">Tarifa fija</option>
                      <option value="DISTANCE">Base + distancia</option>
                      <option value="MANUAL">Manual por pedido</option>
                    </select>
                    {settings.fee_mode === "DISTANCE" && (
                      <label>
                        Precio por km ($)
                        <Input
                          type="number"
                          required
                          min="1"
                          value={settings.fee_per_km}
                          onChange={(e) => setSettings({ ...settings, fee_per_km: e.target.value })}
                        />
                      </label>
                    )}
                    {settings.fee_mode === "DISTANCE" && (
                      <div className="mt-3 space-y-2 rounded-xl bg-indigo-50 p-3 text-sm">
                        <label className="flex items-center gap-2">
                          <input
                            type="checkbox"
                            checked={settings.maps_daily_limit > 0}
                            onChange={(e) =>
                              setSettings({ ...settings, maps_daily_limit: e.target.checked ? 50 : 0 })
                            }
                          />
                          Usar Google Maps
                        </label>
                        {settings.maps_daily_limit > 0 && (
                          <>
                            <label>
                              Origen de la sede
                              <Input
                                required
                                minLength={5}
                                maxLength={200}
                                placeholder="Dirección y ciudad o latitud, longitud"
                                value={settings.maps_origin}
                                onChange={(e) => setSettings({ ...settings, maps_origin: e.target.value })}
                              />
                            </label>
                            <label>
                              Consultas por día
                              <Input
                                required
                                type="number"
                                min={1}
                                max={1000}
                                value={settings.maps_daily_limit}
                                onChange={(e) =>
                                  setSettings({ ...settings, maps_daily_limit: Number(e.target.value) || 1 })
                                }
                              />
                            </label>
                            <p>
                              Ruta en automóvil. Se envían origen y destino a Google. Puede generar costos. Los
                              intentos fallidos cuentan.
                            </p>
                          </>
                        )}
                      </div>
                    )}
                    {["DISTANCE", "MANUAL"].includes(settings.fee_mode) && (
                      <p className="text-xs text-slate-600">
                        Si falta una tarifa, WhatsApp pedirá confirmación al equipo.
                      </p>
                    )}
                  </div>
                  <div hidden={settings.fee_mode === "MANUAL"}>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      {settings.fee_mode === "DISTANCE"
                        ? "Base ($)"
                        : settings.fee_mode === "FIXED"
                          ? "Tarifa fija ($)"
                          : "Tarifa sin zona ($)"}
                    </label>
                    <Input
                      type="number"
                      min="0"
                      value={settings.default_fee}
                      onChange={(e) => setSettings({ ...settings, default_fee: e.target.value })}
                    />
                  </div>
                  <div>
                    <label className="mb-1 block text-xs font-medium text-slate-700">
                      Envío gratis desde ($)
                    </label>
                    <Input
                      type="number"
                      min="0"
                      value={settings.free_delivery_from ?? ""}
                      onChange={(e) =>
                        setSettings({
                          ...settings,
                          free_delivery_from: e.target.value.trim() ? e.target.value : null,
                        })
                      }
                      placeholder="Sin tope"
                    />
                  </div>
                </>
              )}
            </div>
            <div className="flex justify-end">
              <Button type="submit" size="sm" disabled={saving}>
                <Save className="mr-1.5 size-4" />
                {saving ? "Guardando..." : "Guardar cambios"}
              </Button>
            </div>
          </form>
        </Card>
      )}
      {tab === "Cobertura" && (
        <div className="grid gap-4 md:grid-cols-2 xl:grid-cols-3">
          {zones.length === 0 ? (
            <Card className="col-span-full p-8 text-center text-sm text-slate-500">
              No tienes zonas creadas aún. Crea zonas por barrio o sector para cobrar tarifas exactas.
            </Card>
          ) : (
            zones.map((z) => (
              <Card key={z.id} className="space-y-3 p-4">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <h3 className="font-semibold text-slate-900">{z.name}</h3>
                    <p className="text-xs text-slate-500">
                      ETA {z.eta_min}-{z.eta_max} min
                    </p>
                  </div>
                  <span
                    className={`rounded-full px-2.5 py-0.5 text-xs font-medium ${
                      z.active ? "bg-emerald-50 text-emerald-700" : "bg-slate-100 text-slate-500"
                    }`}
                  >
                    {z.active ? "Activa" : "Inactiva"}
                  </span>
                </div>
                <div className="flex flex-wrap gap-3 rounded-lg bg-slate-50 px-3 py-2 text-xs text-slate-700">
                  <span>
                    Tarifa: <strong>{formatCop(z.fee)}</strong>
                  </span>
                  <span>
                    Mínimo: <strong>{formatCop(z.min_order)}</strong>
                  </span>
                  {z.free_from && (
                    <span>
                      Gratis desde: <strong>{formatCop(z.free_from)}</strong>
                    </span>
                  )}
                </div>
                {z.neighborhoods.length > 0 && (
                  <p className="text-xs text-slate-500">Barrios: {z.neighborhoods.join(", ")}</p>
                )}
                <div className="flex justify-end border-t border-slate-100 pt-2">
                  <Button
                    size="sm"
                    variant="outline"
                    onClick={() => {
                      setEditing(z.id);
                      setZoneForm({
                        name: z.name,
                        fee: z.fee,
                        min_order: z.min_order,
                        free_from: z.free_from ?? "",
                        eta_min: String(z.eta_min),
                        eta_max: String(z.eta_max),
                        neighborhoods: z.neighborhoods.join(", "),
                      });
                      setZoneOpen(true);
                    }}
                  >
                    Editar
                  </Button>
                  <Button size="sm" variant="outline" onClick={() => void toggleZone(z)}>
                    {z.active ? "Desactivar" : "Activar"}
                  </Button>
                </div>
              </Card>
            ))
          )}
        </div>
      )}

      {/* Modal nueva zona */}
      <Dialog open={zoneOpen} onOpenChange={setZoneOpen}>
        <DialogContent className="max-h-[88dvh] overflow-y-auto sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>{editing ? "Editar zona" : "Nueva zona de domicilio"}</DialogTitle>
            <DialogDescription>
              Define tarifa, pedido mínimo y los barrios que cubre esta zona.
            </DialogDescription>
          </DialogHeader>
          <form onSubmit={handleCreateZone} className="space-y-3">
            {error && (
              <p role="alert" className="text-rose-700">
                {error}
              </p>
            )}
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">Nombre *</label>
              <Input
                required
                value={zoneForm.name}
                onChange={(e) => setZoneForm({ ...zoneForm, name: e.target.value })}
                placeholder="Ej: Zona Norte"
              />
            </div>
            <div className="grid gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Tarifa ($)</label>
                <Input
                  type="number"
                  min="0"
                  required
                  value={zoneForm.fee}
                  onChange={(e) => setZoneForm({ ...zoneForm, fee: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Mínimo ($)</label>
                <Input
                  type="number"
                  min="0"
                  value={zoneForm.min_order}
                  onChange={(e) => setZoneForm({ ...zoneForm, min_order: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">Gratis desde ($)</label>
                <Input
                  type="number"
                  min="0"
                  value={zoneForm.free_from}
                  onChange={(e) => setZoneForm({ ...zoneForm, free_from: e.target.value })}
                />
              </div>
            </div>
            <div className="grid gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">ETA mín (min)</label>
                <Input
                  type="number"
                  min="0"
                  value={zoneForm.eta_min}
                  onChange={(e) => setZoneForm({ ...zoneForm, eta_min: e.target.value })}
                />
              </div>
              <div>
                <label className="mb-1 block text-xs font-medium text-slate-700">ETA máx (min)</label>
                <Input
                  type="number"
                  min="0"
                  value={zoneForm.eta_max}
                  onChange={(e) => setZoneForm({ ...zoneForm, eta_max: e.target.value })}
                />
              </div>
            </div>
            <div>
              <label className="mb-1 block text-xs font-medium text-slate-700">
                Barrios (separados por coma)
              </label>
              <Input
                value={zoneForm.neighborhoods}
                onChange={(e) => setZoneForm({ ...zoneForm, neighborhoods: e.target.value })}
                placeholder="Centro, Chapinero, Cedritos"
              />
            </div>
            <div className="flex justify-end gap-2 pt-2">
              <Button type="button" variant="outline" onClick={() => setZoneOpen(false)}>
                Cancelar
              </Button>
              <Button type="submit" disabled={saving}>
                {saving ? "Guardando..." : editing ? "Guardar cambios" : "Crear zona"}
              </Button>
            </div>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
