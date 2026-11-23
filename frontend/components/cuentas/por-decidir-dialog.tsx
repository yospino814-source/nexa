"use client";

import { useState } from "react";
import { AlertCircle, Loader2 } from "lucide-react";

import { Dialog, DialogContent, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { api, friendlyError, type AccountDetail } from "@/lib/api";
import { formatCOP } from "@/lib/format";

export function PorDecidirDialog({
  open,
  accounts,
  onOpenChange,
  onResolved,
}: {
  open: boolean;
  accounts: AccountDetail[];
  onOpenChange: (open: boolean) => void;
  onResolved: () => void;
}) {
  const [selectedAccId, setSelectedAccId] = useState<string | null>(null);
  const [decision, setDecision] = useState<"REABRIR" | "CORTESIA" | "PERDIDA" | null>(null);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const unpaidAccounts = accounts.filter((a) => a.status === "NO_PAGO");

  async function handleResolve(accountId: string, chosenDecision: "REABRIR" | "CORTESIA" | "PERDIDA") {
    if (note.trim().length < 3) {
      setError("Escribí el motivo de tu decisión (mínimo 3 letras).");
      return;
    }

    setError(null);
    setBusy(true);

    try {
      await api.accounts.resolve(accountId, {
        decision: chosenDecision,
        note: note.trim(),
      });
      setSelectedAccId(null);
      setDecision(null);
      setNote("");
      onResolved();
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="max-h-[85vh] overflow-y-auto sm:max-w-2xl">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-lg font-bold">
            <AlertCircle className="size-5 text-amber-500" />
            Cuentas no pagadas por decidir
          </DialogTitle>
        </DialogHeader>

        {error && <div className="rounded-xl bg-rose-50 p-3 text-xs font-medium text-rose-600">{error}</div>}

        {unpaidAccounts.length === 0 ? (
          <p className="py-6 text-center text-sm text-slate-500">No hay cuentas pendientes por decidir.</p>
        ) : (
          <div className="space-y-4">
            {unpaidAccounts.map((acc) => {
              const isSelected = selectedAccId === acc.id;
              return (
                <div key={acc.id} className="rounded-2xl border border-slate-200 bg-white p-4 space-y-3">
                  <div className="flex items-start justify-between">
                    <div>
                      <h3 className="font-bold text-slate-900">
                        {acc.table_code ? `Mesa ${acc.table_code}` : acc.account_name}
                      </h3>
                      <p className="text-xs text-slate-500">
                        Total: <span className="font-semibold text-slate-900">{formatCOP(Number(acc.total))}</span>
                      </p>
                    </div>
                    <span className="rounded-full bg-amber-50 px-2.5 py-0.5 text-xs font-semibold text-amber-700 border border-amber-200">
                      No pagó
                    </span>
                  </div>

                  <div className="rounded-xl bg-slate-50 p-3 text-xs space-y-1">
                    <p className="text-slate-600">
                      <span className="font-semibold">Reportó:</span> {acc.reported_by_name ?? "—"}
                    </p>
                    <p className="text-slate-600">
                      <span className="font-semibold">Motivo:</span> {acc.unpaid_reason ?? "—"}
                    </p>
                  </div>

                  {isSelected ? (
                    <div className="space-y-3 pt-1">
                      <div className="space-y-1">
                        <label className="text-xs font-semibold text-slate-700">Nota de la decisión</label>
                        <Input
                          placeholder="Escribí el motivo de tu decisión (mínimo 3 letras)"
                          value={note}
                          onChange={(e) => setNote(e.target.value)}
                          autoFocus
                          minLength={3}
                          maxLength={200}
                        />
                      </div>
                      <div className="flex flex-wrap gap-2">
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => handleResolve(acc.id, "REABRIR")}
                          disabled={busy}
                        >
                          {busy && decision === "REABRIR" ? <Loader2 className="mr-1 size-3 animate-spin" /> : null}
                          Cobrar después
                        </Button>
                        <Button
                          size="sm"
                          variant="outline"
                          onClick={() => handleResolve(acc.id, "CORTESIA")}
                          disabled={busy}
                        >
                          {busy && decision === "CORTESIA" ? <Loader2 className="mr-1 size-3 animate-spin" /> : null}
                          Perdonar
                        </Button>
                        <Button
                          size="sm"
                          variant="destructive"
                          onClick={() => handleResolve(acc.id, "PERDIDA")}
                          disabled={busy}
                        >
                          {busy && decision === "PERDIDA" ? <Loader2 className="mr-1 size-3 animate-spin" /> : null}
                          Cerrar como pérdida
                        </Button>
                        <Button
                          size="sm"
                          variant="ghost"
                          onClick={() => {
                            setSelectedAccId(null);
                            setNote("");
                          }}
                        >
                          Cancelar
                        </Button>
                      </div>
                    </div>
                  ) : (
                    <div className="flex gap-2 pt-1">
                      <Button
                        size="sm"
                        variant="outline"
                        onClick={() => {
                          setSelectedAccId(acc.id);
                          setNote("");
                          setError(null);
                        }}
                      >
                        Decidir sobre esta cuenta
                      </Button>
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}
