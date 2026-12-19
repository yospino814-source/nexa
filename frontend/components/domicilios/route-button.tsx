"use client";

import { useEffect, useRef, useState } from "react";
import { deliveryApi } from "@/lib/api/delivery";

export function RouteButton({
  branch,
  address,
  km,
  onRoute,
}: {
  branch: string;
  address: string;
  km: string;
  onRoute: (value: string) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState("");
  const mounted = useRef(false);
  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
    };
  }, []);
  async function calculate() {
    if (busy) return;
    setBusy(true);
    setMessage("");
    try {
      const result = await deliveryApi.distance(branch, address.trim());
      if (!mounted.current) return;
      onRoute(String(result.km));
      setMessage(
        "Google Maps · " +
          result.km +
          " km · " +
          result.minutes +
          " min en carro",
      );
    } catch {
      if (mounted.current)
        setMessage(
          "No se pudo calcular la ruta. Verifica la dirección o ingresa los km.",
        );
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  return (
    <div className="my-2 text-xs">
      <button
        type="button"
        className="rounded-lg border border-indigo-200 bg-indigo-50 px-3 py-2 font-semibold text-indigo-800 disabled:opacity-50"
        disabled={busy || address.trim().length < 5}
        onClick={calculate}
      >
        {busy ? "Calculando…" : "Calcular con Google Maps"}
      </button>
      <div aria-live="polite">
        {message.startsWith("Google Maps") &&
        !message.includes("· " + km + " km")
          ? ""
          : message}
      </div>
    </div>
  );
}
