"use client";

import Link from "next/link";
import { deliveryApi } from "@/lib/api/delivery";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch } from "@/lib/stores/session";

export function CouriersPanel() {
  const branch = useCurrentBranch();
  const { data, error, loading } = useApi(() => deliveryApi.listCouriers(branch.id), branch.id);
  const active = data?.filter(c => c.active) ?? [];
  return <section className="rounded-xl border bg-white p-4 text-sm">
    <div className="flex flex-wrap justify-between gap-2">
      <strong>Domiciliarios de la sede</strong>
      <Link href="/domicilios/flota" className="text-indigo-700">Administrar flota</Link>
    </div>
    <p className="mt-2 text-slate-600">{loading ? "Consultando flota…" : error ? "No se pudo consultar la flota." :
      active.map(c => c.display_name).join(" · ") || "No hay domiciliarios activos."}</p>
    <datalist id="fleet-options">{active.map(c => <option key={c.id} value={c.display_name} />)}</datalist>
  </section>;
}
