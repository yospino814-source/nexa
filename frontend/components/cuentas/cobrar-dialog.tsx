"use client";

import { useState } from "react";
import { Check, Loader2 } from "lucide-react";

import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { PAYMENT_METHODS, type PaymentMethodItem } from "@/components/pos/payment-methods";
import { PrintTicket, ticketFromSale } from "@/components/pos/print-ticket";
import { useBusinessInfo } from "@/lib/api/use-business";
import { api, friendlyError, type AccountDetail, type CheckoutResponse, type PaymentMethod } from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

export function CobrarDialog({
  open,
  account,
  onOpenChange,
  onPaid,
}: {
  open: boolean;
  account: AccountDetail | null;
  onOpenChange: (open: boolean) => void;
  onPaid: () => void;
}) {
  const branch = useCurrentBranch();
  const userName = useSession((s) => s.name);
  const business = useBusinessInfo();

  const [method, setMethod] = useState<PaymentMethod>("EFECTIVO");
  const [tendered, setTendered] = useState("");
  const [reference, setReference] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [saleResponse, setSaleResponse] = useState<CheckoutResponse | null>(null);

  if (!account) return null;

  const totalNum = Number(account.total);
  const availableMethods = PAYMENT_METHODS.filter((m) => m.id !== "CREDITO");

  async function handlePay(e: React.FormEvent) {
    e.preventDefault();
    if (!account) return;
    setError(null);
    setBusy(true);

    try {
      const amountToPay = method === "EFECTIVO" && tendered ? Number(tendered).toFixed(2) : totalNum.toFixed(2);
      const resp = await api.accounts.pay(account.id, {
        payments: [
          {
            method,
            amount: amountToPay,
            reference: reference.trim() || null,
          },
        ],
      });
      setSaleResponse(resp);
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }

  function handleClose() {
    if (saleResponse) {
      setSaleResponse(null);
      onPaid();
    }
    onOpenChange(false);
  }

  const meta = {
    cashier: userName,
    register: "Caja Principal",
    customer: "Consumidor final",
    waiter: account.opened_by_name || null,
  };

  return (
    <Dialog open={open} onOpenChange={(next) => (saleResponse ? handleClose() : onOpenChange(next))}>
      <DialogContent className="max-h-[90vh] overflow-y-auto sm:max-w-lg">
        {saleResponse ? (
          <div className="space-y-5">
            <div className="flex flex-col items-center gap-3 text-center">
              <span className="flex size-14 items-center justify-center rounded-full bg-emerald-500 text-white">
                <Check className="size-7" />
              </span>
              <div>
                <DialogTitle className="text-xl font-bold">¡Cuenta cobrada con éxito!</DialogTitle>
                <p className="text-xs text-slate-500">Comprobante #{saleResponse.receipt_number}</p>
              </div>
            </div>

            <div className="rounded-2xl border border-slate-200 bg-white p-4">
              <PrintTicket
                model={ticketFromSale(saleResponse, meta)}
                business={business}
                branchName={branch.name}
                widthMm={80}
              />
            </div>

            <DialogFooter>
              <Button onClick={handleClose} className="w-full">
                Finalizar
              </Button>
            </DialogFooter>
          </div>
        ) : (
          <form onSubmit={handlePay} className="space-y-4">
            <DialogHeader>
              <DialogTitle>Cobrar cuenta</DialogTitle>
              <p className="text-xs text-slate-500">
                {account.table_code ? `Mesa ${account.table_code}` : account.account_name} · Total:{" "}
                <span className="font-bold text-slate-900">{formatCOP(totalNum)}</span>
              </p>
            </DialogHeader>

            {error && <div className="rounded-xl bg-rose-50 p-3 text-xs font-medium text-rose-600">{error}</div>}

            <div className="space-y-2">
              <label className="text-xs font-semibold text-slate-700">Medio de pago</label>
              <div className="grid grid-cols-3 gap-2">
                {availableMethods.map((m: PaymentMethodItem) => {
                  const Icon = m.icon;
                  const isSelected = method === m.id;
                  return (
                    <button
                      key={m.id}
                      type="button"
                      onClick={() => setMethod(m.id)}
                      className={cn(
                        "flex flex-col items-center gap-2 rounded-2xl border p-3 text-center transition",
                        isSelected
                          ? "border-slate-900 bg-slate-50 ring-1 ring-slate-900 font-bold"
                          : "border-slate-200 hover:border-slate-300 text-slate-600",
                      )}
                    >
                      <Icon className={cn("size-5", m.tone)} />
                      <span className="text-xs">{m.label}</span>
                    </button>
                  );
                })}
              </div>
            </div>

            {method === "EFECTIVO" ? (
              <div className="space-y-1.5">
                <label className="text-xs font-semibold text-slate-700">Efectivo recibido</label>
                <Input
                  type="number"
                  placeholder={totalNum.toString()}
                  value={tendered}
                  onChange={(e) => setTendered(e.target.value)}
                  min={totalNum}
                  step="100"
                />
                {tendered && Number(tendered) > totalNum && (
                  <p className="text-xs font-medium text-emerald-600">
                    Cambio: {formatCOP(Number(tendered) - totalNum)}
                  </p>
                )}
              </div>
            ) : (
              <div className="space-y-1.5">
                <label className="text-xs font-semibold text-slate-700">Referencia / Comprobante</label>
                <Input
                  placeholder="Número de aprobación o comprobante"
                  value={reference}
                  onChange={(e) => setReference(e.target.value)}
                />
              </div>
            )}

            <DialogFooter className="pt-2">
              <Button type="button" variant="outline" onClick={() => onOpenChange(false)} disabled={busy}>
                Cancelar
              </Button>
              <Button type="submit" disabled={busy}>
                {busy ? <Loader2 className="mr-2 size-4 animate-spin" /> : null}
                Cobrar {formatCOP(totalNum)}
              </Button>
            </DialogFooter>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}
