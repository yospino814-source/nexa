"use client";

import { useState } from "react";
import { Loader2 } from "lucide-react";

import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { api, friendlyError, type AccountDetail } from "@/lib/api";

export function ReportarNoPagoDialog({
  open,
  account,
  onOpenChange,
  onReported,
}: {
  open: boolean;
  account: AccountDetail | null;
  onOpenChange: (open: boolean) => void;
  onReported: (acc: AccountDetail) => void;
}) {
  const [reason, setReason] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!account) return null;

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    if (!account) return;
    setError(null);
    setBusy(true);

    try {
      const updated = await api.accounts.reportUnpaid(account.id, reason.trim());
      setReason("");
      onReported(updated);
      onOpenChange(false);
    } catch (err) {
      setError(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent className="sm:max-w-md">
        <form onSubmit={handleSubmit} className="space-y-4">
          <DialogHeader>
            <DialogTitle>¿Qué pasó?</DialogTitle>
            <p className="text-xs text-slate-500">
              {account.table_code ? `Mesa ${account.table_code}` : account.account_name} · Total: {account.total}
            </p>
          </DialogHeader>

          {error && <div className="rounded-xl bg-rose-50 p-3 text-xs font-medium text-rose-600">{error}</div>}

          <div className="space-y-1.5">
            <label className="text-xs font-semibold text-slate-700">Motivo</label>
            <Input
              placeholder="Escribí qué pasó (mínimo 3 letras)"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              minLength={3}
              maxLength={200}
              required
              autoFocus
            />
          </div>

          <DialogFooter className="pt-2">
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)} disabled={busy}>
              Cancelar
            </Button>
            <Button type="submit" disabled={busy || reason.trim().length < 3} variant="destructive">
              {busy ? <Loader2 className="mr-2 size-4 animate-spin" /> : null}
              Reportar
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
