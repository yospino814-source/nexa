"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter, useSearchParams } from "next/navigation";

import { NxPage, NxPanel, NxTable } from "@/components/nexa/nx";
import { api, type Movement, type MovementType } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { formatDateTime, formatQty } from "@/lib/format";

const TYPES: Record<MovementType, { label: string; tone: "" | "ok" | "warn" | "bad" }> = {
  REPOSICION: { label: "Reposición", tone: "ok" },
  DESCUENTO: { label: "Venta", tone: "" },
  AJUSTE_ENTRADA: { label: "Ajuste +", tone: "ok" },
  AJUSTE_SALIDA: { label: "Ajuste −", tone: "warn" },
  TRASLADO_ENTRADA: { label: "Traslado entra", tone: "" },
  TRASLADO_SALIDA: { label: "Traslado sale", tone: "" },
  DEVOLUCION: { label: "Devolución", tone: "bad" },
  AJUSTE: { label: "Ajuste", tone: "" },
};

const GROUPS = [
  { id: "", label: "Todos" },
  { id: "VENTAS", label: "Ventas", types: ["DESCUENTO"] },
  { id: "ENTRADAS", label: "Entradas", types: ["REPOSICION", "AJUSTE_ENTRADA", "TRASLADO_ENTRADA", "DEVOLUCION"] },
  { id: "AJUSTES", label: "Ajustes", types: ["AJUSTE_ENTRADA", "AJUSTE_SALIDA", "AJUSTE"] },
  { id: "TRASLADOS", label: "Traslados", types: ["TRASLADO_ENTRADA", "TRASLADO_SALIDA"] },
] as const;

/** Movimientos de inventario (vista `inv4`): kardex con quién, cuándo y por qué. */
export function KardexScreen() {
  const branch = useCurrentBranch();
  const canAdjust = useSession((s) => s.can("inventory:adjust"));
  const params = useSearchParams();
  const router = useRouter();
  const pathname = usePathname();
  const productId = params.get("producto");
  const { data, loading, error, reload } = useApi(
    () => api.inventory.movements(branch.id, productId, 300),
    `${branch.id}:${productId ?? ""}`,
  );
  const [group, setGroup] = useState<(typeof GROUPS)[number]["id"]>("");
  const [query, setQuery] = useState("");

  const rows = useMemo(() => {
    const types = GROUPS.find((g) => g.id === group);
    const q = query.trim().toLowerCase();
    return (data ?? []).filter(
      (m) =>
        (!types || !("types" in types) || (types.types as readonly string[]).includes(m.movement_type)) &&
        (!q || [m.product_name, m.sku, m.cause, m.user_name].some((v) => v?.toLowerCase().includes(q))),
    );
  }, [data, group, query]);

  if (!["DUENO", "ADMIN_CAJA"].includes(branch.role)) {
    return (
      <NxPage title="Movimientos de inventario">
        <NxPanel>
          <p>Solo el dueño o el administrador pueden ver los movimientos de inventario.</p>
        </NxPanel>
      </NxPage>
    );
  }

  const sum = (pred: (m: Movement) => boolean) =>
    (data ?? []).filter(pred).reduce((s, m) => s + Math.abs(Number(m.delta ?? 0)), 0);
  const inQty = sum((m) => Number(m.delta) > 0);
  const outQty = sum((m) => Number(m.delta) < 0);
  const productName = productId ? data?.[0]?.product_name : null;

  return (
    <NxPage
      title="Movimientos de inventario"
      subtitle={`Cada entrada y salida de ${branch.name}, con quién la hizo y por qué.`}
      actions={
        // Las entradas y ajustes se registran por producto desde Existencias.
        canAdjust ? (
          <Link href="/inventario" className="nxbtn primary">
            Registrar movimiento
          </Link>
        ) : (
          <Link href="/inventario" className="nxbtn">
            Ver existencias
          </Link>
        )
      }
    >
      <div className="nxkpis">
        <div className="nxkpi">
          <span>Entradas</span>
          <b className="mxin">{`${inQty ? "+" : ""}${formatQty(inQty)} und`}</b>
          <small>Reposiciones, ajustes y traslados recibidos</small>
        </div>
        <div className="nxkpi">
          <span>Salidas</span>
          <b className="mxout">{`${outQty ? "−" : ""}${formatQty(outQty)} und`}</b>
          <small>Ventas, mermas y traslados enviados</small>
        </div>
        <div className="nxkpi">
          <span>Movimientos</span>
          <b>{data?.length ?? 0}</b>
          <small>Últimos 300 registros</small>
        </div>
      </div>

      <NxPanel title="Movimientos de inventario">
        <div className="mxchips">
          {GROUPS.map((g) => (
            <button
              key={g.id}
              type="button"
              aria-pressed={group === g.id}
              className={group === g.id ? "on" : undefined}
              onClick={() => setGroup(g.id)}
            >
              {g.label}
            </button>
          ))}
          {productId && (
            <button
              type="button"
              className="on"
              aria-label="Quitar filtro de producto"
              onClick={() => router.replace(pathname)}
            >
              Producto: {productName ?? "…"} ×
            </button>
          )}
        </div>
        <div className="mxsearch">
          <input
            type="search"
            aria-label="Buscar movimientos"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Producto, motivo o usuario…"
          />
        </div>

        <NxTable
          cols={7}
          head={
            <>
              <th>Producto</th>
              <th>Tipo</th>
              <th className="num">Cantidad</th>
              <th>Motivo</th>
              <th className="num">Saldo</th>
              <th>Usuario</th>
              <th>Fecha</th>
            </>
          }
          isEmpty={!!error || !data || rows.length === 0}
          empty={
            error ? (
              <span className="mxerror">
                No se pudieron cargar los movimientos.{" "}
                <button type="button" onClick={reload}>
                  Reintentar
                </button>
              </span>
            ) : loading && !data ? (
              "Cargando…"
            ) : (
              "Todavía no hay movimientos para este filtro."
            )
          }
        >
          {rows.map((m) => {
            const t = TYPES[m.movement_type] ?? TYPES.AJUSTE;
            const delta = m.delta == null ? null : Number(m.delta);
            const dir = delta != null && delta > 0 ? " mxin" : delta != null && delta < 0 ? " mxout" : "";
            return (
              <tr key={m.id}>
                <td>
                  <Link href={`/inventario/movimientos?producto=${m.product_id}`} className="mxrowlink">
                    {m.product_name}
                  </Link>
                  <div className="mxmuted">{m.sku ?? "—"}</div>
                </td>
                <td>
                  <span className={t.tone ? `mxbadge ${t.tone}` : "mxbadge"}>{t.label}</span>
                </td>
                <td className={`num${dir}`}>
                  <b>{delta == null ? formatQty(m.qty) : `${delta > 0 ? "+" : "−"}${formatQty(Math.abs(delta))}`}</b>
                </td>
                <td>{m.cause ?? "—"}</td>
                <td className="num">{m.balance_after == null ? "—" : formatQty(m.balance_after)}</td>
                <td>{m.user_name ?? "—"}</td>
                <td className="mxnowrap">{formatDateTime(m.created_at)}</td>
              </tr>
            );
          })}
        </NxTable>
      </NxPanel>
    </NxPage>
  );
}
