"use client";

import { useEffect, useMemo, useState } from "react";
import {
  AlertCircle,
  Clock,
  CreditCard,
  Plus,
  Receipt,
  Search,
  Trash2,
  XCircle,
} from "lucide-react";

import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  api,
  friendlyError,
  type AccountDetail,
  type AccountSummary,
  type CatalogItem,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { formatCOP, formatTime } from "@/lib/format";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { cn } from "@/lib/utils";

import { CobrarDialog } from "./cobrar-dialog";
import { NuevaCuentaDialog } from "./nueva-cuenta-dialog";
import { PorDecidirDialog } from "./por-decidir-dialog";
import { ReportarNoPagoDialog } from "./reportar-no-pago-dialog";

function formatRelativeTime(dateStr: string): string {
  try {
    const diffMs = Date.now() - new Date(dateStr).getTime();
    const diffMins = Math.floor(diffMs / (1000 * 60));
    if (diffMins < 1) return "abierta hace un momento";
    if (diffMins < 60) return `abierta hace ${diffMins} min`;
    const diffHours = Math.floor(diffMins / 60);
    return `abierta hace ${diffHours} h ${diffMins % 60} min`;
  } catch {
    return "";
  }
}

export function CuentasScreen() {
  const branch = useCurrentBranch();
  const { can } = useSession();

  const [version, setVersion] = useState(0);
  const bump = () => setVersion((v) => v + 1);

  const { data: accounts, loading, reload } = useApi(
    () => api.accounts.list(branch.id),
    `${branch.id}:${version}`,
  );

  const { data: settings } = useApi(
    () => api.settings.get(branch.id),
    branch.id,
  );

  const { data: catalog } = useApi(
    () => api.catalog.list(branch.id),
    branch.id,
  );

  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [activeAccount, setActiveAccount] = useState<AccountDetail | null>(null);

  const [openNewDialog, setOpenNewDialog] = useState(false);
  const [openPayDialog, setOpenPayDialog] = useState(false);
  const [openUnpaidDialog, setOpenUnpaidDialog] = useState(false);
  const [openResolveDialog, setOpenResolveDialog] = useState(false);

  const [productSearch, setProductSearch] = useState("");
  const [busyAction, setBusyAction] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  const usesTables = settings?.features?.uses_tables ?? false;

  const unpaidAccounts = useMemo(
    () => (accounts ?? []).filter((a) => a.status === "NO_PAGO"),
    [accounts],
  );

  // Load detail for selected account
  useEffect(() => {
    if (!selectedId && accounts && accounts.length > 0) {
      setSelectedId(accounts[0].id);
    }
  }, [accounts, selectedId]);

  useEffect(() => {
    if (selectedId) {
      api.accounts
        .get(selectedId)
        .then((acc) => setActiveAccount(acc))
        .catch(() => setActiveAccount(null));
    } else {
      setActiveAccount(null);
    }
  }, [selectedId, version]);

  const searchResults = useMemo(() => {
    const q = productSearch.trim().toLowerCase();
    if (!q || !catalog) return [];
    return catalog.filter((item) => item.name.toLowerCase().includes(q)).slice(0, 8);
  }, [catalog, productSearch]);

  async function handleAddProduct(item: CatalogItem) {
    if (!activeAccount) return;
    setActionError(null);
    try {
      const updated = await api.accounts.addLine(activeAccount.id, {
        id: crypto.randomUUID(),
        product_id: item.product_id,
        qty: "1.0000",
      });
      setActiveAccount(updated);
      setProductSearch("");
      bump();
    } catch (err) {
      setActionError(friendlyError(err));
    }
  }

  async function handleRemoveLine(lineId: string) {
    if (!activeAccount) return;
    setActionError(null);
    try {
      const updated = await api.accounts.removeLine(activeAccount.id, lineId);
      setActiveAccount(updated);
      bump();
    } catch (err) {
      setActionError(friendlyError(err));
    }
  }

  async function handleCancelAccount() {
    if (!activeAccount) return;
    if (activeAccount.lines.length > 0 && !can("pos:refund")) {
      setActionError("Para anular una cuenta con productos se requiere autorización (pos:refund).");
      return;
    }
    setActionError(null);
    setBusyAction(true);
    try {
      await api.accounts.cancel(activeAccount.id);
      setSelectedId(null);
      setActiveAccount(null);
      bump();
    } catch (err) {
      setActionError(friendlyError(err));
    } finally {
      setBusyAction(false);
    }
  }

  return (
    <div className="flex flex-1 flex-col overflow-hidden bg-slate-50">
      {/* Aviso arriba: Por decidir */}
      {can("pos:resolve_unpaid") && unpaidAccounts.length > 0 && (
        <div className="flex items-center justify-between border-b border-amber-200 bg-amber-50 px-6 py-2.5 text-xs text-amber-900">
          <div className="flex items-center gap-2 font-medium">
            <AlertCircle className="size-4 text-amber-600" />
            <span>
              Hay {unpaidAccounts.length}{" "}
              {unpaidAccounts.length === 1 ? "cuenta por decidir" : "cuentas por decidir"}
            </span>
          </div>
          <button
            type="button"
            onClick={() => setOpenResolveDialog(true)}
            className="font-bold underline hover:text-amber-950"
          >
            Revisar
          </button>
        </div>
      )}

      {/* Barra de cabecera */}
      <div className="flex h-14 shrink-0 items-center justify-between border-b border-slate-200 bg-white px-6">
        <div>
          <h1 className="text-lg font-bold text-slate-900">Cuentas abiertas</h1>
        </div>
        {can("pos:order") && (
          <Button onClick={() => setOpenNewDialog(true)} size="sm" className="gap-1.5">
            <Plus className="size-4" /> Nueva cuenta
          </Button>
        )}
      </div>

      {/* Contenido principal en dos columnas: Lista y Detalle */}
      <div className="flex flex-1 overflow-hidden">
        {/* Columna Izquierda: Lista de cuentas vivas */}
        <div className="w-full border-r border-slate-200 bg-slate-50/60 p-4 overflow-y-auto md:w-80 lg:w-96 space-y-3">
          {loading && !accounts ? (
            <div className="space-y-3">
              {[1, 2, 3].map((i) => (
                <div key={i} className="h-24 animate-pulse rounded-2xl bg-slate-200/60" />
              ))}
            </div>
          ) : !accounts || accounts.length === 0 ? (
            <div className="flex flex-col items-center justify-center p-8 text-center text-slate-400">
              <Receipt className="size-10 stroke-1 mb-2" />
              <p className="text-sm font-medium">No hay cuentas abiertas</p>
              <p className="text-xs mt-1">Hacé clic en &quot;Nueva cuenta&quot; para abrir una.</p>
            </div>
          ) : (
            accounts.map((acc: AccountSummary) => {
              const isSelected = selectedId === acc.id;
              const isUnpaid = acc.status === "NO_PAGO";
              const title = acc.table_code ? `Mesa ${acc.table_code}` : acc.account_name ?? "Cuenta";

              return (
                <div
                  key={acc.id}
                  onClick={() => setSelectedId(acc.id)}
                  className={cn(
                    "cursor-pointer rounded-2xl border p-4 transition shadow-xs",
                    isSelected
                      ? "border-slate-900 bg-white ring-1 ring-slate-900"
                      : "border-slate-200 bg-white hover:border-slate-300",
                  )}
                >
                  <div className="flex items-start justify-between gap-2">
                    <h3 className="font-bold text-slate-900 text-base">{title}</h3>
                    <span className="font-bold text-slate-900 text-sm">
                      {formatCOP(Number(acc.total))}
                    </span>
                  </div>

                  <div className="mt-2 flex items-center justify-between text-xs text-slate-500">
                    <span>Abrió: {acc.opened_by_name}</span>
                    {isUnpaid ? (
                      <span className="rounded-full bg-amber-50 px-2 py-0.5 font-bold text-amber-700 border border-amber-200">
                        No pagó
                      </span>
                    ) : (
                      <span className="flex items-center gap-1 text-slate-400">
                        <Clock className="size-3" />
                        {formatRelativeTime(acc.opened_at)}
                      </span>
                    )}
                  </div>
                </div>
              );
            })
          )}
        </div>

        {/* Columna Derecha: Detalle de la cuenta */}
        <div className="flex-1 bg-white p-6 overflow-y-auto">
          {activeAccount ? (
            <div className="mx-auto max-w-2xl space-y-6">
              {actionError && (
                <div className="rounded-xl bg-rose-50 p-3 text-xs font-medium text-rose-600">
                  {actionError}
                </div>
              )}

              {/* Encabezado detalle */}
              <div className="flex items-start justify-between border-b border-slate-100 pb-4">
                <div>
                  <h2 className="text-2xl font-bold tracking-tight text-slate-900">
                    {activeAccount.table_code
                      ? `Mesa ${activeAccount.table_code}`
                      : activeAccount.account_name ?? "Cuenta"}
                  </h2>
                  <p className="mt-1 text-xs text-slate-500">
                    Abrió: <span className="font-semibold text-slate-700">{activeAccount.opened_by_name}</span> ·{" "}
                    {formatRelativeTime(activeAccount.opened_at)}
                  </p>
                </div>

                <div className="text-right">
                  <span className="text-xs text-slate-400 block font-medium">Total</span>
                  <span className="text-2xl font-black text-slate-900">
                    {formatCOP(Number(activeAccount.total))}
                  </span>
                </div>
              </div>

              {/* Buscador de productos */}
              <div className="relative">
                <div className="relative">
                  <Search className="absolute left-3.5 top-3 size-4 text-slate-400" />
                  <Input
                    placeholder="Buscar producto para agregar..."
                    value={productSearch}
                    onChange={(e) => setProductSearch(e.target.value)}
                    className="pl-9.5 h-10 rounded-2xl"
                  />
                </div>

                {searchResults.length > 0 && (
                  <div className="absolute z-20 mt-1 max-h-60 w-full overflow-y-auto rounded-2xl border border-slate-200 bg-white p-1.5 shadow-lg space-y-0.5">
                    {searchResults.map((item) => (
                      <button
                        key={item.product_id}
                        type="button"
                        onClick={() => handleAddProduct(item)}
                        className="flex w-full items-center justify-between rounded-xl px-3 py-2 text-left text-xs hover:bg-slate-50 transition"
                      >
                        <div>
                          <span className="font-bold text-slate-900 block">{item.name}</span>
                          <span className="text-slate-400">{item.category}</span>
                        </div>
                        <span className="font-semibold text-slate-700">{formatCOP(Number(item.price))}</span>
                      </button>
                    ))}
                  </div>
                )}
              </div>

              {/* Lista de productos */}
              <div className="space-y-3">
                <h3 className="text-xs font-semibold uppercase tracking-wider text-slate-400">
                  Productos ({activeAccount.lines.length})
                </h3>

                {activeAccount.lines.length === 0 ? (
                  <p className="py-6 text-center text-xs text-slate-400">
                    No hay productos agregados en esta cuenta.
                  </p>
                ) : (
                  <div className="divide-y divide-slate-100 rounded-2xl border border-slate-100 bg-slate-50/50 p-2">
                    {activeAccount.lines.map((line) => (
                      <div key={line.id} className="flex items-center justify-between p-3 text-xs">
                        <div className="space-y-0.5">
                          <p className="font-bold text-slate-900 text-sm">
                            {Number(line.qty) > 1 && `${Number(line.qty)}x `}
                            {line.product_name}
                          </p>
                          <p className="text-slate-500">
                            Agregó: {line.added_by_name} a las {formatTime(line.added_at)}
                          </p>
                          {line.notes && <p className="italic text-slate-400">{line.notes}</p>}
                        </div>

                        {can("pos:order") && (
                          <button
                            type="button"
                            onClick={() => handleRemoveLine(line.id)}
                            className="rounded-lg p-2 text-slate-400 hover:bg-rose-50 hover:text-rose-600 transition"
                            title="Quitar producto"
                          >
                            <Trash2 className="size-4" />
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {/* Botones de acción según permisos */}
              <div className="flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-5">
                <div className="flex gap-2">
                  {can("pos:order") && (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={handleCancelAccount}
                      disabled={busyAction}
                      className="text-slate-600 hover:text-rose-600 hover:bg-rose-50 gap-1.5"
                    >
                      <XCircle className="size-4" />
                      Anular cuenta
                    </Button>
                  )}
                  {can("pos:order") && activeAccount.status === "ABIERTA" && (
                    <Button
                      variant="outline"
                      size="sm"
                      onClick={() => setOpenUnpaidDialog(true)}
                      className="text-amber-700 hover:bg-amber-50 gap-1.5"
                    >
                      <AlertCircle className="size-4 text-amber-600" />
                      No pagó
                    </Button>
                  )}
                </div>

                {can("pos:collect_open") && activeAccount.status === "ABIERTA" && (
                  <Button
                    onClick={() => setOpenPayDialog(true)}
                    className="gap-2 bg-emerald-600 hover:bg-emerald-700 font-bold px-6"
                  >
                    <CreditCard className="size-4" />
                    Cobrar {formatCOP(Number(activeAccount.total))}
                  </Button>
                )}
              </div>
            </div>
          ) : (
            <div className="flex h-full flex-col items-center justify-center text-center text-slate-400">
              <Receipt className="size-12 stroke-1 mb-2" />
              <p className="text-sm font-medium">Seleccioná una cuenta</p>
              <p className="text-xs mt-1">Elegí una cuenta de la lista para ver su detalle y cobrarla.</p>
            </div>
          )}
        </div>
      </div>

      {/* Diálogos */}
      <NuevaCuentaDialog
        open={openNewDialog}
        branchId={branch.id}
        usesTables={usesTables}
        onOpenChange={setOpenNewDialog}
        onCreated={(acc) => {
          setSelectedId(acc.id);
          bump();
        }}
      />

      <CobrarDialog
        open={openPayDialog}
        account={activeAccount}
        onOpenChange={setOpenPayDialog}
        onPaid={() => {
          setSelectedId(null);
          setActiveAccount(null);
          bump();
        }}
      />

      <ReportarNoPagoDialog
        open={openUnpaidDialog}
        account={activeAccount}
        onOpenChange={setOpenUnpaidDialog}
        onReported={(acc) => {
          setActiveAccount(acc);
          bump();
        }}
      />

      <PorDecidirDialog
        open={openResolveDialog}
        accounts={accounts ?? []}
        onOpenChange={setOpenResolveDialog}
        onResolved={() => {
          bump();
        }}
      />
    </div>
  );
}
