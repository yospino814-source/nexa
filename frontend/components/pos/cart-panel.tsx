"use client";

import { useEffect, useState } from "react";

import { Ellipsis, CirclePlus, Pencil, Percent, Ticket } from "lucide-react";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "@/components/ui/dropdown-menu";
import { PvModal } from "./pv-modal";
import { NxIcon } from "@/components/nexa/nx";
import { productImageUrl } from "@/lib/product-image";
import { ProductArt } from "./product-art";
import { api, friendlyError, type CatalogItem } from "@/lib/api";
import { useBusinessInfo } from "@/lib/api/use-business";
import { formatCOP, taxLabel } from "@/lib/format";
import { linePrice, toSaleItems, useCart, type CartLine } from "@/lib/stores/cart";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

import { CustomerDialog } from "./customer-dialog";
import { DiscountDialog } from "./discount-dialog";
import { HeldSales } from "./held-sales";
import { NOTE_MAX, NoteDialog } from "./note-dialog";
import { PriceOverrideDialog } from "./price-override-dialog";
import { PrintTicket, ticketFromQuote, type TicketModel } from "./print-ticket";
import { WeightDialog } from "./weight-dialog";
import { countUnits, formatKg, isWeighed } from "@/lib/weight";

const plural = (n: number) => `${n} ${n === 1 ? "unidad" : "unidades"}`;

/** Ticket "Venta directa" del diseño: líneas, entrega, identificación y total. */
export function CartPanel({
  catalog = [],
  onCharge,
  openShift,
  checkingShift,
  customerDialogOpen: controlledDialogOpen,
  onCustomerDialogOpenChange: setControlledDialogOpen,
  discountDialogOpen,
  onDiscountDialogOpenChange,
  allowPriceOverride = false,
  maxDiscountPct = 0,
  ticketWidth = 80,
  onCustomItem,
  allowAlias = true,
  requireCustomer = false,
}: {
  catalog?: CatalogItem[];
  onCharge: () => void;
  openShift?: () => void;
  checkingShift?: boolean;
  customerDialogOpen?: boolean;
  onCustomerDialogOpenChange?: (open: boolean) => void;
  /** Diálogo de descuento de la línea seleccionada (F6). */
  discountDialogOpen: boolean;
  onDiscountDialogOpenChange: (open: boolean) => void;
  /** Ajuste `pos.allow_price_override` de la sucursal. */
  allowPriceOverride?: boolean;
  /** Ajuste `pos.max_discount_pct` de la sucursal. */
  maxDiscountPct?: number;
  /** Ajuste `print.ticket_width_mm` (F1.15). */
  ticketWidth?: number;
  onCustomItem?: () => void;
  allowAlias?: boolean;
  requireCustomer?: boolean;
}) {
  const {
    lines,
    customer,
    customerAlias,
    setCustomer,
    setCustomerAlias,
    setQty,
    remove,
    clear,
    select,
    selectedKey,
    couponCode,
    couponError,
    setCoupon,
    setCouponError,
    quote,
    quoteLoading,
    quoteError,
    orderNote,
    setOrderNote,
    delivery,
    setDelivery,
    setLineNote,
  } = useCart();
  const branch = useCurrentBranch();
  const can = useSession((s) => s.can);
  const cashierName = useSession((s) => s.name);
  const business = useBusinessInfo();

  const canOverride = allowPriceOverride && can("pos:price_override");
  const [overrideLine, setOverrideLine] = useState<CartLine | null>(null);
  const [noteLine, setNoteLine] = useState<CartLine | null>(null);
  const [weighLine, setWeighLine] = useState<CartLine | null>(null);
  const [preBill, setPreBill] = useState<TicketModel | null>(null);
  const [preBillError, setPreBillError] = useState<string | null>(null);
  const [internalDialogOpen, setInternalDialogOpen] = useState(false);
  const isDialogOpen = controlledDialogOpen !== undefined ? controlledDialogOpen : internalDialogOpen;
  const setDialogOpen = setControlledDialogOpen !== undefined ? setControlledDialogOpen : setInternalDialogOpen;
  const [couponInput, setCouponInput] = useState("");
  const [couponOpen, setCouponOpen] = useState(false);

  const empty = lines.length === 0;
  const units = countUnits(lines);
  const total = Number(quote?.total ?? 0);
  const tax = Number(quote?.tax_total ?? 0);
  const discount = Number(quote?.discount_total ?? 0);
  const promoNames = new Map((quote?.promotions ?? []).map((p) => [p.id, p.name]));
  const selectedLine = lines.find((l) => l.key === selectedKey) ?? null;
  const toHome = delivery.mode === "DOMICILIO";
  const missingAddress = toHome && !delivery.address.trim();
  const needsCustomer = requireCustomer && !customer && !customerAlias?.trim();
  const [editingName, setEditingName] = useState(false);
  const [name, setName] = useState("");
  const [general, setGeneral] = useState(false);
  const eligible = lines.filter(line => line.productId !== null);

  // F1.15: la precuenta se imprime apenas se monta su tirilla y se quita al terminar.
  useEffect(() => {
    if (!preBill) return;
    const clearPreBill = () => setPreBill(null);
    window.addEventListener("afterprint", clearPreBill);
    window.print();
    return () => window.removeEventListener("afterprint", clearPreBill);
  }, [preBill]);

  /** Precuenta con la última cotización; si todavía no hay, se pide una. */
  async function printPreBill() {
    setPreBillError(null);
    try {
      const q =
        quote ??
        (await api.sales.quote({
          branch_id: branch.id,
          items: toSaleItems(lines, delivery),
          customer_id: customer?.id ?? null,
          customer_alias: customerAlias ?? null,
          coupon_code: couponCode ?? null,
        }));
      setPreBill(
        ticketFromQuote(q, {
          cashier: cashierName,
          register: null,
          customer: customer?.name ?? customerAlias ?? "Consumidor final",
          waiter: null,
        }),
      );
    } catch (err) {
      setPreBillError(friendlyError(err));
    }
  }

  function applyCoupon() {
    const raw = couponInput.trim().toUpperCase();
    if (!raw) return;
    // La cotización en vivo valida el cupón; si no aplica, muestra el motivo y lo quita.
    setCouponError(null);
    setCoupon(raw);
    setCouponInput("");
    setCouponOpen(false);
  }

  return (
    <section className="pvticket" id="pvTicket" aria-label="Venta actual">
      <div className="pvth">
        <div>
          <h2>Venta directa</h2>
          <p>{toHome ? "Para entregar a domicilio" : "Mostrador o para llevar"}</p>
        </div>
        <div className="flex shrink-0 items-center gap-1">
          <button type="button" className="pvlink" onClick={clear} disabled={empty}>
            <NxIcon name="trash" size={16} /> Vaciar
          </button>
          <DropdownMenu>
            <DropdownMenuTrigger aria-label="Más opciones de venta" className="grid size-10 place-items-center rounded-xl border border-slate-200 text-indigo-700 hover:bg-indigo-50 aria-expanded:bg-indigo-50">
              <Ellipsis size={21} />
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end" className="w-60 p-1.5">
              <DropdownMenuItem disabled={empty} onClick={() => {
                if (couponCode) { setCoupon(null); setCouponError(null); }
                else setCouponOpen(true);
              }}><Ticket />{couponCode ? "Quitar cupón" : "Aplicar cupón"}</DropdownMenuItem>
              {maxDiscountPct > 0 && <DropdownMenuItem disabled={!eligible.length} onClick={() => setGeneral(true)}>
                <Percent />Descuento general
              </DropdownMenuItem>}
              {allowAlias && !customer && <DropdownMenuItem onClick={() => {
                setName(customerAlias ?? ""); setEditingName(true);
              }}><Pencil />Nombre del pedido</DropdownMenuItem>}
              {onCustomItem && <DropdownMenuItem className="border-t border-slate-100" onClick={onCustomItem}>
                <CirclePlus />Cargo adicional
              </DropdownMenuItem>}
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
      <PvModal title="Nombre del pedido" open={editingName} onClose={() => setEditingName(false)}>
        <form className="pvfield" onSubmit={e => { e.preventDefault(); setCustomerAlias(name.trim() || null); setEditingName(false); }}>
          <label htmlFor="order-name">Nombre para llamar al cliente</label>
          <input id="order-name" maxLength={40} value={name} onChange={e => setName(e.target.value)} />
          <button type="submit" className="pvchipbtn">{name.trim() ? "Guardar nombre" : "Dejar sin nombre"}</button>
        </form>
      </PvModal>
      <PvModal title="Aplicar cupón" open={couponOpen} onClose={() => setCouponOpen(false)}>
        <form className="pvfield" onSubmit={e => { e.preventDefault(); applyCoupon(); }}>
          <label htmlFor="sale-coupon">Código del cupón</label>
          <input id="sale-coupon" autoComplete="off" value={couponInput} onChange={e => setCouponInput(e.target.value.toUpperCase())} />
          <button type="submit" className="pvchipbtn" disabled={!couponInput.trim()}>Aplicar</button>
        </form>
      </PvModal>
      <div className="pvbody">
        {(customer || customerAlias) && (
          <button type="button" className="pvlink self-start" onClick={() => {
            if (customer) setDialogOpen(true);
            else { setName(customerAlias ?? ""); setEditingName(true); }
          }}>{customer?.name ?? customerAlias} · Editar</button>
        )}
        {empty ? (
          <div className="pvempty" data-cart-target>
            <NxIcon name="bag" size={38} />
            <b>Tu carrito está vacío</b>
            <span>Selecciona un producto o escanea su código.</span>
          </div>
        ) : (
          <ul className="pvlines" data-cart-target>
            {lines.map((line, index) => {
              const product = catalog.find(item => item.product_id === line.productId);
              const photo = product && productImageUrl(product.product_id, product.image_version);
              const ql = quote?.lines[index];
              const promoAmount = Number(ql?.discount.promotion ?? 0) + Number(ql?.discount.order ?? 0);
              const promoName = ql?.promotion_id ? promoNames.get(ql.promotion_id) : null;
              const manual = Number(ql?.discount.manual ?? 0);
              const unit = ql ? Number(ql.unit_price) : linePrice(line);
              const weighed = isWeighed(line.unit);
              const extras = [
                line.tierName,
                line.optionNames?.length ? `+ ${line.optionNames.join(", ")}` : null,
                line.productId === null ? "Cargo adicional" : null,
                taxLabel(line.taxRate),
              ].filter(Boolean);
              return (
                <li
                  key={line.key}
                  className={`pvline${selectedKey === line.key ? " sel" : ""}`}
                  onClick={() => select(line.key)}
                >
                  <div className="pvlmain">
                    <span className="pv-thumb" aria-hidden="true">
                      {photo ? (
                        // eslint-disable-next-line @next/next/no-img-element
                        <img src={photo} alt="" loading="lazy" />
                      ) : <ProductArt name={line.name} category={product?.category ?? null} muted={false} height={40} bare />}
                    </span>
                    <div className="pvlname">
                      <b>{line.name}</b>
                    </div>
                    <div className="pvlsub">
                      {line.priceOverride != null && <s>{formatCOP(line.unitPrice)}</s>} {formatCOP(unit)}
                      {weighed ? "/kg" : " c/u"}
                      {extras.length > 0 && ` · ${extras.join(" · ")}`}
                    </div>
                    {manual > 0 && (
                      <div className="pvlsub pvldisc">
                        Descuento {line.discountPct} % −{formatCOP(manual)}
                      </div>
                    )}
                    {promoAmount > 0 && (
                      <div className="pvlsub pvldisc">
                        {promoName ?? "Promoción"} −{formatCOP(promoAmount)}
                      </div>
                    )}
                    {line.note && <div className="pvlsub pvlnote"><NxIcon name="pencil" size={14} />{line.note}</div>}
                  </div>
                  {weighed ? (
                    <button
                      type="button"
                      className="pvkg"
                      title="Corregir el peso"
                      onClick={(e) => {
                        e.stopPropagation();
                        setWeighLine(line);
                      }}
                    >
                      {formatKg(line.qty)}
                    </button>
                  ) : (
                  <div className="pvstep" onClick={(e) => e.stopPropagation()}>
                    <button
                      type="button"
                      onClick={() => setQty(line.key, line.qty - 1)}
                      aria-label={`Quitar uno de ${line.name}`}
                    >
                      <NxIcon name="minus" size={16} />
                    </button>
                    <span>{line.qty}</span>
                    <button
                      type="button"
                      onClick={() => setQty(line.key, line.qty + 1)}
                      disabled={line.maxQty != null && line.qty >= line.maxQty}
                      aria-label={`Agregar uno de ${line.name}`}
                    >
                      <NxIcon name="plus" size={16} />
                    </button>
                  </div>
                  )}
                  <b className="pvltot">{formatCOP(ql ? Number(ql.line_total) : linePrice(line) * line.qty)}</b>
                  <div className="pvlact" onClick={(e) => e.stopPropagation()}>
                    <button type="button" onClick={() => setNoteLine(line)}>
                      <NxIcon name="pencil" size={15} /> Observación
                    </button>
                    {maxDiscountPct > 0 && line.productId !== null && (
                      <button
                        type="button"
                        title="Descuento a esta línea (F6)"
                        onClick={() => {
                          select(line.key);
                          onDiscountDialogOpenChange(true);
                        }}
                      >
                        % Descuento
                      </button>
                    )}
                    {canOverride && line.productId !== null && (
                      <button type="button" onClick={() => setOverrideLine(line)}>
                        Cambiar precio
                      </button>
                    )}
                    <button type="button" onClick={() => remove(line.key)}>
                      <NxIcon name="trash" size={15} /> Quitar
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        )}

        {!empty && (
          <div className="pvident">
            <div className="pvseg" role="group" aria-label="Entrega" style={{ gridTemplateColumns: "1fr 1fr" }}>
              <button
                type="button"
                className={toHome ? "" : "on"}
                aria-pressed={!toHome}
                onClick={() => setDelivery({ mode: "LLEVAR" })}
              >
                Para llevar
              </button>
              <button
                type="button"
                className={toHome ? "on" : ""}
                aria-pressed={toHome}
                onClick={() => setDelivery({ mode: "DOMICILIO" })}
              >
                <NxIcon name="truck" size={15} /> Domicilio
              </button>
            </div>

            {toHome && (
              <>
                <label className="pvfield">
                  <span>Dirección de entrega</span>
                  <input
                    type="text"
                    maxLength={80}
                    value={delivery.address}
                    onChange={(e) => setDelivery({ address: e.target.value })}
                    placeholder="Barrio, calle y número · punto de referencia"
                    autoComplete="off"
                  />
                </label>
                <div className="pvidrow">
                  <label className="pvfield" style={{ flex: 1, minWidth: 0 }}>
                    <span>Celular del cliente (opcional)</span>
                    <input
                      type="tel"
                      maxLength={20}
                      value={delivery.phone}
                      onChange={(e) => setDelivery({ phone: e.target.value })}
                      placeholder="300 123 4567"
                      autoComplete="off"
                    />
                  </label>
                  <label className="pvfield" style={{ width: 120 }}>
                    <span>Valor domicilio</span>
                    <input
                      type="number"
                      inputMode="numeric"
                      min={0}
                      step={500}
                      value={delivery.fee || ""}
                      onChange={(e) =>
                        setDelivery({
                          fee: Math.max(0, Number(e.target.value) || 0),
                        })
                      }
                      placeholder="0"
                    />
                  </label>
                </div>
              </>
            )}

            <details className="pv-order-comment">
              <summary className="cursor-pointer font-semibold text-indigo-700">Observación del pedido{orderNote && " · Guardada"}</summary>
              <textarea
                aria-label="Observación del pedido" className="w-full" rows={2}
                maxLength={NOTE_MAX}
                value={orderNote}
                onChange={(e) => setOrderNote(e.target.value)}
                placeholder="Ej.: recoge a las 7:30, todo en bolsa aparte"
              />
            </details>
            {couponCode && (
              <div className="pvidrow">
                <div className="pvbox"><b>{couponCode}{quote?.coupon && " · −" + formatCOP(Number(quote.coupon.amount))}</b></div>
                <button type="button" className="pvchipbtn" onClick={() => { setCoupon(null); setCouponError(null); }}>Quitar</button>
              </div>
            )}
            {couponError && <p className="pvwarn">{couponError}</p>}
          </div>
        )}
      </div>

      <div className="pvtf" style={quoteLoading ? { opacity: 0.6 } : undefined}>
        {quoteError && <p className="pvwarn">{quoteError}</p>}
        {!empty && quote && (
          <div className="pvrow">
            <span>Subtotal</span>
            <span>{formatCOP(Number(quote.subtotal_gross))}</span>
          </div>
        )}
        {discount > 0 && (
          <div className="pvrow">
            <span>Descuentos</span>
            <span>−{formatCOP(discount)}</span>
          </div>
        )}
        {toHome && delivery.fee > 0 && (
          <div className="pvrow">
            <span>Domicilio</span>
            <span>{formatCOP(delivery.fee)}</span>
          </div>
        )}
        {tax > 0 && (
          <div className="pvrow">
            <span>Impuestos</span>
            <span>{formatCOP(tax)}</span>
          </div>
        )}
        <div className="pvtot">
          <span>Total · {plural(units)}</span>
          <b>{formatCOP(total)}</b>
        </div>
        <div hidden={empty} className="pvtaxnote">
          {tax > 0 ? "Los impuestos se suman al precio de cada producto." : "Esta venta no lleva impuestos."}
        </div>
        {missingAddress && <div className="pvtaxnote">Escribe la dirección de entrega para cobrar.</div>}
        <button
          type="button"
          className="pvpay"
          onClick={openShift ?? (needsCustomer ? () => setDialogOpen(true) : onCharge)}
          disabled={checkingShift || (!openShift && (empty || (!needsCustomer && (!quote || quoteLoading || missingAddress))))}
          title="F9"
        >
          <NxIcon name="receipt" size={19} />
          {checkingShift ? "Verificando caja…" : openShift ? "Abrir caja para vender" : needsCustomer ? "Identificar cliente" : `Cobrar ${formatCOP(total)}`}
          {!openShift && <kbd>F9</kbd>}
        </button>
        <div className="pvtfacts">
          <HeldSales branchId={branch.id} />
          <button type="button" className="pvlink" onClick={printPreBill} disabled={empty}>
            <NxIcon name="receipt" size={15} /> Precuenta
          </button>
        </div>
        {preBillError && <p className="pvwarn">{preBillError}</p>}
        {preBill && <PrintTicket model={preBill} business={business} branchName={branch.name} widthMm={ticketWidth} />}
      </div>

      <NoteDialog
        productId={noteLine?.productId ?? null}
        quantity={noteLine?.qty ?? 1}
        unit={noteLine?.unit}
        productName={noteLine?.name ?? null}
        initial={noteLine?.note ?? ""}
        onSave={(note) => noteLine && setLineNote(noteLine.key, note)}
        onClose={() => setNoteLine(null)}
      />
      <WeightDialog
        target={
          weighLine && {
            name: weighLine.name,
            pricePerKg: linePrice(weighLine),
            taxRate: weighLine.taxRate,
            available: weighLine.maxQty,
            initialKg: weighLine.qty,
          }
        }
        onConfirm={(kg) => weighLine && setQty(weighLine.key, kg)}
        onClose={() => setWeighLine(null)}
      />
      <PriceOverrideDialog line={overrideLine} onClose={() => setOverrideLine(null)} />
      <DiscountDialog
        line={discountDialogOpen ? selectedLine : null}
        maxPct={maxDiscountPct}
        onClose={() => onDiscountDialogOpenChange(false)}
      />
      <DiscountDialog line={general ? eligible[0] ?? null : null} general maxPct={maxDiscountPct} onClose={() => setGeneral(false)} />
      <CustomerDialog
        allowAliasSales={allowAlias}
        open={isDialogOpen}
        onOpenChange={setDialogOpen}
        currentCustomer={customer}
        currentAlias={customerAlias}
        onSelectCustomer={setCustomer}
        onSelectAlias={setCustomerAlias}
      />
    </section>
  );
}
