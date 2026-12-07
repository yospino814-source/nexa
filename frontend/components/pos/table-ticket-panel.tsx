"use client";

import { NxIcon } from "@/components/nexa/nx";
import { USE_MOCKS, type AccountDetail, type CatalogItem } from "@/lib/api";
import { formatCOP, formatTime } from "@/lib/format";

import { minutesSince, tableNumber } from "./salon-panel";
import { MesaSplitPreview } from "./mesa-split-preview";

function BackIcon() {
  return (
    <svg width={20} height={20} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="m15 18-6-6 6-6" />
    </svg>
  );
}

function SwapIcon() {
  return (
    <svg width={16} height={16} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M4 7h15l-4-4m4 4-4 4M20 17H5l4-4m-4 4 4 4" />
    </svg>
  );
}

/**
 * Comanda de una mesa (ticket del diseño en modo «Mesas»): líneas de la cuenta
 * abierta, total y cobro. Las líneas se guardan en el servidor al tocarlas.
 */
export function TableTicketPanel({
  account,
  catalog,
  busy,
  canOrder,
  canCollect,
  onBack,
  onRemoveLine,
  onPay,
  onRelease,
}: {
  account: AccountDetail | null;
  /** Para mostrar el precio de cada producto (la cuenta no lo trae por línea). */
  catalog: CatalogItem[];
  busy: boolean;
  canOrder: boolean;
  canCollect: boolean;
  onBack: () => void;
  onRemoveLine: (lineId: string) => void;
  onPay: () => void;
  onRelease: () => void;
}) {
  const num = account?.table_code ? tableNumber(account.table_code) : null;
  const title = num ? `Mesa ${num}` : (account?.account_name ?? "Cuenta");
  const lines = account?.lines ?? [];
  const empty = lines.length === 0;
  const total = Number(account?.total ?? 0);
  const unpaid = account?.status === "NO_PAGO";
  const price = (productId: string) => {
    const p = catalog.find((c) => c.product_id === productId);
    return p ? Number(p.price) : null;
  };

  return (
    <section className="pvticket" id="pvTicket" aria-label={`Comanda de la ${title.toLowerCase()}`}>
      <div className="pvth">
        <button type="button" className="pvback" onClick={onBack} aria-label="Volver al salón" title="Volver al salón">
          <BackIcon />
        </button>
        <div style={{ flex: 1 }}>
          <div className="pvtrow">
            <h2>{title}</h2>
            {account && (
              <span className={`pvst ${unpaid ? "pendiente" : "ocupada"}`}>{unpaid ? "No pagó" : "Ocupada"}</span>
            )}
          </div>
          <p>
            {account
              ? `${account.opened_by_name} · abierta hace ${minutesSince(account.opened_at)}`
              : "Cargando la comanda…"}
          </p>
        </div>
        <button type="button" className="pvlink" onClick={onBack} aria-label="Cambiar de mesa" title="Cambiar de mesa">
          <SwapIcon /> Cambiar
        </button>
      </div>

      <div className="pvscroll">
        {account && empty ? (
          <div className="pvempty">
            <NxIcon name="items" size={28} />
            <b>Comanda vacía</b>
            <span>Tocá los productos del menú para agregarlos.</span>
            <span className="pvemptyacts">
              <button type="button" className="pvchipbtn" onClick={onBack}>
                ¿Mesa equivocada? Elegir otra
              </button>
              <button type="button" className="pvchipbtn" onClick={onBack}>
                Volver al salón
              </button>
            </span>
          </div>
        ) : (
          <ul className="pvlines">
            {lines.map((line) => {
              const qty = Number(line.qty);
              const unit = price(line.product_id);
              return (
                <li key={line.id} className="pvline">
                  <div className="pvlmain">
                    <div className="pvlname">
                      <b>{line.product_name}</b>
                    </div>
                    <div className="pvlsub">
                      {unit != null && `${formatCOP(unit)} c/u · `}
                      {line.added_by_name} · {formatTime(line.added_at)}
                    </div>
                    {line.notes && <div className="pvlsub pvlnote">“{line.notes}”</div>}
                  </div>
                  <span className="pvqtyro">×{qty}</span>
                  <b className="pvltot">{unit != null ? formatCOP(unit * qty) : ""}</b>
                  {canOrder && !unpaid && (
                    <div className="pvlact">
                      <button type="button" onClick={() => onRemoveLine(line.id)} disabled={busy}>
                        <NxIcon name="trash" size={15} /> Quitar
                      </button>
                    </div>
                  )}
                </li>
              );
            })}
          </ul>
        )}
      </div>

      <div className="pvtf">
        {USE_MOCKS && account && !unpaid && canOrder && !empty && (
          <MesaSplitPreview key={account.id} account={account} catalog={catalog} />
        )}
        <div className="pvtot">
          <span>Total de la mesa</span>
          <b>{formatCOP(total)}</b>
        </div>
        {unpaid && <div className="pvtaxnote">Esta cuenta está reportada como no pagada. Decidila en «Cuentas».</div>}
        {canCollect && !unpaid && (
          <button type="button" className="pvpay" onClick={onPay} disabled={!account || empty || busy}>
            Cobrar {formatCOP(total)}
          </button>
        )}
        {canOrder && account && empty && !unpaid && (
          <button type="button" className="pvlink danger" onClick={onRelease} disabled={busy}>
            Liberar mesa sin consumo
          </button>
        )}
      </div>
    </section>
  );
}
