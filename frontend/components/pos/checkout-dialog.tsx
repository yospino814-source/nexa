"use client";

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Banknote, Check, PlusCircle, Printer } from "lucide-react";

import {
  api,
  ApiError,
  friendlyError,
  type CheckoutRequest,
  type CheckoutResponse,
  type CreditFrequency,
  type CreditPlan,
  type CustomerDetail,
  type PaymentMethod,
  type QuoteResponse,
  type SchedulePreview,
  type Waiter,
} from "@/lib/api";
import { USE_MOCKS } from "@/lib/api/client";
import { useApi } from "@/lib/api/use-api";
import { useBusinessInfo } from "@/lib/api/use-business";
import { formatCOP } from "@/lib/format";
import { DELIVERY_LINE_NAME, toSaleDelivery, toSaleItems, useCart, type CartLine } from "@/lib/stores/cart";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { FiscalStatusPanel, useOrderFiscal } from "@/components/fiscal/fiscal-status";

import { CustomerDialog } from "./customer-dialog";
import { PrintTicket, useTicketPaper, ticketFromSale, withFiscal, type TicketMeta } from "./print-ticket";

/**
 * Efectivo rápido (F1.14): el total exacto y ceil(total / d) * d para
 * d = 1.000, 5.000, 10.000, 20.000 y 50.000, sin repetidos ni menores al total,
 * de menor a mayor.
 */
export function quickAmounts(total: number): number[] {
  if (total <= 0) return [0];
  const rounded = [1_000, 5_000, 10_000, 20_000, 50_000]
    .map((d) => Math.ceil(total / d) * d)
    .filter((amount) => amount > total);
  return [total, ...[...new Set(rounded)].sort((a, b) => a - b)];
}

function formatDecimalCOP(amount: number): string {
  return new Intl.NumberFormat("es-CO", { minimumFractionDigits: 2, maximumFractionDigits: 2 }).format(amount);
}

/** Medio elegido en el cobro: uno de los de la API o "Mixto" (varios a la vez). */
type Mode = PaymentMethod | "MIXTO";

/** Íconos de los medios de pago (trazos del prototipo). */
const MODE_ICON: Record<Mode, ReactNode> = {
  EFECTIVO: (
    <>
      <rect x="2" y="5" width="20" height="14" rx="2" />
      <circle cx="12" cy="12" r="3" />
      <path d="M5 12h1m12 0h1" />
    </>
  ),
  DATAFONO: (
    <>
      <rect x="2" y="5" width="20" height="14" rx="2" />
      <path d="M2 10h20m-16 5h4" />
    </>
  ),
  QR: (
    <>
      <rect x="6" y="2" width="12" height="20" rx="3" />
      <path d="M10 18h4m-5-9 2 2 4-4" />
    </>
  ),
  TRANSFERENCIA: <path d="M4 7h15l-4-4m4 4-4 4M20 17H5l4-4m-4 4 4 4" />,
  CREDITO: (
    <>
      <path d="M6 2h12v20l-3-2-3 2-3-2-3 2z" />
      <path d="M9 7h6M9 11h6M9 15h4" />
    </>
  ),
  MIXTO: (
    <>
      <rect x="3" y="3" width="8" height="8" rx="2" />
      <rect x="13" y="13" width="8" height="8" rx="2" />
      <path d="M16 3h5v5M3 16v5h5" />
    </>
  ),
};

const MODE_LABEL: Record<Mode, string> = {
  EFECTIVO: "Efectivo",
  DATAFONO: "Datáfono",
  QR: "Nequi",
  TRANSFERENCIA: "Transferencia",
  CREDITO: "Fiado",
  MIXTO: "Mixto",
};

const VERIFY_TITLE: Partial<Record<Mode, string>> = {
  DATAFONO: "Cobro por datáfono",
  QR: "Pago por Nequi",
  TRANSFERENCIA: "Transferencia bancaria",
};

function ModeIcon({ mode }: { mode: Mode }) {
  return (
    <svg
      width={20}
      height={20}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {MODE_ICON[mode]}
    </svg>
  );
}

const digitsOf = (v: string) => {
  const d = v.replace(/\D/g, "");
  return d ? Number(d) : 0;
};

type Receipt = {
  recordedAt: Date;
  response: CheckoutResponse;
  lines: CartLine[];
  received: number;
  method: PaymentMethod;
  creditPlan?: CreditPlan | null;
};

type FeaturesHolder = {
  features?: {
    uses_credit?: boolean;
    [key: string]: unknown;
  };
};

/** Pantalla 14: cobro rápido (diseño `fastpay`) + comprobante + fiado (F3.2). */
export function CheckoutDialog({
  open,
  onOpenChange,
  lines,
  initialMethod,
  branchId,
  tipsEnabled = false,
  suggestedTipPct = 0,
  ticketWidth = 80,
  registerName = null,
  usesCredit: propUsesCredit,
  onCompleted,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  lines: CartLine[];
  initialMethod: PaymentMethod;
  branchId: string;
  /** Ajuste `tips.enabled` de la sucursal (F1.10). */
  tipsEnabled?: boolean;
  /** Ajuste `tips.suggested_pct` (porcentaje sobre el subtotal). */
  suggestedTipPct?: number;
  /** Ajuste `print.ticket_width_mm` (F1.15). */
  ticketWidth?: number;
  /** Caja del turno abierto, para la tirilla. */
  registerName?: string | null;
  /** Bandera `features.uses_credit` de la sucursal (R5.4). */
  usesCredit?: boolean;
  onCompleted: () => void;
}) {
  const [picker, setPicker] = useState<"customer" | "credit" | null>(null);
  const quoteLoading = useCart(s => s.quoteLoading);
  const quoteError = useCart(s => s.quoteError);
  const dialogRef = useRef<HTMLDialogElement>(null);
  const [mode, setMode] = useState<Mode>("EFECTIVO");
  const [received, setReceived] = useState<number | null>(null);
  const [verified, setVerified] = useState(false);
  const [parts, setParts] = useState<Partial<Record<PaymentMethod, number>>>({});
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [receipt, setReceipt] = useState<Receipt | null>(null);

  // Clave de idempotencia: la del carrito. Se reusa en cada reintento (y al
  // retomar una venta en espera) para que nada se cobre dos veces.
  const saleId = useCart((s) => s.saleId);
  const quote = useCart((s) => s.quote);
  const setQuote = useCart((s) => s.setQuote);
  const customer = useCart((s) => s.customer);
  const customerAlias = useCart((s) => s.customerAlias);
  const couponCode = useCart((s) => s.couponCode);
  const pendingOwnerPin = useCart((s) => s.pendingOwnerPin);
  const setPendingOwnerPin = useCart((s) => s.setPendingOwnerPin);
  const delivery = useCart((s) => s.delivery);
  const orderNote = useCart((s) => s.orderNote);
  const cashierName = useSession((s) => s.name);
  const branch = useCurrentBranch();

  const branches = useSession((s) => s.branches);
  const currentBranch = branches.find((b) => b.id === branchId);
  const { data: branchSettings } = useApi(
    () => (open && branchId ? api.settings.get(branchId) : Promise.resolve(null)),
    `checkout-settings-${branchId}`,
  );
  const usesCredit =
    propUsesCredit ??
    Boolean(
      (currentBranch as FeaturesHolder | undefined)?.features?.uses_credit ??
      (branchSettings as FeaturesHolder | null)?.features?.uses_credit,
    );

  const can = useSession((s) => s.can);
  const canCreditSell = can("credit:sell");
  const canCreditOverride = can("credit:override");
  const hasCustomer = Boolean(customer?.id);
  const creditAllowed = usesCredit && hasCustomer && canCreditSell;

  const [customerDetail, setCustomerDetail] = useState<CustomerDetail | null>(null);
  const [pinRetryError, setPinRetryError] = useState(false);
  const hasManualDiscount = lines.some((l) => (l.discountPct ?? 0) > 0);
  const needsOwnerPin = !can("pos:discount") && hasManualDiscount;

  // Propina y mesero
  const [tipMode, setTipMode] = useState<"NONE" | "SUGGESTED" | "CUSTOM">("NONE");
  const [customTip, setCustomTip] = useState(0);
  const [waiterId, setWaiterId] = useState<string | null>(null);
  const [waiters, setWaiters] = useState<Waiter[]>([]);

  const defaultDueDate = useMemo(() => {
    const d = new Date();
    d.setDate(d.getDate() + 30);
    return d.toISOString().slice(0, 10);
  }, []);

  // En cuotas
  const [hasInstallments, setHasInstallments] = useState(false);
  const [installments, setInstallments] = useState(1);
  const [frequency, setFrequency] = useState<CreditFrequency>("MENSUAL");
  const [firstDueDate, setFirstDueDate] = useState(defaultDueDate);
  const [schedulePreview, setSchedulePreview] = useState<SchedulePreview | null>(null);

  // Autorización (override)
  const [creditErrorData, setCreditErrorData] = useState<{ code: string; data?: unknown } | null>(null);
  const [showOverrideForm, setShowOverrideForm] = useState(false);
  const [overrideReason, setOverrideReason] = useState("");
  const [overrideError, setOverrideError] = useState<string | null>(null);

  const todayStr = useMemo(() => new Date().toISOString().slice(0, 10), []);

  // Diálogo nativo del diseño: se abre y se cierra con la prop `open`.
  useEffect(() => {
    const d = dialogRef.current;
    if (!d) return;
    if (open && !picker && !d.open) d.showModal();
    if ((!open || picker) && d.open) d.close();
  }, [open, picker]);

  useEffect(() => {
    if (!open || !tipsEnabled) return;
    let alive = true;
    api.users
      .waiters(branchId)
      .then((list) => alive && setWaiters(list))
      .catch(() => alive && setWaiters([]));
    return () => {
      alive = false;
    };
  }, [open, tipsEnabled, branchId]);

  // Cargar cliente para datos de cupo
  useEffect(() => {
    if (!open || !customer?.id) return;
    let alive = true;
    api.customers
      .get(customer.id)
      .then((c) => alive && setCustomerDetail(c))
      .catch(() => alive && setCustomerDetail(null));
    return () => {
      alive = false;
    };
  }, [open, customer?.id]);

  // Totales de la última cotización
  const saleTotal = Number(quote?.total ?? 0);
  const subtotal = Number(quote?.subtotal ?? 0);
  const units = lines.reduce((s, l) => s + l.qty, 0);
  const suggestedTip = Math.round((subtotal * suggestedTipPct) / 100);
  const tip = !tipsEnabled ? 0 : tipMode === "SUGGESTED" ? suggestedTip : tipMode === "CUSTOM" ? customTip : 0;
  const total = saleTotal + tip;

  // Al abrir se reinicia con el método inicial.
  const [lastOpen, setLastOpen] = useState(open);
  if (open !== lastOpen) {
    setLastOpen(open);
    setPicker(null);
    if (open) {
      setMode(initialMethod === "CREDITO" && !creditAllowed ? "EFECTIVO" : initialMethod);
      setReceived(null);
      setVerified(false);
      setParts({});
      setError(null);
      setReceipt(null);
      setTipMode("NONE");
      setCustomTip(0);
      setWaiterId(null);
      setHasInstallments(false);
      setInstallments(1);
      setFrequency("MENSUAL");
      setFirstDueDate(defaultDueDate);
      setSchedulePreview(null);
      setCreditErrorData(null);
      setShowOverrideForm(false);
      setOverrideReason("");
      setOverrideError(null);
    }
  }

  // Fiado permite elegir el cliente antes de confirmar el pago.
  const modes: Mode[] = [
    "EFECTIVO",
    "DATAFONO",
    "TRANSFERENCIA",
    "MIXTO",
    ...(usesCredit && canCreditSell ? ["CREDITO" as const] : []),
  ];
  const mixedMethods: PaymentMethod[] = [
    "EFECTIVO",
    "DATAFONO",
    "QR",
    "TRANSFERENCIA",
    ...(creditAllowed ? ["CREDITO" as const] : []),
  ];

  // Líneas de pago que se envían según el medio elegido.
  const payments: { method: PaymentMethod; amount: number }[] =
    mode === "MIXTO"
      ? mixedMethods.filter((m) => (parts[m] ?? 0) > 0).map((m) => ({ method: m, amount: parts[m] ?? 0 }))
      : [{ method: mode, amount: total }];

  const creditAmount = payments.find((p) => p.method === "CREDITO")?.amount ?? 0;
  const activeCustomerDetail = open && customer?.id && customerDetail?.id === customer.id ? customerDetail : null;
  const creditLimit = Number(activeCustomerDetail?.credit_limit ?? 0);
  const creditAvailable = Number(activeCustomerDetail?.credit_available ?? 0);
  const activeSchedulePreview = hasInstallments && creditAmount > 0 ? schedulePreview : null;

  // Recalcular vista previa de cronograma (400 ms debounce)
  useEffect(() => {
    if (!hasInstallments || creditAmount <= 0) return;
    const timer = setTimeout(() => {
      api.credit
        .schedulePreview({
          principal: String(creditAmount),
          installments,
          frequency,
          first_due_date: firstDueDate,
          interest_rate_monthly: "0",
          interest_type: "SIMPLE",
        })
        .then(setSchedulePreview)
        .catch(() => setSchedulePreview(null));
    }, 400);
    return () => clearTimeout(timer);
  }, [hasInstallments, installments, frequency, firstDueDate, creditAmount]);

  const cashReceived = received ?? 0;
  const mixedSum = payments.reduce((s, p) => s + p.amount, 0);
  const applied =
    mode === "EFECTIVO"
      ? Math.min(total, cashReceived)
      : mode === "MIXTO"
        ? mixedSum
        : mode === "CREDITO"
          ? total
          : verified
            ? total
            : 0;
  const cashChange = mode === "EFECTIVO" ? Math.max(0, cashReceived - total) : 0;
  const creditOk = creditAmount === 0 || creditLimit > 0;
  const paymentValid =
    mode === "EFECTIVO"
      ? cashReceived >= total
      : mode === "MIXTO"
        ? mixedSum === total && payments.length >= 2
        : mode === "CREDITO"
          ? true
          : verified;
  const canConfirm = !submitting && !picker && !quoteLoading && !!quote && total > 0 && paymentValid && creditOk && (creditAmount === 0 || creditAllowed);
  const mixedError =
    mode === "MIXTO" && mixedSum > total
      ? "El total distribuido supera el valor a cobrar."
      : mode === "MIXTO" && mixedSum === total && payments.length < 2
        ? "Elige al menos dos medios para el pago mixto."
        : null;

  function chooseMode(m: Mode) {
    setMode(m);
    setReceived(null);
    setVerified(false);
    setParts({});
    setError(null);
    setCreditErrorData(null);
    setShowOverrideForm(false);
  }

  async function confirm(overrideReasonParam?: string) {
    if (picker || quoteLoading || !quote || submitting || (creditAmount > 0 && !creditAllowed)) return;
    if (!overrideReasonParam && !canConfirm) return;
    setSubmitting(true);
    setError(null);
    setOverrideError(null);

    const creditPlanPayload: CreditPlan | null =
      creditAmount > 0 && hasInstallments
        ? {
            installments,
            frequency,
            first_due_date: firstDueDate,
            interest_rate_monthly: "0",
            interest_type: "SIMPLE",
          }
        : null;

    const requestBody: CheckoutRequest = {
      id: saleId,
      branch_id: branchId,
      items: toSaleItems(lines, delivery),
      // En efectivo solo se envía lo recibido: el servidor calcula la devuelta.
      payments: payments.map((p) => ({
        method: p.method,
        amount: mode === "EFECTIVO" ? String(cashReceived) : String(p.amount),
      })),
      quoted_total: String(total),
      tip_amount: tip > 0 ? String(tip) : null,
      tip_waiter_id: tip > 0 ? waiterId : null,
      customer_id: customer?.id ?? null,
      customer_alias: customerAlias ?? null,
      coupon_code: couponCode ?? null,
      credit_plan: creditPlanPayload,
      credit_override_reason: overrideReasonParam ?? null,
      discount_owner_pin: needsOwnerPin && pendingOwnerPin ? pendingOwnerPin : null,
      note: orderNote.trim() || null,
      delivery: toSaleDelivery(delivery),
    };

    try {
      const response = await api.sales.checkout(requestBody);
      setPendingOwnerPin(null);
      setPinRetryError(false);
      setReceipt({
        recordedAt: new Date(),
        response,
        lines,
        received: mode === "EFECTIVO" ? cashReceived : total,
        method: payments[0]?.method ?? "EFECTIVO",
        creditPlan: creditPlanPayload,
      });
      setCreditErrorData(null);
      setShowOverrideForm(false);
    } catch (e) {
      if (e instanceof ApiError) {
        if (e.code === "PIN_WRONG" || e.code === "PIN_LOCKED" || e.code === "PIN_NOT_SET") {
          setPendingOwnerPin(null);
          setPinRetryError(e.code === "PIN_WRONG");
        } else {
          setPinRetryError(false);
        }
        if (e.code === "PRICE_CHANGED" && e.data) {
          const fresh = e.data as QuoteResponse;
          setQuote({ ...fresh, total: String(Number(fresh.total) - Number(fresh.tip_amount ?? 0)) });
        }
        let msg = friendlyError(e);
        if (
          e.code === "CREDIT_LIMIT_EXCEEDED" &&
          (e.data as { available?: string | number } | undefined)?.available != null
        ) {
          msg += ` Disponible: ${formatCOP(Number((e.data as { available: string | number }).available))}`;
          setCreditErrorData({ code: e.code, data: e.data });
        } else if (e.code === "CREDIT_BLOCKED_OVERDUE" && (e.data as { days?: number } | undefined)?.days != null) {
          msg += ` Días de mora: ${(e.data as { days: number }).days}`;
          setCreditErrorData({ code: e.code, data: e.data });
        } else {
          setCreditErrorData(null);
          setShowOverrideForm(false);
        }
        setError(msg);
      } else {
        setError(friendlyError(e));
        setCreditErrorData(null);
        setShowOverrideForm(false);
      }
    } finally {
      setSubmitting(false);
    }
  }

  function finish() {
    onCompleted();
    onOpenChange(false);
  }

  function close() {
    if (receipt) finish();
    else onOpenChange(false);
  }

  const quoteLines = quote?.lines ?? [];
  const discount = Number(quote?.discount_total ?? 0);
  const tax = Number(quote?.tax_total ?? 0);

  return (
    <>
    <CustomerDialog
      open={open && !!picker}
      onOpenChange={value => { if (!value) setPicker(null); }}
      currentCustomer={customer}
      currentAlias={null}
      allowAliasSales={false}
      onSelectAlias={() => {}}
      onSelectCustomer={selected => {
        if (selected?.id !== customer?.id) setCustomerDetail(null);
        useCart.getState().setQuoteLoading(true);
        useCart.getState().setCustomer(selected);
        chooseMode(picker === "credit" && selected ? "CREDITO" : "EFECTIVO");
      }}
    />
    <dialog
      ref={dialogRef}
      className="fastpay"
      aria-label={receipt ? "Venta registrada" : "Cobrar venta"}
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => {
        if (e.key === "F4" && !receipt && !submitting) {
          e.preventDefault();
          setPicker("customer");
          return;
        }
        if (e.key === "F10") {
          e.preventDefault();
          if (!receipt) {
            setMode("EFECTIVO");
            setParts({});
            setReceived(total);
          }
          return;
        }
        if (e.key !== "Enter") return;
        const tag = (e.target as HTMLElement).tagName;
        if (tag === "TEXTAREA" || tag === "SELECT" || tag === "BUTTON") return;
        e.preventDefault();
        if (receipt) finish();
        else if (!showOverrideForm) confirm();
      }}
    >
      {open && receipt && (
        <div className="fpreceipt">
          <ReceiptView
            receipt={receipt}
            meta={{
              cashier: cashierName,
              register: registerName,
              customer: customerLabel(customer, customerAlias),
              waiter: waiters.find((w) => w.user_id === waiterId)?.full_name ?? null,
              creditPlan: receipt.creditPlan,
            }}
            widthMm={ticketWidth}
            onNewSale={finish}
          />
        </div>
      )}

      {open && !receipt && (
        <>
          <div className="fphead">
            <div>
              <h2>Cobrar venta</h2>
              <div className="fpsub">
                {units === 1 ? "1 unidad" : `${units} unidades`} · {branch.name}
                {delivery.mode === "DOMICILIO" ? " · a domicilio" : ""}
              </div>
            </div>
            <button type="button" className="fpclose" aria-label="Cerrar cobro" onClick={close}>
              ×
            </button>
          </div>

          <div className="fpgrid">
            <section className="fpleft">
              <h3>Resumen de la venta</h3>
              <div className="fpitems">
                {quoteLines.map((ql, i) => (
                  <div key={i} className="fprow">
                    <div>
                      <b>{lines[i]?.name ?? ql.name ?? DELIVERY_LINE_NAME}</b>
                      <div className="fpsub">
                        {Number(ql.qty)} × {formatCOP(Number(ql.unit_price))}
                        {lines[i]?.note ? ` · “${lines[i]?.note}”` : ""}
                      </div>
                    </div>
                    <b>{formatCOP(Number(ql.line_total))}</b>
                  </div>
                ))}
              </div>
              {discount > 0 && (
                <div className="fprow">
                  <span>Descuentos</span>
                  <b>−{formatCOP(discount)}</b>
                </div>
              )}
              <div className="fprow">
                <span>Subtotal</span>
                <b>{formatCOP(subtotal)}</b>
              </div>
              {tax > 0 && (
                <div className="fprow">
                  <span>Impuestos</span>
                  <b>{formatCOP(tax)}</b>
                </div>
              )}

              {tipsEnabled && (
                <>
                  <div className="fprow">
                    <span>Propina voluntaria</span>
                    <b>{formatCOP(tip)}</b>
                  </div>
                  <div className="fptip">
                    {(
                      [
                        ["NONE", "Sin propina"],
                        ["SUGGESTED", `${suggestedTipPct} %`],
                        ["CUSTOM", "Otro valor"],
                      ] as const
                    ).map(([m, label]) => (
                      <button
                        key={m}
                        type="button"
                        className={tipMode === m ? "on" : ""}
                        onClick={() => {
                          setTipMode(m);
                          setReceived(null);
                          setParts({});
                        }}
                      >
                        {label}
                      </button>
                    ))}
                  </div>
                  {tipMode === "CUSTOM" && (
                    <input
                      inputMode="numeric"
                      aria-label="Valor de la propina"
                      value={customTip ? customTip.toLocaleString("es-CO") : ""}
                      placeholder="0"
                      onChange={(e) => setCustomTip(digitsOf(e.target.value))}
                    />
                  )}
                  {tip > 0 && (
                    <label className="fpfield">
                      Mesero
                      <select value={waiterId ?? ""} onChange={(e) => setWaiterId(e.target.value || null)}>
                        <option value="">Sin mesero</option>
                        {waiters.map((w) => (
                          <option key={w.user_id} value={w.user_id}>
                            {w.full_name}
                          </option>
                        ))}
                      </select>
                    </label>
                  )}
                  <div className="fpsub">Solo si el cliente acepta.</div>
                </>
              )}

              <div className="fpsum">
                <div className="fprow">
                  <b>Total a cobrar</b>
                  <span className="fpbig">{formatCOP(total)}</span>
                </div>
              </div>

              <div className="fpdoc">
                <div className="fpsub">Documento de la venta</div>
                <b>{customer ? `A nombre de ${customer.name}` : "Consumidor final"}</b>
                {orderNote.trim() && <div className="fpsub">Observación: {orderNote.trim()}</div>}
                <button type="button" disabled={submitting} onClick={() => setPicker("customer")}>
                  {customer ? "Cambiar cliente" : "＋ Cliente o factura electrónica (F4)"}
                </button>
                {quoteLoading && <p role="status">Actualizando precios…</p>}
                {quoteError && <p role="alert">{quoteError}</p>}
              </div>
            </section>

            <section className="fpright">
              <h3>Método de pago</h3>
              <div className="fpmethods">
                {modes.map((m) => (
                  <button
                    key={m}
                    type="button"
                    className="fpmethod"
                    aria-pressed={mode === m || (m === "TRANSFERENCIA" && mode === "QR")}
                    disabled={submitting}
                    onClick={() => {
                      if (m === "TRANSFERENCIA" && mode === "QR") return;
                      if (m === "CREDITO" && !hasCustomer) setPicker("credit");
                      else chooseMode(m);
                    }}
                  >
                    <ModeIcon mode={m} />
                    <span>{MODE_LABEL[m]}</span>
                  </button>
                ))}
              </div>

              {(mode === "TRANSFERENCIA" || mode === "QR") && (
                <div role="group" aria-label="Tipo de transferencia" className="fptransfer">
                  {(["TRANSFERENCIA", "QR"] as const).map((channel) => (
                    <button
                      key={channel}
                      type="button"
                      aria-pressed={mode === channel}
                      disabled={submitting}
                      onClick={() => mode !== channel && chooseMode(channel)}
                    >
                      <ModeIcon mode={channel} />
                      {channel === "QR" ? "Nequi" : "Banco"}
                    </button>
                  ))}
                </div>
              )}
              <div className="fppaid">
                <span>Aplicado {formatCOP(applied)}</span>
                <b>
                  {applied > total ? `Exceso: ${formatCOP(applied - total)}` : `Saldo: ${formatCOP(total - applied)}`}
                </b>
              </div>
              <div className="fpbar">
                <i style={{ width: `${total ? Math.min(100, (applied / total) * 100) : 100}%` }} />
              </div>

              {mode === "EFECTIVO" && (
                <>
                  <label htmlFor="fpReceived">Efectivo recibido (COP)</label>
                  <div className="fpquick">
                    {quickAmounts(total)
                      .slice(1, 4)
                      .map((n) => (
                        <button key={n} type="button" onClick={() => setReceived(n)}>
                          {formatCOP(n)}
                        </button>
                      ))}
                    <button type="button" onClick={() => setReceived(total)}>
                      Exacto
                    </button>
                  </div>
                  <input
                    id="fpReceived"
                    autoFocus
                    inputMode="numeric"
                    placeholder="0"
                    value={received == null ? "" : received.toLocaleString("es-CO")}
                    onChange={(e) => setReceived(e.target.value.trim() ? digitsOf(e.target.value) : null)}
                  />
                  <div className="fpchange">
                    <span>Devuelta</span>
                    <b>{formatCOP(cashChange)}</b>
                  </div>
                </>
              )}

              {(mode === "DATAFONO" || mode === "QR" || mode === "TRANSFERENCIA") && (
                <>
                  <div className="fpmutedbox">
                    <b>{VERIFY_TITLE[mode]}</b>
                    <br />
                    Verifica que el pago se haya recibido antes de confirmar.
                  </div>
                  <label className="fpcheck">
                    <input type="checkbox" checked={verified} onChange={(e) => setVerified(e.target.checked)} />
                    Confirmo que recibí el pago
                  </label>
                </>
              )}

              {mode === "MIXTO" && (
                <>
                  <div className="fpmutedbox">
                    Reparte el total entre dos o más medios. Registra el valor aplicado a la venta, no el billete
                    recibido.
                  </div>
                  {mixedMethods.map((m) => (
                    <label key={m} className="fpmixedrow">
                      <span>{m === "QR" ? "Transferencia · Nequi" : m === "TRANSFERENCIA" ? "Transferencia · Banco" : MODE_LABEL[m]}</span>
                      <input
                        inputMode="numeric"
                        aria-label={`Valor ${MODE_LABEL[m]}`}
                        placeholder="0"
                        value={parts[m] ? (parts[m] ?? 0).toLocaleString("es-CO") : ""}
                        onChange={(e) => setParts((p) => ({ ...p, [m]: digitsOf(e.target.value) }))}
                      />
                    </label>
                  ))}
                  <div className="fpchange">
                    <span>Saldo por distribuir</span>
                    <b>{formatCOP(Math.abs(total - mixedSum))}</b>
                  </div>
                </>
              )}

              {creditAmount > 0 && (
                <div className="fpcredit">
                  {creditLimit === 0 ? (
                    <p className="fperror">Este cliente no tiene cupo de fiado.</p>
                  ) : (
                    <>
                      <div className="fpsub">
                        Fiado {formatCOP(creditAmount)} · cupo disponible {formatCOP(creditAvailable)}
                      </div>
                      <label className="fpcheck">
                        <input
                          type="checkbox"
                          checked={hasInstallments}
                          onChange={(e) => setHasInstallments(e.target.checked)}
                        />
                        En cuotas
                      </label>
                      {hasInstallments && (
                        <div className="fpdocfields">
                          <label>
                            Cuotas
                            <input
                              type="number"
                              min={1}
                              max={60}
                              value={installments}
                              onChange={(e) => {
                                const v = parseInt(e.target.value, 10);
                                setInstallments(Number.isNaN(v) ? 1 : Math.max(1, Math.min(60, v)));
                              }}
                            />
                          </label>
                          <label>
                            Frecuencia
                            <select value={frequency} onChange={(e) => setFrequency(e.target.value as CreditFrequency)}>
                              <option value="SEMANAL">Semanal</option>
                              <option value="QUINCENAL">Quincenal</option>
                              <option value="MENSUAL">Mensual</option>
                            </select>
                          </label>
                          <label>
                            Primera cuota
                            <input
                              type="date"
                              min={todayStr}
                              value={firstDueDate}
                              onChange={(e) => setFirstDueDate(e.target.value)}
                            />
                          </label>
                        </div>
                      )}
                      {activeSchedulePreview && activeSchedulePreview.installments.length > 0 && (
                        <div className="fpschedule">
                          {activeSchedulePreview.installments.map((inst) => (
                            <div key={inst.n} className="fprow">
                              <span>
                                Cuota {inst.n} · {inst.due_date}
                              </span>
                              <b>${formatDecimalCOP(Number(inst.amount))}</b>
                            </div>
                          ))}
                        </div>
                      )}
                    </>
                  )}
                </div>
              )}

              <div className="fperror" role="status">
                {mixedError}
                {error && <p>{error}</p>}
                {error && pinRetryError && needsOwnerPin && (
                  <label className="fpfield">
                    Pídele al dueño que digite su PIN para aplicar este descuento
                    <input
                      type="password"
                      inputMode="numeric"
                      maxLength={6}
                      value={pendingOwnerPin ?? ""}
                      onChange={(e) => setPendingOwnerPin(e.target.value.replace(/\D/g, "").slice(0, 6) || null)}
                      placeholder="PIN de 4 a 6 números"
                    />
                  </label>
                )}
                {error &&
                  creditErrorData &&
                  (canCreditOverride ? (
                    !showOverrideForm ? (
                      <button type="button" className="fpback" onClick={() => setShowOverrideForm(true)}>
                        Autorizar igual
                      </button>
                    ) : (
                      <label className="fpfield">
                        Motivo de la autorización
                        <input
                          type="text"
                          autoFocus
                          value={overrideReason}
                          onChange={(e) => {
                            setOverrideReason(e.target.value);
                            setOverrideError(null);
                          }}
                        />
                        {overrideError && <span>{overrideError}</span>}
                        <button
                          type="button"
                          className="fpconfirm"
                          disabled={submitting}
                          onClick={() => {
                            const trimmed = overrideReason.trim();
                            if (trimmed.length < 3 || trimmed.length > 200) {
                              setOverrideError("El motivo debe tener entre 3 y 200 caracteres.");
                              return;
                            }
                            confirm(trimmed);
                          }}
                        >
                          Autorizar y cobrar
                        </button>
                      </label>
                    )
                  ) : (
                    <p>Pídele a un supervisor que autorice la venta.</p>
                  ))}
              </div>

              <button type="button" className="fpconfirm" onClick={() => confirm()} disabled={!canConfirm}>
                {submitting ? "Cobrando…" : mode === "CREDITO" ? `Registrar fiado ${formatCOP(total)}` : `Cobrar ${formatCOP(total)}`}
              </button>
              <button type="button" className="fpback" onClick={close}>
                Cancelar y volver a la venta
              </button>
            </section>
          </div>

          <div className="fpfoot">
            {USE_MOCKS ? "Modo demo · no procesa dinero ni emite documentos fiscales reales. " : ""}
            Cajero en turno: {cashierName} · Enter cobra · F10 efectivo exacto · Esc vuelve
          </div>
        </>
      )}
    </dialog>
    </>
  );
}

function customerLabel(
  customer: { name: string; doc_type?: string | null; doc_number?: string | null } | null,
  alias: string | null,
): string {
  if (customer) {
    return customer.doc_type && customer.doc_number
      ? `${customer.name} (${customer.doc_type} ${customer.doc_number})`
      : customer.name;
  }
  return alias ?? "Consumidor final";
}

function ReceiptView({
  receipt,
  meta,
  widthMm,
  onNewSale,
}: {
  receipt: Receipt;
  meta: TicketMeta;
  widthMm: number;
  onNewSale: () => void;
}) {
  const { response } = receipt;
  const { paper, selector } = useTicketPaper(widthMm);
  const branchName = useCurrentBranch().name;
  const business = useBusinessInfo();
  // Los valores del comprobante son los que cobró el servidor, no los del carrito.
  // El CUDE y el QR llegan unos segundos después: el tiquete se completa solo.
  const fiscal = useOrderFiscal(response.order.id);
  const model = withFiscal(ticketFromSale(response, meta, receipt.recordedAt), fiscal.doc);
  const change = Number(response.change_due);
  const waitingDian =
    fiscal.doc != null &&
    fiscal.doc.provider !== "SIMULADO" &&
    ["PENDIENTE", "ENVIADO", "EN_PROCESO"].includes(fiscal.doc.status);

  const creditPayment = response.payments.find((p) => p.method === "CREDITO");

  return (
    <div className="space-y-4">
      <PrintTicket model={model} business={business} branchName={branchName} paper={paper} />
      <div className="flex items-center gap-3">
        <span className="grid size-11 shrink-0 place-items-center rounded-full bg-emerald-100 text-emerald-700"><Check /></span>
        <div>
          <h2 className="text-xl">Venta registrada</h2>
          <p className="text-sm text-slate-600">{branchName} · {response.receipt_number} · {model.date.toLocaleTimeString("es-CO",{hour12:false})}</p>
        </div>
      </div>

      {response.delivery && (
        <p className="rounded-xl bg-indigo-50 px-4 py-3 text-sm text-indigo-800">
          Domicilio <b>{response.delivery.code}</b> enviado a Domicilios y recogidas
          {response.delivery.address ? ` · ${response.delivery.address}` : ""}.
        </p>
      )}

      <div className="rounded-2xl border border-emerald-200 bg-emerald-50 p-4 text-emerald-900">
        {model.payments?.map((payment, index) => (
          <div key={index} className="flex justify-between gap-2">
            <span>{payment.label}{payment.tendered != null ? " recibido" : ""}</span>
            <b>{formatCOP(payment.tendered ?? payment.amount)}</b>
          </div>
        ))}
        {change > 0 && <div className="mt-2 flex items-center justify-between gap-2 border-t border-emerald-200 pt-2">
          <span className="flex items-center gap-2 font-semibold"><Banknote />Devolver</span>
          <strong className="text-3xl tabular-nums">{formatCOP(change)}</strong>
        </div>}
      </div>
      <div className="rounded-2xl border border-slate-200 p-4 text-sm tabular-nums">
        {model.lines.map((line, i) => (
          <div key={i} className="flex justify-between py-0.5">
            <span>
              {line.qty}x {line.name}
            </span>
            <span className="font-bold">{formatCOP(line.gross)}</span>
          </div>
        ))}
        <div className="mt-3 space-y-0.5 border-t border-dashed border-slate-300 pt-3">
          <div className="flex justify-between text-slate-500">
            <span>Subtotal</span>
            <span>{formatCOP(model.subtotal)}</span>
          </div>
          {model.discountTotal > 0 && (
            <div className="flex justify-between text-emerald-600">
              <span>Descuentos</span>
              <span>−{formatCOP(model.discountTotal)}</span>
            </div>
          )}
          {model.taxes.map((t) => (
            <div key={t.label} className="flex justify-between text-slate-500">
              <span>{t.label}</span>
              <span>{formatCOP(t.amount)}</span>
            </div>
          ))}
          {model.tip > 0 && (
            <div className="flex justify-between text-slate-500">
              <span>Propina</span>
              <span>{formatCOP(model.tip)}</span>
            </div>
          )}
          <div className="flex justify-between font-sans text-sm font-bold">
            <span>Total de la venta</span>
            <span className="text-indigo-600">{formatCOP(model.total)}</span>
          </div>
        </div>

        {creditPayment && (
          <div className="mt-3 border-t border-dashed border-slate-300 pt-2 font-sans text-xs">
            <div className="flex justify-between font-bold text-amber-800">
              <span>Fiado</span>
              <span>{formatCOP(Number(creditPayment.amount))}</span>
            </div>
            {model.payments?.find((p) => p.label === "Crédito")?.detail && (
              <p className="mt-0.5 text-slate-500">{model.payments.find((p) => p.label === "Crédito")?.detail}</p>
            )}
          </div>
        )}
      </div>

      {fiscal.doc && fiscal.doc.provider !== "SIMULADO" && (
        <FiscalStatusPanel doc={fiscal.doc} canRetry={false} onRetried={fiscal.reload} />
      )}
      {selector}
      <div className="receipt-actions">
      <button
        type="button"
        onClick={() => window.print()}
        className="fpprint"
      >
        <Printer className="size-4" /> {waitingDian ? "Imprimir sin esperar el QR" : "Imprimir"}
      </button>
      <button
        type="button"
        onClick={onNewSale}
        className="fpnew"
      >
        <PlusCircle className="size-5" /> Nueva venta (Enter)
      </button>
      </div>
    </div>
  );
}
