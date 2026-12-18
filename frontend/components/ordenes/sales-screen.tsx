"use client";

import { useEffect, useState } from "react";
import "./billing.css";
import {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuContent,
  DropdownMenuItem,
} from "@/components/ui/dropdown-menu";
import {
  Coins,
  ShoppingCart,
  Undo2,
  FileText,
  Download,
  CalendarDays,
  ChevronDown,
  SlidersHorizontal,
  Layers,
  Banknote,
  ArrowRightLeft,
  CreditCard,
  Check,
  Clock,
  CircleCheck,
  Ellipsis,
} from "lucide-react";
import Link from "next/link";
import { ChevronLeft, ChevronRight, Loader2, Printer, RotateCcw, Search, X, XCircle } from "lucide-react";

import { Dialog, DialogContent, DialogTitle } from "@/components/ui/dialog";
import { PrintTicket, ticketFromSale, withFiscal } from "@/components/pos/print-ticket";
import { FISCAL_LABELS, FiscalStatusPanel, useOrderFiscal } from "@/components/fiscal/fiscal-status";
import { api, friendlyError, type BranchSettings, type PaymentMethod, type SaleHistoryRow } from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useBusinessInfo } from "@/lib/api/use-business";
import { formatCOP, formatTime } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

import { hasRefundable, RefundDialog } from "./refund-dialog";

const METHOD_LABELS: Record<PaymentMethod, string> = {
  EFECTIVO: "Efectivo",
  DATAFONO: "Datáfono",
  QR: "QR",
  TRANSFERENCIA: "Transferencia",
  CREDITO: "Crédito",
};

/** Fecha local de hoy en formato YYYY-MM-DD. */
function today(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
}

function StatusBadge({ row }: { row: Pick<SaleHistoryRow, "status" | "refunded_amount"> }) {
  if (row.status === "CANCELADA") {
    return (
      <span className="rounded-full bg-rose-50 px-2 py-0.5 text-xs font-semibold text-rose-700">Anulada</span>
    );
  }
  if (Number(row.refunded_amount) > 0) {
    return (
      <span className="rounded-full bg-amber-50 px-2 py-0.5 text-xs font-semibold text-amber-700">
        Con devolución
      </span>
    );
  }
  return (
    <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-xs font-semibold text-emerald-700">Cobrada</span>
  );
}

const tabs = ["Todas", "Pagadas", "A crédito", "Devueltas", "Anuladas"] as const;
const size = 12;
function group(row: SaleHistoryRow) {
  if (row.status === "CANCELADA") return "Anuladas";
  if (Number(row.refunded_amount) > 0) return "Devueltas";
  return row.methods.includes("CREDITO") ? "A crédito" : "Pagadas";
}
function pending(row: SaleHistoryRow) {
  return ["PENDIENTE", "EN_PROCESO", "ENVIADO"].includes(row.fiscal_status ?? "");
}
function payment(row: SaleHistoryRow) {
  return row.methods.length > 1 ? "Mixto" : (METHOD_LABELS[row.methods[0]] ?? "—");
}
function download(rows: SaleHistoryRow[]) {
  const lines = [
    ["Venta", "Fecha", "Cliente", "Responsable", "Método", "Total", "Devuelto", "Estado", "DIAN"],
    ...rows.map((r) => [
      r.receipt_number,
      r.created_at,
      r.customer_label,
      r.cashier_name ?? "",
      r.methods.map((m) => METHOD_LABELS[m]).join(", "),
      r.total,
      r.refunded_amount,
      group(r),
      r.fiscal_status ?? "",
    ]),
  ];
  const csv = lines
    .map((line) =>
      line
        .map(
          (v) =>
            '"' +
            String(v)
              .replace(/^(?=\s*[=+@-])/, "'")
              .replaceAll('"', '""') +
            '"',
        )
        .join(";"),
    )
    .join("\r\n");
  const a = document.createElement("a");
  a.href = URL.createObjectURL(new Blob(["\ufeff", csv], { type: "text/csv;charset=utf-8" }));
  a.download = "ventas.csv";
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

export function SalesScreen() {
  const branch = useCurrentBranch();
  const [from, start] = useState(today),
    [to, end] = useState(today);
  const [range, show] = useState(false);
  return (
    <section className="billing">
      <History
        key={JSON.stringify([branch.id, from, to])}
        from={from}
        to={to}
        dates={
          <>
            <button aria-expanded={range} onClick={() => show(!range)}>
              <CalendarDays size={17} />
              {from === today() && to === from ? "Hoy" : from === to ? from : from + " — " + to}
              <ChevronDown size={15} />
            </button>
            {range && (
              <div className="dates">
                <label>
                  Desde{" "}
                  <input
                    type="date"
                    value={from}
                    onChange={(e) => {
                      if (e.target.value) start(e.target.value);
                    }}
                  />
                </label>
                <label>
                  Hasta{" "}
                  <input
                    type="date"
                    value={to}
                    onChange={(e) => {
                      if (e.target.value) end(e.target.value);
                    }}
                  />
                </label>
                <button
                  onClick={() => {
                    start(today());
                    end(today());
                    show(false);
                  }}
                >
                  Hoy
                </button>
              </div>
            )}
          </>
        }
      />
    </section>
  );
}

function History({ from, to, dates }: { from: string; to: string; dates: React.ReactNode }) {
  const branch = useCurrentBranch();
  const can = useSession((s) => s.can);
  const [selected, setSelected] = useState<string | null>(null),
    [toast, setToast] = useState("");
  const [advanced, toggle] = useState(false),
    [page, setPage] = useState(1);
  const [tab, choose] = useState<string>("Todas");
  const [filters, set] = useState({ q: "", method: "", cashier: "", tax: "", since: "", until: "" });
  function filter(k: keyof typeof filters, v: string) {
    set({ ...filters, [k]: v });
    setPage(1);
  }
  function select(t: string) {
    choose(t);
    setPage(1);
  }
  const [version, reload] = useState(0);
  const [result, save] = useState<{ rows?: SaleHistoryRow[]; error?: string }>({});
  useEffect(() => {
    let live = true;
    async function load() {
      if (from > to) throw new Error("La fecha inicial debe ser anterior o igual a la final.");
      const rows = new Map<string, SaleHistoryRow>();
      for (let page = 1; live; page++) {
        const batch = await api.sales.history({ branch_id: branch.id, from, to, page, page_size: 100 });
        const before = rows.size;
        batch.items.forEach((r) => rows.set(r.id, r));
        if (rows.size >= batch.total_count) break;
        if (before === rows.size) throw new Error("El historial cambió. Vuelve a cargarlo.");
      }
      if (live) save({ rows: [...rows.values()] });
    }
    load().catch((e) => {
      if (live) save({ error: friendlyError(e) });
    });
    return () => {
      live = false;
    };
  }, [branch.id, from, to, version]);
  const all = result.rows ?? [];
  const staff = new Map(all.map((r) => [r.cashier_id, r.cashier_name]));
  const base = all.filter((r) => {
    const time = formatTime(r.created_at).slice(0, 5);
    return (
      [r.receipt_number, r.customer_label].some((s) => s.toLowerCase().includes(filters.q.trim().toLowerCase())) &&
      (!filters.method ||
        (filters.method === "mixed"
          ? r.methods.length > 1
          : r.methods.includes(filters.method as PaymentMethod))) &&
      (!filters.cashier || r.cashier_id === filters.cashier) &&
      (!filters.tax || (filters.tax === "waiting" ? pending(r) : r.fiscal_status === filters.tax)) &&
      (!filters.since || time >= filters.since) &&
      (!filters.until || time <= filters.until)
    );
  });
  const rows = base.filter(
    (r) =>
      tab === "Todas" ||
      (tab === "net" ? r.status !== "CANCELADA" && !r.methods.includes("CREDITO") : group(r) === tab),
  );
  const pages = Math.max(1, Math.ceil(rows.length / size)),
    current = Math.min(page, pages),
    offset = (current - 1) * size;
  const cards = [
    {
      name: "Ventas netas",
      icon: Coins,
      value: formatCOP(
        base
          .filter((r) => r.status !== "CANCELADA" && !r.methods.includes("CREDITO"))
          .reduce((a, r) => a + Number(r.total) - Number(r.refunded_amount), 0),
      ),
      target: "net",
    },
    { name: "Ventas", icon: ShoppingCart, value: base.length, target: "Todas" },
    {
      name: "Devoluciones",
      icon: Undo2,
      value: formatCOP(base.reduce((a, r) => a + Number(r.refunded_amount), 0)),
      target: "Devueltas",
    },
    { name: "Pendientes DIAN", icon: FileText, value: base.filter(pending).length, target: "waiting" },
  ];
  return (
    <>
      <header>
        <h1>Cobros y facturación</h1>
        {can("pos:refund") && (
          <Link href="/ordenes/devoluciones">
            <RotateCcw size={16} />
            Devoluciones
          </Link>
        )}
        <button className="export" disabled={!rows.length} onClick={() => download(rows)}>
          <Download size={17} />
          Exportar
        </button>
      </header>
      <div className="metrics">
        {cards.map(({ name, value, icon: Icon, target }) => (
          <button
            key={name}
            onClick={() => {
              filter("tax", target === "waiting" ? "waiting" : "");
              select(target === "waiting" ? "Todas" : target);
            }}
          >
            <i>
              <Icon size={22} />
            </i>
            <span>
              {name}
              <strong>{result.rows ? value : "—"}</strong>
            </span>
          </button>
        ))}
      </div>
      <div className="ledger">
        <div className="tabs">
          {tab === "net" && (
            <button aria-pressed="true" onClick={() => select("Todas")}>
              Sin crédito ni anuladas ×
            </button>
          )}
          {tabs.map((t) => (
            <button key={t} aria-pressed={t === tab} onClick={() => select(t)}>
              {t}
              {t === "Todas" ? " (" + base.length + ")" : ""}
            </button>
          ))}
        </div>
        <div className="tools">
          <label className="lookup">
            <Search size={18} />
            <input
              type="search"
              aria-label="Buscar venta o cliente"
              placeholder="Buscar venta o cliente"
              value={filters.q}
              onChange={(e) => filter("q", e.target.value)}
            />
          </label>
          {dates}
          <select
            aria-label="Método de pago"
            value={filters.method}
            onChange={(e) => filter("method", e.target.value)}
          >
            <option value="">Método de pago</option>
            {Object.entries(METHOD_LABELS).map(([k, v]) => (
              <option key={k} value={k}>
                {v}
              </option>
            ))}
            <option value="mixed">Mixto</option>
          </select>
          <button aria-expanded={advanced} onClick={() => toggle(!advanced)}>
            <SlidersHorizontal size={16} />
            Filtros
          </button>
          {advanced && (
            <div className="dates">
              {can("reports:read") && (
                <select
                  aria-label="Responsable"
                  value={filters.cashier}
                  onChange={(e) => filter("cashier", e.target.value)}
                >
                  <option value="">Todos los responsables</option>
                  {[...staff].map(
                    ([id, name]) =>
                      id && (
                        <option key={id} value={id}>
                          {name}
                        </option>
                      ),
                  )}
                </select>
              )}
              <select
                aria-label="Estado fiscal"
                value={filters.tax}
                onChange={(e) => filter("tax", e.target.value)}
              >
                <option value="">Estado fiscal</option>
                <option value="waiting">Pendientes DIAN</option>
                {Object.entries(FISCAL_LABELS).map(([k, v]) => (
                  <option key={k} value={k}>
                    {v}
                  </option>
                ))}
              </select>
              <label>
                Desde <input type="time" value={filters.since} onChange={(e) => filter("since", e.target.value)} />
              </label>
              <label>
                Hasta <input type="time" value={filters.until} onChange={(e) => filter("until", e.target.value)} />
              </label>
            </div>
          )}
          {Object.values(filters).some(Boolean) && (
            <button
              onClick={() => {
                set({ q: "", method: "", tax: "", cashier: "", since: "", until: "" });
                select("Todas");
              }}
            >
              Limpiar filtros <X size={14} />
            </button>
          )}
        </div>
        {toast && (
          <button onClick={() => setToast("")}>
            {toast}
            <X size={14} />
          </button>
        )}
        <div className="overflow-x-auto">
          <table>
            <thead>
              <tr>
                {["Venta", "Cliente", "Método", "Total", "Pago", "Documento", ""].map((t) => (
                  <th key={t}>{t}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.slice(offset, offset + size).map((r) => {
                const Icon =
                  r.methods.length > 1
                    ? Layers
                    : r.methods[0] === "EFECTIVO"
                      ? Banknote
                      : r.methods[0] === "TRANSFERENCIA"
                        ? ArrowRightLeft
                        : CreditCard;
                const fiscal = r.fiscal_status;
                return (
                  <tr key={r.id} onClick={() => setSelected(r.id)}>
                    <td>
                      <button onClick={() => setSelected(r.id)}>{r.receipt_number}</button>
                      <small>
                        {new Date(r.created_at).toLocaleDateString("es-CO")} · {formatTime(r.created_at)}
                      </small>
                    </td>
                    <td>{r.customer_label}</td>
                    <td>
                      <Icon size={16} />
                      {payment(r)}
                    </td>
                    <td>
                      {formatCOP(Number(r.total))}
                      {Number(r.refunded_amount) > 0 && <small>−{formatCOP(Number(r.refunded_amount))}</small>}
                    </td>
                    <td>
                      <span data-group={group(r)}>
                        {group(r) === "Pagadas" ? (
                          <>
                            <Check size={15} />
                            Pagada
                          </>
                        ) : group(r) === "Anuladas" ? (
                          "Anulada"
                        ) : group(r) === "Devueltas" ? (
                          "Con devolución"
                        ) : (
                          "A crédito"
                        )}
                      </span>
                    </td>
                    <td>
                      {pending(r) ? (
                        <>
                          <Clock size={16} color="#db8900" />
                          Pendiente DIAN
                        </>
                      ) : fiscal === "ACEPTADO" ? (
                        <>
                          <CircleCheck size={16} color="#00864e" />
                          POS electrónico
                        </>
                      ) : fiscal ? (
                        (FISCAL_LABELS[fiscal] ?? fiscal)
                      ) : (
                        "—"
                      )}
                    </td>
                    <td onClick={(e) => e.stopPropagation()}>
                      <DropdownMenu>
                        <DropdownMenuTrigger aria-label={"Opciones " + r.receipt_number}>
                          <Ellipsis size={20} />
                        </DropdownMenuTrigger>
                        <DropdownMenuContent align="end">
                          <DropdownMenuItem onClick={() => setSelected(r.id)}>
                            Ver detalle y comprobante
                          </DropdownMenuItem>
                          <DropdownMenuItem onClick={() => download([r])}>Exportar venta</DropdownMenuItem>
                        </DropdownMenuContent>
                      </DropdownMenu>
                    </td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
        {!rows.length && (
          <div className="blank">
            {result.error ? (
              <>
                {result.error}
                <button onClick={() => reload((v) => v + 1)}>Reintentar</button>
              </>
            ) : result.rows ? (
              <>
                <FileText size={30} />
                No hay ventas con estos filtros.
              </>
            ) : (
              <Loader2 className="animate-spin" />
            )}
          </div>
        )}
        <footer>
          <span>
            {rows.length ? offset + 1 : 0}–{Math.min(current * size, rows.length)} de {rows.length} ventas
          </span>
          <button aria-label="Anterior" disabled={current === 1} onClick={() => setPage(current - 1)}>
            <ChevronLeft size={16} />
          </button>
          {current}
          <button aria-label="Siguiente" disabled={current === pages} onClick={() => setPage(current + 1)}>
            <ChevronRight size={16} />
          </button>
        </footer>
      </div>
      <SaleDetailDialog
        orderId={selected}
        onClose={() => setSelected(null)}
        onChanged={(message) => {
          setToast(message);
          save({});
          reload((v) => v + 1);
        }}
      />
    </>
  );
}

function SaleDetailDialog({
  orderId,
  onClose,
  onChanged,
}: {
  orderId: string | null;
  onClose: () => void;
  onChanged: (message: string) => void;
}) {
  return (
    <Dialog open={orderId !== null} onOpenChange={(open) => !open && onClose()}>
      <DialogContent className="top-0 right-0 left-auto h-dvh max-w-full translate-x-0 translate-y-0 content-start overflow-y-auto rounded-none p-6 sm:max-w-xl">
        {orderId && <SaleDetailBody key={orderId} orderId={orderId} onChanged={onChanged} />}
      </DialogContent>
    </Dialog>
  );
}

function SaleDetailBody({ orderId, onChanged }: { orderId: string; onChanged: (message: string) => void }) {
  const branch = useCurrentBranch();
  const can = useSession((s) => s.can);
  const business = useBusinessInfo();
  const { data: detail, loading, error, reload } = useApi(() => api.sales.detail(orderId), orderId);
  const fiscal = useOrderFiscal(orderId);
  const { data: settings } = useApi<BranchSettings | null>(
    () => api.settings.get(branch.id).catch(() => null),
    `settings:${branch.id}`,
  );
  const [refundOpen, setRefundOpen] = useState(false);
  const [voidOpen, setVoidOpen] = useState(false);
  const [voidReason, setVoidReason] = useState("");
  const [voiding, setVoiding] = useState(false);
  const [voidError, setVoidError] = useState<string | null>(null);

  if (loading && !detail) {
    return <Loader2 className="mx-auto my-10 size-6 animate-spin text-slate-400" />;
  }
  if (error || !detail) {
    return <p className="rounded-xl bg-rose-50 p-3 text-sm text-rose-600">{friendlyError(error)}</p>;
  }

  const cancelled = detail.order.status === "CANCELADA";
  const ticket = withFiscal(
    ticketFromSale(detail, {
      cashier: detail.cashier_name,
      register: detail.register_name,
      customer: detail.customer?.name ?? detail.order.customer_alias ?? "Consumidor final",
      waiter: detail.waiter_name,
    }),
    fiscal.doc,
  );

  async function confirmVoid() {
    setVoiding(true);
    setVoidError(null);
    try {
      await api.sales.void(orderId, voidReason.trim());
      setVoidOpen(false);
      onChanged(`Venta ${detail?.receipt_number} anulada.`);
      reload();
    } catch (e) {
      setVoidError(friendlyError(e));
    } finally {
      setVoiding(false);
    }
  }

  return (
    <div className="space-y-5">
      <PrintTicket
        model={ticket}
        business={business}
        branchName={branch.name}
        widthMm={settings?.print.ticket_width_mm ?? 80}
      />
      <div className="flex items-start justify-between gap-3">
        <div>
          <DialogTitle className="text-xl font-bold">Venta {detail.receipt_number}</DialogTitle>
          <p className="text-sm text-slate-500">
            {ticket.customer} · {detail.cashier_name ?? "—"}
            {detail.register_name ? ` · ${detail.register_name}` : ""}
          </p>
        </div>
        {detail.payments.some((p) => p.method === "CREDITO") &&
        detail.order.status !== "CANCELADA" &&
        !Number(detail.order.refunded_amount) ? (
          <span>A crédito</span>
        ) : (
          <StatusBadge
            row={{ status: detail.order.status, refunded_amount: detail.order.refunded_amount ?? "0" }}
          />
        )}
      </div>

      <ul className="divide-y divide-slate-100 rounded-2xl border border-slate-200 text-sm">
        {detail.items.map((it) => (
          <li key={it.id} className="flex items-center justify-between gap-3 px-4 py-2.5">
            <div className="min-w-0">
              <p className="truncate font-medium">{it.name ?? it.custom_name}</p>
              <p className="text-xs text-slate-500">
                {Number(it.qty)} x {formatCOP(Number(it.unit_price))}
                {Number(it.line_discount ?? 0) > 0 && ` · descuento ${formatCOP(Number(it.line_discount))}`}
              </p>
            </div>
            <span className="font-semibold tabular-nums">{formatCOP(Number(it.line_total))}</span>
          </li>
        ))}
      </ul>

      <dl className="space-y-1 text-sm">
        <div className="flex justify-between text-slate-500">
          <dt>Subtotal</dt>
          <dd className="tabular-nums">{formatCOP(ticket.subtotal)}</dd>
        </div>
        {ticket.taxes.map((t) => (
          <div key={t.label} className="flex justify-between text-slate-500">
            <dt>{t.label}</dt>
            <dd className="tabular-nums">{formatCOP(t.amount)}</dd>
          </div>
        ))}
        {ticket.tip > 0 && (
          <div className="flex justify-between text-slate-500">
            <dt>Propina</dt>
            <dd className="tabular-nums">{formatCOP(ticket.tip)}</dd>
          </div>
        )}
        <div className="flex justify-between font-bold">
          <dt>Total</dt>
          <dd className="tabular-nums">{formatCOP(ticket.total)}</dd>
        </div>
        {detail.payments.map((p) => (
          <div key={p.id} className="flex justify-between text-slate-500">
            <dt>{METHOD_LABELS[p.method] ?? p.method}</dt>
            <dd className="tabular-nums">{formatCOP(Number(p.amount))}</dd>
          </div>
        ))}
        {!fiscal.doc && (
          <div className="flex justify-between text-slate-500">
            <dt>Documento electrónico</dt>
            <dd>
              {detail.fiscal_status ? (FISCAL_LABELS[detail.fiscal_status] ?? detail.fiscal_status) : "No aplica"}
            </dd>
          </div>
        )}
      </dl>

      {fiscal.doc && (
        <FiscalStatusPanel
          doc={fiscal.doc}
          canRetry={can("settings:write")}
          onRetried={() => {
            fiscal.reload();
            onChanged("Documento puesto otra vez en cola para la DIAN");
          }}
        />
      )}

      {detail.refunds.length > 0 && (
        <div className="space-y-2">
          <p className="text-xs font-semibold tracking-wider text-slate-500 uppercase">Devoluciones</p>
          {detail.refunds.map((r) => (
            <div key={r.id} className="flex justify-between rounded-xl bg-slate-50 px-3 py-2 text-sm">
              <span>
                {r.number} · {r.status.toLowerCase()}
              </span>
              <span className="tabular-nums">{formatCOP(Number(r.total))}</span>
            </div>
          ))}
        </div>
      )}

      <div className="flex flex-wrap gap-2">
        <button
          onClick={() => window.print()}
          className="flex h-11 items-center gap-2 rounded-full border border-slate-200 px-4 text-sm font-medium hover:bg-slate-50"
        >
          <Printer className="size-4" /> Reimprimir
        </button>
        {!cancelled && can("pos:sell") && hasRefundable(detail) && (
          <button
            onClick={() => setRefundOpen(true)}
            className="flex h-11 items-center gap-2 rounded-full border border-slate-200 px-4 text-sm font-medium hover:bg-slate-50"
          >
            <RotateCcw className="size-4" /> Devolver
          </button>
        )}
        {!cancelled && can("pos:refund") && (
          <button
            onClick={() => setVoidOpen((v) => !v)}
            className="flex h-11 items-center gap-2 rounded-full border border-rose-200 px-4 text-sm font-medium text-rose-600 hover:bg-rose-50"
          >
            <XCircle className="size-4" /> Anular
          </button>
        )}
      </div>

      {voidOpen && (
        <div className="space-y-3 rounded-2xl border border-rose-200 bg-rose-50/50 p-4">
          <label className="block space-y-1.5">
            <span className="text-sm font-medium">Motivo de la anulación</span>
            <input
              value={voidReason}
              onChange={(e) => setVoidReason(e.target.value)}
              maxLength={200}
              className="h-11 w-full rounded-xl border border-slate-200 bg-white px-3 text-sm"
            />
          </label>
          {voidError && <p className="text-sm text-rose-600">{voidError}</p>}
          <button
            onClick={confirmVoid}
            disabled={voiding || voidReason.trim().length < 3}
            className={cn(
              "flex h-10 items-center gap-2 rounded-full bg-rose-600 px-4 text-sm font-semibold text-white",
              "disabled:opacity-40",
            )}
          >
            {voiding && <Loader2 className="size-4 animate-spin" />}
            Confirmar anulación
          </button>
        </div>
      )}

      <RefundDialog
        detail={detail}
        open={refundOpen}
        onOpenChange={setRefundOpen}
        onDone={(message) => {
          onChanged(message);
          reload();
        }}
      />
    </div>
  );
}
