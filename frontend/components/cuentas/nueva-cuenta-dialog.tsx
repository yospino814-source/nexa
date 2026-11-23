"use client";

import { useEffect, useState } from "react";
import { Loader2 } from "lucide-react";

import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { api, friendlyError, type AccountDetail, type TableInfo } from "@/lib/api";

export function NuevaCuentaDialog({
  open,
  branchId,
  usesTables,
  onOpenChange,
  onCreated,
}: {
  open: boolean;
  branchId: string;
  usesTables: boolean;
  onOpenChange: (open: boolean) => void;
  onCreated: (acc: AccountDetail) => void;
}) {
  const [tables, setTables] = useState<TableInfo[]>([]);
  const [selectedTableId, setSelectedTableId] = useState<string>("");
  const [withoutTable, setWithoutTable] = useState(false);
  const [accountName, setAccountName] = useState("");
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (open && usesTables) {
      setLoading(true);
      api.tables
        .list(branchId)
        .then((res) => {
          const freeTables = res.filter((t) => t.status === "LIBRE");
          setTables(freeTables);
          if (freeTables.length > 0) {
            setSelectedTableId(freeTables[0].id);
            setWithoutTable(false);
          } else {
            setSelectedTableId("");
            setWithoutTable(true);
          }
        })
        .catch(() => setTables([]))
        .finally(() => setLoading(false));
    } else {
      setSelectedTableId("");
      setWithoutTable(true);
      setAccountName("");
    }
    setError(null);
  }, [open, branchId, usesTables]);

  async function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);
    setBusy(true);

    try {
      const id = crypto.randomUUID();
      const tableId = usesTables && !withoutTable && selectedTableId ? selectedTableId : null;
      const name = usesTables && !withoutTable ? null : accountName.trim() || null;

      const acc = await api.accounts.open({
        id,
        branch_id: branchId,
        table_id: tableId,
        account_name: name,
      });

      onCreated(acc);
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
            <DialogTitle>Nueva cuenta</DialogTitle>
          </DialogHeader>

          {error && <div className="rounded-xl bg-rose-50 p-3 text-xs font-medium text-rose-600">{error}</div>}

          {usesTables ? (
            <div className="space-y-4">
              <div className="space-y-2">
                <label className="text-xs font-semibold text-slate-700">Mesa</label>
                {loading ? (
                  <div className="flex h-10 items-center gap-2 text-xs text-slate-400">
                    <Loader2 className="size-4 animate-spin" /> Cargando mesas...
                  </div>
                ) : tables.length > 0 && !withoutTable ? (
                  <select
                    value={selectedTableId}
                    onChange={(e) => setSelectedTableId(e.target.value)}
                    className="h-10 w-full rounded-2xl border border-slate-200 bg-white px-3.5 text-sm outline-none focus:border-slate-900"
                  >
                    {tables.map((t) => (
                      <option key={t.id} value={t.id}>
                        Mesa {t.code}
                      </option>
                    ))}
                  </select>
                ) : tables.length === 0 ? (
                  <p className="text-xs text-slate-500">No hay mesas libres disponibles.</p>
                ) : null}
              </div>

              <div className="pt-1">
                <label className="flex items-center gap-2 text-xs font-semibold text-slate-700 cursor-pointer">
                  <input
                    type="checkbox"
                    checked={withoutTable}
                    onChange={(e) => setWithoutTable(e.target.checked)}
                    className="size-4 rounded border-slate-300 text-slate-900 focus:ring-slate-900"
                  />
                  <span>Sin mesa, a nombre de:</span>
                </label>
              </div>

              {withoutTable && (
                <div className="space-y-1">
                  <Input
                    placeholder="Nombre del cliente o referencia"
                    value={accountName}
                    onChange={(e) => setAccountName(e.target.value)}
                    maxLength={60}
                    autoFocus
                  />
                </div>
              )}
            </div>
          ) : (
            <div className="space-y-2">
              <label className="text-xs font-semibold text-slate-700">Nombre de la cuenta</label>
              <Input
                placeholder="Nombre del cliente o cuenta"
                value={accountName}
                onChange={(e) => setAccountName(e.target.value)}
                maxLength={60}
                autoFocus
              />
            </div>
          )}

          <DialogFooter className="pt-2">
            <Button type="button" variant="outline" onClick={() => onOpenChange(false)} disabled={busy}>
              Cancelar
            </Button>
            <Button type="submit" disabled={busy}>
              {busy ? <Loader2 className="mr-2 size-4 animate-spin" /> : null}
              Abrir cuenta
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
