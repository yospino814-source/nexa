"use client";

import { RouteButton } from "../domicilios/route-button";
import { useEffect } from "react";
import { useApi } from "@/lib/api/use-api";
import { deliveryApi } from "@/lib/api/delivery";
import { deliveryPrice } from "@/lib/delivery-price";
import { formatCOP } from "@/lib/format";
import { useCart } from "@/lib/stores/cart";

export function DeliveryCharge({ branchId }: { branchId: string }) {
  const { delivery, setDelivery, lines, quote } = useCart();
  const { data, error, reload } = useApi(async () => {
    const settings = await deliveryApi.getSettings(branchId);
    const zones =
      settings.fee_mode === "ZONE" ? await deliveryApi.listZones(branchId) : [];
    return { settings, zones: zones.filter((z) => z.active) };
  }, branchId);
  const mode = data?.settings.fee_mode;
  const zone = data?.zones.find((z) => z.id === delivery.zoneId);
  const subtotal =
    quote?.lines
      .slice(0, lines.length)
      .reduce(
        (sum, line) => sum + Number(line.line_total) + Number(line.tax_amount),
        0,
      ) ?? 0;
  const entry =
    (mode === "DISTANCE" ? delivery.distanceKm : delivery.manualFee) ?? "";
  const fee =
    data && (!delivery.zoneId || zone || mode !== "ZONE")
      ? deliveryPrice(
          data.settings,
          Math.round(subtotal * 100) / 100,
          entry,
          zone,
        )
      : null;

  useEffect(() => {
    const distanceKm = mode === "DISTANCE" ? delivery.distanceKm : undefined;
    const zoneId = mode === "ZONE" ? delivery.zoneId : undefined;
    if (
      delivery.fee !== (fee ?? 0) ||
      delivery.feeReady !== (fee !== null) ||
      (data &&
        (distanceKm !== delivery.distanceKm || zoneId !== delivery.zoneId))
    ) {
      setDelivery({
        fee: fee ?? 0,
        feeReady: fee !== null,
        ...(data ? { distanceKm, zoneId } : {}),
      });
    }
  }, [data, delivery, fee, mode, setDelivery]);

  if (error)
    return (
      <button type="button" onClick={reload}>
        Reintentar carga de tarifas
      </button>
    );
  if (!data) return <span>Cargando tarifa…</span>;
  return (
    <div className="pvfield" style={{ minWidth: 120, flex: 1 }}>
      {mode === "ZONE" ? (
        <>
          <span>Zona de entrega</span>
          <select
            className="w-full rounded-lg border p-2"
            value={delivery.zoneId ?? ""}
            onChange={(e) =>
              setDelivery({ zoneId: e.target.value, feeReady: false })
            }
          >
            <option value="">Tarifa base</option>
            {data.zones.map((z) => (
              <option key={z.id} value={z.id}>
                {z.name}
              </option>
            ))}
          </select>
        </>
      ) : mode === "FIXED" ? (
        <span>Tarifa fija</span>
      ) : (
        <>
          <span>
            {mode === "DISTANCE" ? "Distancia (km)" : "Domicilio ($)"}
          </span>
          <input
            aria-label={
              mode === "DISTANCE" ? "Distancia (km)" : "Domicilio ($)"
            }
            type="number"
            min="0"
            step="0.01"
            inputMode="decimal"
            value={entry}
            onChange={(e) =>
              setDelivery({
                [mode === "DISTANCE" ? "distanceKm" : "manualFee"]:
                  e.target.value,
                feeReady: false,
              })
            }
          />
        </>
      )}
      <strong>
        {fee === null
          ? zone
            ? "Mínimo " + formatCOP(Number(zone.min_order))
            : "Revisa la tarifa"
          : "Envío " + formatCOP(fee)}
      </strong>
      {mode === "DISTANCE" && data.settings.maps_daily_limit > 0 && (
        <RouteButton
          key={delivery.address}
          branch={branchId}
          address={delivery.address}
          km={entry}
          onRoute={(distanceKm) => setDelivery({ distanceKm, feeReady: false })}
        />
      )}
    </div>
  );
}
