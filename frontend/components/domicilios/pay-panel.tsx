"use client";
import { useState } from "react";
import { Calculator, HandCoins, SlidersHorizontal, Save } from "lucide-react";
import {
  type DeliverySettings,
  type DeliveryZone,
  type DeliveryCourier,
  type CourierPay,
} from "@/lib/api/delivery";
import { deliveryPrice } from "@/lib/delivery-price";
import { formatCop } from "./status";

const full = { fixed: "0", percent: "100" };
export function PayPanel({
  settings,
  zones,
  people,
  change,
  saving,
}: {
  settings: DeliverySettings;
  zones: DeliveryZone[];
  people: DeliveryCourier[];
  change: (rules: Record<string, CourierPay>) => void;
  saving: boolean;
}) {
  const [kind, choose] = useState("OWN");
  const [exceptions, toggle] = useState(false);
  const [person, pick] = useState("");
  const [km, distance] = useState("3");
  const [manual, enter] = useState("0");
  const [zoneId, zoneSelect] = useState("");
  const [total, order] = useState("");
  const rules = settings.courier_pay ?? {};
  const target = exceptions && person ? person : kind;
  const rule = rules[target] ?? rules[kind] ?? full;
  const [selection, setMode] = useState<Record<string, string>>({});
  const mode =
    selection[target] ??
    (Number(rule.fixed)
      ? Number(rule.percent)
        ? "mixed"
        : "fixed"
      : Number(rule.percent) === 100
        ? "full"
        : "percent");
  const zone = zones.find((z) => z.active && z.id === zoneId);
  const fee = deliveryPrice(
    settings,
    Number(total),
    settings.fee_mode === "DISTANCE" ? km : manual,
    settings.fee_mode === "ZONE" ? zone : undefined,
  );
  const pay = fee === null ? 0 : Math.round(Number(rule.fixed) * 100 + fee * Number(rule.percent) + 1e-8) / 100;
  function edit(next: CourierPay) {
    change({ ...rules, [target]: next });
  }
  function switchMode(value: string) {
    setMode({ ...selection, [target]: value });
    edit({
      fixed: value === "full" || value === "percent" ? "0" : rule.fixed,
      percent: value === "full" ? "100" : value === "fixed" ? "0" : rule.percent,
    });
  }
  return (
    <div className="pay-panels">
      <section>
        <h2>
          <HandCoins />
          Pago al domiciliario
        </h2>
        <div className="pay-toggle">
          {["OWN", "EXTERNAL"].map((k) => (
            <button
              key={k}
              type="button"
              aria-pressed={k === kind}
              onClick={() => {
                choose(k);
                pick("");
              }}
            >
              {k === "OWN" ? "Propio" : "Externo"}
            </button>
          ))}
        </div>
        <button
          type="button"
          className="pay-ex"
          aria-expanded={exceptions}
          onClick={() => {
            toggle(!exceptions);
            pick("");
          }}
        >
          <SlidersHorizontal size={16} />
          Excepciones individuales
        </button>
        {exceptions && (
          <label>
            Domiciliario
            <select value={person} onChange={(e) => pick(e.target.value)}>
              <option value="">Regla general</option>
              {people
                .filter((c) => c.courier_kind === kind)
                .map((c) => (
                  <option value={c.id} key={c.id}>
                    {c.display_name}
                    {rules[c.id] ? " · personalizada" : ""}
                  </option>
                ))}
            </select>
          </label>
        )}
        <label>
          Modalidad
          <select value={mode} onChange={(e) => switchMode(e.target.value)}>
            <option value="full">Tarifa completa</option>
            <option value="percent">Porcentaje del envío</option>
            <option value="fixed">Pago fijo por entrega</option>
            <option value="mixed">Fijo + porcentaje</option>
          </select>
        </label>
        {["fixed", "mixed"].includes(mode) && (
          <label>
            Pago fijo ($)
            <input
              required
              type="number"
              min="0"
              max="999999999"
              step="0.01"
              value={rule.fixed}
              onChange={(e) => edit({ ...rule, fixed: e.target.value })}
            />
          </label>
        )}
        {["percent", "mixed"].includes(mode) && (
          <label>
            Porcentaje (%)
            <input
              required
              type="number"
              min="0"
              max="100"
              step="0.01"
              value={rule.percent}
              onChange={(e) => edit({ ...rule, percent: e.target.value })}
            />
          </label>
        )}
        {!rules[target] && (
          <button className="pay-ex" type="button" onClick={() => edit(rule)}>
            {target === kind ? "Aplicar esta regla al grupo" : "Crear excepción"}
          </button>
        )}
        {person && rules[person] && (
          <button
            className="pay-ex"
            type="button"
            onClick={() => {
              const copy = { ...rules };
              delete copy[person];
              change(copy);
              const m = { ...selection };
              delete m[person];
              setMode(m);
            }}
          >
            Quitar excepción
          </button>
        )}
        <small>
          {rules[target]
            ? "Se aplica a entregas futuras al guardar."
            : "Sin regla específica. Se conserva el acuerdo vigente."}
        </small>
        <button className="pay-save" disabled={saving} type="submit">
          <Save size={17} />
          {saving ? "Guardando…" : "Guardar cambios"}
        </button>
      </section>
      <section>
        <h2>
          <Calculator />
          Simulador de tarifas
        </h2>
        {settings.fee_mode === "DISTANCE" && (
          <label>
            Distancia (km)
            <input type="number" min="0.01" step="0.01" value={km} onChange={(e) => distance(e.target.value)} />
          </label>
        )}
        {settings.fee_mode === "ZONE" && (
          <label>
            Zona
            <select value={zoneId} onChange={(e) => zoneSelect(e.target.value)}>
              <option value="">Tarifa base</option>
              {zones
                .filter((z) => z.active)
                .map((z) => (
                  <option value={z.id} key={z.id}>
                    {z.name}
                  </option>
                ))}
            </select>
          </label>
        )}
        {settings.fee_mode === "MANUAL" && (
          <label>
            Tarifa manual ($)
            <input type="number" min="0" value={manual} onChange={(e) => enter(e.target.value)} />
          </label>
        )}
        {(settings.free_delivery_from != null || zone) && (
          <label>
            Valor del pedido ($)
            <input min="0" type="number" value={total} onChange={(e) => order(e.target.value)} />
          </label>
        )}
        {settings.fee_mode === "DISTANCE" && (
          <>
            <p>
              Tarifa base<b>{formatCop(settings.default_fee)}</b>
            </p>
            <p>
              {km} km × {formatCop(settings.fee_per_km)}
              <b>{formatCop(Number(km) * Number(settings.fee_per_km))}</b>
            </p>
          </>
        )}
        {fee === null ? (
          <span>Revisa los valores y el mínimo de la zona.</span>
        ) : (
          <>
            <p className="border-t pt-4 font-semibold">
              Cliente paga<b>{formatCop(fee)}</b>
            </p>
            <p>
              Domiciliario recibe<b>{formatCop(pay)}</b>
            </p>
            <p className={pay > fee ? "pay-negative" : "pay-net"}>
              {pay > fee ? "Negocio aporta" : "Negocio conserva"}
              <b>{formatCop(Math.abs(fee - pay))}</b>
            </p>
          </>
        )}
      </section>
    </div>
  );
}
