"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";

import { ShoppingBag, UtensilsCrossed } from "lucide-react";

import { ExecTopbar } from "@/components/nexa/exec-topbar";
import { OpenShift } from "@/components/caja/open-shift";
import { PvModal } from "./pv-modal";
import { shiftAction } from "./shift-action";
import { CobrarDialog } from "@/components/cuentas/cobrar-dialog";
import {
  api,
  friendlyError,
  type AccountDetail,
  type AccountSummary,
  type BranchSettings,
  type CatalogItem,
  type OptionGroupDetail,
  type TableInfo,
} from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { useCashVersion } from "@/lib/stores/cash";
import { useCart, type AddItemTier } from "@/lib/stores/cart";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

import { CartPanel } from "./cart-panel";
import { CatalogPanel } from "./catalog-panel";
import { CheckoutDialog } from "./checkout-dialog";
import { CustomItemDialog } from "./custom-item-dialog";
import { CustomizeDialog } from "./customize-dialog";
import { WeightDialog } from "./weight-dialog";
import { countUnits, isWeighed } from "@/lib/weight";
import { holdCurrentSale } from "./held-sales";
import { OpenTableDialog } from "./open-table-dialog";
import { SalonPanel, tableNumber } from "./salon-panel";
import { TableTicketPanel } from "./table-ticket-panel";
import { useLiveQuote } from "./use-live-quote";

type SettingsWithTables = BranchSettings & { features?: { uses_tables?: boolean; [k: string]: unknown } };

const hour = (iso: string) => new Date(iso).toLocaleTimeString("es-CO", { hour: "2-digit", minute: "2-digit" });

type PosMode = "mesas" | "directa";

/**
 * Punto de venta del diseño definitivo. Con mesas activas arranca en el salón
 * («Mesas»): se elige una mesa y se arma su comanda. «Venta directa» es el
 * ticket de mostrador: catálogo a la izquierda y ticket a la derecha.
 */
export function PosScreen() {
  const branch = useCurrentBranch();
  const branchId = branch.id;
  const { can, businessType, usesTables, loadFeatures } = useSession();
  const cashVersion = useCashVersion();
  const [catalog, setCatalog] = useState<CatalogItem[]>([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [checkoutOpen, setCheckoutOpen] = useState(false);
  const [customerDialogOpen, setCustomerDialogOpen] = useState(false);
  const [customItemOpen, setCustomItemOpen] = useState(false);
  const [discountOpen, setDiscountOpen] = useState(false);
  const [customizeItem, setCustomizeItem] = useState<{
    item: CatalogItem;
    tier?: AddItemTier;
    groups: OptionGroupDetail[];
  } | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [settings, setSettings] = useState<BranchSettings | null>(null);
  const [cashOpenedAt, setCashOpenedAt] = useState<string | null | undefined>(undefined);
  const [registerName, setRegisterName] = useState<string | null>(null);
  const [savingTables, setSavingTables] = useState(false);
  const searchRef = useRef<HTMLInputElement>(null);

  // Mesas: salón, cuenta abierta de la mesa elegida y su cobro.
  const [modePick, setModePick] = useState<PosMode>("mesas");
  const mode: PosMode = usesTables ? modePick : "directa";
  const [tables, setTables] = useState<TableInfo[]>([]);
  const [accounts, setAccounts] = useState<AccountSummary[]>([]);
  const [salonLoading, setSalonLoading] = useState(true);
  const [salonVersion, setSalonVersion] = useState(0);
  const [accountId, setAccountId] = useState<string | null>(null);
  const [account, setAccount] = useState<AccountDetail | null>(null);
  const [busyTableId, setBusyTableId] = useState<string | null>(null);
  const [seatFor, setSeatFor] = useState<TableInfo | null>(null);
  const [accountBusy, setAccountBusy] = useState(false);
  const [payOpen, setPayOpen] = useState(false);
  const accountSeq = useRef(0);
  const canOrder = can("pos:order");
  const canCollect = can("pos:collect_open");

  const lines = useCart((state) => state.lines);
  const add = useCart((state) => state.add);
  const clear = useCart((state) => state.clear);
  const quote = useCart((state) => state.quote);
  const units = countUnits(lines);
  const [ticketVisible, setTicketVisible] = useState(false);
  useEffect(() => {
    const ticket = document.getElementById("pvTicket");
    if (!ticket) return;
    const observer = new IntersectionObserver(([entry]) => setTicketVisible(entry.isIntersecting),
      { rootMargin: "0px 0px -85px 0px" });
    observer.observe(ticket);
    return () => observer.disconnect();
  }, [mode, accountId, account?.id]);
  /** Producto por kilo esperando el peso: va al carrito o a la cuenta de la mesa. */
  const [weighItem, setWeighItem] = useState<{ item: CatalogItem; toTable: boolean } | null>(null);
  const canSeeCash = can("cash:open") && can("cash:movement");
  const canCheckShift = can("cash:movement");
  const [opening, setOpening] = useState(false);
  const [checking, setChecking] = useState(false);
  const checkingRef = useRef(false);
  const prompted = useRef<string | null>(null);
  const needsShift = settings?.cash.require_session !== false;
  const closed = needsShift && cashOpenedAt === null;

  useEffect(() => {
    if (settings && closed && canSeeCash && prompted.current !== branchId) {
      prompted.current = branchId;
      setOpening(true);
    }
  }, [branchId, settings, closed, canSeeCash]);

  // F1.14: cotización en vivo; los totales del POS salen solo de aquí.
  useLiveQuote(branchId);

  const loadCatalog = useCallback(async () => {
    try {
      setCatalog(await api.catalog.list(branchId));
      setLoadError(null);
    } catch {
      setLoadError("No se pudo cargar el catálogo.");
    } finally {
      setLoading(false);
    }
  }, [branchId]);

  useEffect(() => {
    // Ajustes de la sucursal: cambio de precio (F1.9), propinas (F1.10) y mesas.
    let alive = true;
    api.settings
      .get(branchId)
      .then((s) => alive && setSettings(s))
      .catch(() => alive && setSettings(null));
    return () => {
      alive = false;
    };
  }, [branchId]);

  useEffect(() => {
    // Caja del turno: estado en el encabezado y nombre para la tirilla (F1.15).
    let alive = true;
    api.cash
      .current(branchId)
      .then((c) => {
        if (!alive) return;
        setRegisterName(c?.session.register_name ?? null);
        setCashOpenedAt(c?.session.opened_at ?? null);
      })
      .catch(() => {
        if (!alive) return;
        setRegisterName(null);
        setCashOpenedAt(undefined);
      });
    return () => {
      alive = false;
    };
  }, [branchId, cashVersion]);

  useEffect(() => {
    // Carga inicial del catalogo de la sucursal.
    // eslint-disable-next-line react-hooks/set-state-in-effect
    loadCatalog();
  }, [loadCatalog]);

  useEffect(() => {
    // Salón: mesas y cuentas vivas de la sede (solo en modo «Mesas»).
    if (mode !== "mesas") return;
    let alive = true;
    Promise.all([api.tables.list(branchId), api.accounts.list(branchId)])
      .then(([t, a]) => {
        if (!alive) return;
        setTables(t);
        setAccounts(a);
      })
      .catch((err) => alive && setNotice(friendlyError(err)))
      .finally(() => alive && setSalonLoading(false));
    return () => {
      alive = false;
    };
  }, [branchId, mode, salonVersion]);

  useEffect(() => {
    // Refresco en tiempo real del salón cada 15 s y al volver al foco.
    if (mode !== "mesas") return;
    const refresh = () => {
      if (document.visibilityState === "visible") setSalonVersion((v) => v + 1);
    };
    const id = window.setInterval(refresh, 15_000);
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", refresh);
    return () => {
      window.clearInterval(id);
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", refresh);
    };
  }, [mode]);

  useEffect(() => {
    // Comanda: la cuenta de la mesa elegida.
    if (!accountId) return;
    let alive = true;
    const seq = ++accountSeq.current;
    api.accounts
      .get(accountId)
      .then((a) => alive && seq === accountSeq.current && setAccount(a))
      .catch((err) => alive && setNotice(friendlyError(err)));
    return () => {
      alive = false;
    };
  }, [accountId]);

  const reloadSalon = () => setSalonVersion((v) => v + 1);

  function backToSalon() {
    setAccountId(null);
    setAccount(null);
    reloadSalon();
  }

  function pickMode(next: PosMode) {
    setModePick(next);
    if (next === "mesas") reloadSalon();
  }

  /** Mesa libre: se abre una cuenta nueva. Mesa ocupada: se continúa su comanda. */
  async function pickTable(table: TableInfo) {
    setNotice(null);
    if (table.status === "OCUPADA") {
      const acc = accounts.find((a) => a.id === table.account_id || a.table_id === table.id);
      const id = table.account_id ?? acc?.id ?? null;
      if (!id) {
        setNotice("No se encontró la cuenta de esta mesa. Recargue el salón.");
        return;
      }
      setAccount(null);
      setAccountId(id);
      return;
    }
    if (!canOrder) return;
    setSeatFor(table);
  }

  /** Mesa libre elegida y comensales dichos: se abre la cuenta. */
  async function openTable(table: TableInfo, guests: number) {
    setBusyTableId(table.id);
    try {
      const acc = await api.accounts.open({
        id: crypto.randomUUID(),
        branch_id: branchId,
        table_id: table.id,
        account_name: `${guests} ${guests === 1 ? "comensal" : "comensales"}`,
      });
      accountSeq.current++;
      setAccount(acc);
      setAccountId(acc.id);
      setSeatFor(null);
      reloadSalon();
    } catch (err) {
      setNotice(friendlyError(err));
      setSeatFor(null);
      reloadSalon();
    } finally {
      setBusyTableId(null);
    }
  }

  /** Producto tocado en la comanda: se guarda como línea de la cuenta (UUID por intento). */
  async function addToTable(item: CatalogItem, tier?: AddItemTier, kg?: number) {
    if (!account || !canOrder) return;
    setNotice(null);
    if (kg == null && isWeighed(item.unit_measure_code)) {
      setWeighItem({ item, toTable: true });
      return;
    }
    if (tier) {
      setNotice(`Las presentaciones todavía no se pueden cargar a una mesa. Agregue «${item.name}» por unidad.`);
      return;
    }
    try {
      const prod = await api.products.get(item.product_id, branchId);
      if (prod.option_groups?.some((g) => g.active && g.min_select > 0)) {
        setNotice(
          `«${item.name}» tiene opciones obligatorias y la comanda de mesa todavía no las guarda. Déjelas opcionales en Inventario › Modificadores (si el cliente no pide nada, se prepara normal) o véndalo en «Venta directa».`,
        );
        return;
      }
    } catch {
      // Si no se pueden leer las opciones, se agrega el producto tal cual.
    }
    const seq = ++accountSeq.current;
    try {
      const next = await api.accounts.addLine(account.id, {
        id: crypto.randomUUID(),
        product_id: item.product_id,
        qty: kg != null ? kg.toFixed(3) : "1",
      });
      if (seq === accountSeq.current) setAccount(next);
    } catch (err) {
      setNotice(friendlyError(err));
    }
  }

  async function removeTableLine(lineId: string) {
    if (!account) return;
    setAccountBusy(true);
    const seq = ++accountSeq.current;
    try {
      const next = await api.accounts.removeLine(account.id, lineId);
      if (seq === accountSeq.current) setAccount(next);
    } catch (err) {
      setNotice(friendlyError(err));
    } finally {
      setAccountBusy(false);
    }
  }

  /** Mesa abierta por error: se anula la cuenta vacía y la mesa queda libre. */
  async function releaseTable() {
    if (!account || account.lines.length > 0) return;
    setAccountBusy(true);
    try {
      await api.accounts.cancel(account.id);
      backToSalon();
    } catch (err) {
      setNotice(friendlyError(err));
    } finally {
      setAccountBusy(false);
    }
  }

  const checkShift = useCallback(async (target: PosMode) => {
    if (checkingRef.current) return;
    checkingRef.current = true;
    setChecking(true);
    try {
      // Los meseros sin acceso a cajas dependen de la validación de accounts.rs.
      if (target === "mesas" ? canSeeCash : needsShift) {
        const current = canCheckShift ? await api.cash.current(branchId) : null;
        const shared = !current && target === "mesas"
          ? (await api.cashRegisters.list(branchId)).filter(r => r.open_session).length : 0;
        if (useSession.getState().branchId !== branchId) return;
        setCashOpenedAt(current?.session.opened_at ?? null);
        setRegisterName(current?.session.register_name ?? null);
        const action = shiftAction(target, !!current, shared, canSeeCash);
        if (action === "open") {
          setOpening(true);
          return;
        }
        if (action !== "pay") {
          setNotice("Necesitas un turno de caja. Pide ayuda al responsable de caja.");
          return;
        }
      }
      if (target === "mesas") setPayOpen(true);
      else setCheckoutOpen(true);
    } catch {
      setNotice("No se pudo verificar el turno de caja. Intenta de nuevo antes de cobrar.");
    } finally {
      checkingRef.current = false;
      setChecking(false);
    }
  }, [branchId, canCheckShift, canSeeCash, needsShift]);

  const openCheckout = useCallback(() => {
    if (closed && canSeeCash) {
      setOpening(true);
      return;
    }
    const { lines: current, delivery, customer, customerAlias } = useCart.getState();
    if (current.length === 0) return;
    if (settings?.pos.allow_anonymous_sales === false && !customer && !customerAlias?.trim()) {
      setCustomerDialogOpen(true);
      return;
    }
    if (delivery.mode === "DOMICILIO" && !delivery.feeReady) {
      setNotice("Confirma la tarifa del domicilio antes de cobrar.");
      return;
    }
    if (delivery.mode === "DOMICILIO" && !delivery.address.trim()) {
      setNotice("Escribe la dirección de entrega antes de cobrar.");
      return;
    }
    void checkShift("directa");
  }, [settings, checkShift, closed, canSeeCash]);

  const handleCatalogAdd = useCallback(
    async (item: CatalogItem, tier?: AddItemTier) => {
      if (isWeighed(item.unit_measure_code)) {
        setWeighItem({ item, toTable: false });
        return;
      }
      try {
        const prod = await api.products.get(item.product_id, branchId);
        if (prod.option_groups && prod.option_groups.length > 0) {
          setCustomizeItem({ item, tier, groups: prod.option_groups });
          return;
        }
      } catch {
        // En caso de error consultando opciones, se añade directamente
      }
      add(item, tier);
    },
    [add, branchId],
  );

  /** El interruptor "Mesas" activa o desactiva la atención en mesas de la sede. */
  async function toggleTables(on: boolean) {
    if (!settings) return;
    setSavingTables(true);
    try {
      const s = settings as SettingsWithTables;
      const next = { ...s, features: { ...(s.features ?? {}), uses_tables: on } } as BranchSettings;
      await api.settings.update(branchId, next);
      setSettings(next);
      window.dispatchEvent(new CustomEvent("nexa:settings-updated", { detail: next }));
      await loadFeatures();
      if (on) {
        setModePick("mesas");
        setAccountId(null);
        setAccount(null);
        reloadSalon();
      }
      setNotice(null);
    } catch (err) {
      setNotice(friendlyError(err));
    } finally {
      setSavingTables(false);
    }
  }

  useEffect(() => {
    /** Atajos de F1.14; solo con el POS activo y sin otro diálogo abierto (salvo Esc). */
    function onKey(e: KeyboardEvent) {
      const fKey = /^F([1-9]|1[0-2])$/.test(e.key);
      const dialogOpen =
        checkoutOpen ||
        customerDialogOpen ||
        customItemOpen ||
        discountOpen ||
        !!document.querySelector('dialog[open], [role="menu"], [role="dialog"][data-open]');
      if (fKey) e.preventDefault(); // El navegador no actúa con F1–F12.
      if (dialogOpen) return; // Esc lo maneja cada diálogo; F10 lo maneja el cobro.
      if (mode === "mesas" && !accountId) return; // En el salón no hay catálogo.
      const tableMode = mode === "mesas";

      const target = e.target as HTMLElement | null;
      const typing =
        !!target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT");

      if (e.key === "F2") {
        searchRef.current?.focus();
      } else if (tableMode && fKey) {
        // Los atajos del ticket de venta directa no aplican a la comanda de una mesa.
      } else if (e.key === "F4") {
        setCustomerDialogOpen(true);
      } else if (e.key === "F6") {
        const { selectedKey, lines: current } = useCart.getState();
        const selected = current.find((l) => l.key === selectedKey);
        if (selected && selected.productId !== null) setDiscountOpen(true);
      } else if (e.key === "F8") {
        setNotice(holdCurrentSale(branchId));
      } else if (e.key === "F9") {
        openCheckout();
      } else if (!typing && !e.ctrlKey && !e.metaKey && !e.altKey && /^[\p{L}\p{N}]$/u.test(e.key)) {
        // Escribir para buscar: la tecla pasa al buscador ya escrita.
        e.preventDefault();
        const input = searchRef.current;
        if (input) {
          input.focus();
          const setter = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set;
          setter?.call(input, input.value + e.key);
          input.dispatchEvent(new Event("input", { bubbles: true }));
        }
      }
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [checkoutOpen, customerDialogOpen, customItemOpen, discountOpen, can, branchId, openCheckout, mode, accountId]);

  const subtitle =
    mode === "mesas"
      ? accountId
        ? "Toque los productos para agregarlos a la comanda."
        : "Toque una mesa para abrir o continuar su comanda."
      : businessType === "TIENDA" || businessType === "BODEGA"
      ? "Escanee códigos, pese productos y cobre."
      : businessType === "LICORERA"
        ? "Venta rápida por botella, unidad y combo."
        : "Venta rápida en mostrador o para llevar.";

  const openTables = tables.filter((t) => t.status === "OCUPADA").length;
  const tableUnits = (account?.lines ?? []).reduce((s, l) => s + Number(l.qty), 0);

  const actions = (
    <div className="pos-actions">
      {canSeeCash && cashOpenedAt !== undefined && (
        <Link
          href="/caja"
          onClick={(e) => {
            if (!cashOpenedAt) {
              e.preventDefault();
              setOpening(true);
            }
          }}
          title={cashOpenedAt ? "Ver la caja del turno" : "Abre la caja para vender"}
          className={`inline-flex h-10 items-center gap-2 rounded-xl border px-3.5 text-xs font-semibold shadow-2xs transition ${
            cashOpenedAt
              ? "border-slate-200 bg-white text-emerald-700 hover:bg-slate-50"
              : "border-amber-200 bg-amber-50 text-amber-800 hover:bg-amber-100"
          }`}
        >
          <span
            className={`size-2 rounded-full ${cashOpenedAt ? "bg-emerald-500" : "bg-amber-500"}`}
            aria-hidden="true"
          />
          {cashOpenedAt ? `Caja abierta · ${hour(cashOpenedAt)}` : "Caja cerrada · abrir turno"}
        </Link>
      )}
      {cashOpenedAt && can("cash:close") && (
        <Link className="rounded-xl border border-slate-200 bg-white px-3 py-2 text-sm font-semibold" href="/caja#arqueo"
          onClick={(e) => {
            if (lines.length) {
              e.preventDefault();
              setNotice("Antes de cerrar, cobra la venta o déjala en espera.");
            }
          }}>Terminar jornada</Link>
      )}
      {can("settings:write") && settings && (
        <label
          className="inline-flex h-10 cursor-pointer items-center gap-2.5 rounded-xl border border-slate-200 bg-white px-3.5 text-xs font-semibold text-slate-800 shadow-2xs transition hover:bg-slate-50"
          title="Activar la atención en mesas"
        >
          <input
            type="checkbox"
            role="switch"
            className="sr-only"
            checked={usesTables}
            aria-checked={usesTables}
            disabled={savingTables}
            onChange={(e) => toggleTables(e.target.checked)}
          />
          <span
            aria-hidden="true"
            className={`relative inline-flex h-5 w-9 shrink-0 items-center rounded-full transition ${
              usesTables ? "bg-indigo-600" : "bg-slate-300"
            }`}
          >
            <span
              className={`inline-block size-3.5 rounded-full bg-white shadow transition-transform ${
                usesTables ? "translate-x-4.5" : "translate-x-1"
              }`}
            />
          </span>
          <span>{usesTables ? "Mesas activas" : "Activar mesas"}</span>
        </label>
      )}
      {usesTables && (
        <div
          className="inline-flex h-10 items-center rounded-xl bg-slate-200/70 p-1"
          role="tablist"
          aria-label="Tipo de atención"
        >
          <button
            type="button"
            role="tab"
            aria-selected={mode === "directa"}
            onClick={() => pickMode("directa")}
            className={`inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-xs font-semibold transition ${
              mode === "directa"
                ? "bg-white text-indigo-700 shadow-2xs"
                : "text-slate-600 hover:text-slate-900"
            }`}
          >
            <ShoppingBag className="size-3.5" />
            Mostrador
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "mesas"}
            onClick={() => pickMode("mesas")}
            className={`inline-flex h-8 items-center gap-1.5 rounded-lg px-3 text-xs font-semibold transition ${
              mode === "mesas"
                ? "bg-white text-indigo-700 shadow-2xs"
                : "text-slate-600 hover:text-slate-900"
            }`}
          >
            <UtensilsCrossed className="size-3.5" />
            Mesas
            {openTables > 0 && (
              <span className="ml-0.5 rounded-full bg-indigo-100 px-1.5 py-0.2 text-[10px] font-bold text-indigo-700">
                {openTables}
              </span>
            )}
          </button>
        </div>
      )}
    </div>
  );

  return (
    <div className="pos-workspace">
      <ExecTopbar />
      <div className="pv pos-stage" data-mode={mode}>
        <div className="pos-heading">
          <div>

            <h1 className="text-2xl font-bold tracking-tight text-slate-900">Punto de venta</h1>
            <p className={mode === "mesas" ? "text-xs text-slate-500" : "sr-only"}>{subtitle}</p>
          </div>
          {actions}
        </div>
      {notice && (
        <p className="pvwarn pvnotice" role="status">
          <span>{notice}</span>
          <button type="button" className="pvlink" onClick={() => setNotice(null)} aria-label="Cerrar aviso">
            ×
          </button>
        </p>
      )}
      {loadError && (
        <p className="pvwarn pvnotice" role="alert">
          <span>{loadError}</span>
          <button type="button" className="pvlink" onClick={loadCatalog}>
            Reintentar
          </button>
        </p>
      )}

      {mode === "mesas" && !accountId ? (
        <SalonPanel
          tables={tables}
          accounts={accounts}
          loading={salonLoading}
          busyTableId={busyTableId}
          canOpen={canOrder}
          onPick={pickTable}
        />
      ) : mode === "mesas" ? (
        <div className="pvsplit">
          <CatalogPanel items={catalog} loading={loading} onAdd={addToTable} searchRef={searchRef} />
          <TableTicketPanel
            account={account}
            catalog={catalog}
            busy={accountBusy}
            canOrder={canOrder}
            canCollect={canCollect}
            onBack={backToSalon}
            onRemoveLine={removeTableLine}
            onPay={() => void checkShift("mesas")}
            onRelease={releaseTable}
          />
        </div>
      ) : (
        <div className="pvsplit">
          <CatalogPanel
            items={catalog}
            loading={loading}
            onAdd={handleCatalogAdd}
            searchRef={searchRef}
          />
          <CartPanel
            catalog={catalog}
            onCharge={openCheckout}
            checkingShift={checking}
            openShift={closed && canSeeCash ? () => setOpening(true) : undefined}
            customerDialogOpen={customerDialogOpen}
            onCustomerDialogOpenChange={setCustomerDialogOpen}
            discountDialogOpen={discountOpen}
            onDiscountDialogOpenChange={setDiscountOpen}
            allowPriceOverride={settings?.pos.allow_price_override ?? false}
            maxDiscountPct={Number(settings?.pos.max_discount_pct ?? 0)}
            ticketWidth={settings?.print.ticket_width_mm ?? 80}
            onCustomItem={can("pos:custom_item") ? () => setCustomItemOpen(true) : undefined}
            allowAlias={settings?.pos.allow_alias_sales !== false}
            requireCustomer={settings?.pos.allow_anonymous_sales === false}
          />
        </div>
      )}

      {/* Celular y tablet vertical: barra fija que lleva al ticket. */}
      {!ticketVisible && mode === "mesas" && account && (
        <div className="pvbar">
          <span>
            {account.table_code ? `Mesa ${tableNumber(account.table_code)}` : "Cuenta"} ·{" "}
            {tableUnits === 1 ? "1 unidad" : `${tableUnits} unidades`}
          </span>
          <button
            type="button"
            onClick={() => document.getElementById("pvTicket")?.scrollIntoView({ behavior: "smooth", block: "start" })}
          >
            Ver pedido · {formatCOP(Number(account.total))}
          </button>
        </div>
      )}
      {!ticketVisible && mode === "directa" && units > 0 && (
        <div className="pvbar">
          <span>Venta · {units === 1 ? "1 unidad" : `${units} unidades`}</span>
          <button
            type="button"
            onClick={() => document.getElementById("pvTicket")?.scrollIntoView({ behavior: "smooth", block: "start" })}
          >
            Ver pedido · {formatCOP(Number(quote?.total ?? 0))}
          </button>
        </div>
      )}

      <PvModal open={opening && canSeeCash} title="Apertura de turno" onClose={() => setOpening(false)}>
        <OpenShift key={branchId} branchId={branchId} branchName={branch.name} onOpened={() => {
          setOpening(false);
          setCashOpenedAt(undefined);
          setNotice("Turno abierto. Ya puedes cobrar.");
        }} />
      </PvModal>
      <CustomItemDialog open={customItemOpen} onOpenChange={setCustomItemOpen} />

      <CheckoutDialog
        open={checkoutOpen}
        onOpenChange={setCheckoutOpen}
        lines={lines}
        initialMethod="EFECTIVO"
        branchId={branchId}
        tipsEnabled={settings?.tips.enabled ?? false}
        suggestedTipPct={Number(settings?.tips.suggested_pct ?? 0)}
        ticketWidth={settings?.print.ticket_width_mm ?? 80}
        registerName={registerName}
        usesCredit={settings?.features?.uses_credit ?? settings?.uses_credit}
        onCompleted={() => {
          clear();
          loadCatalog();
          searchRef.current?.focus();
        }}
      />

      <CobrarDialog
        open={payOpen}
        account={account}
        onOpenChange={setPayOpen}
        onPaid={() => {
          backToSalon();
          loadCatalog();
        }}
      />

      <OpenTableDialog
        table={seatFor}
        busy={seatFor !== null && busyTableId === seatFor.id}
        onConfirm={(guests) => seatFor && openTable(seatFor, guests)}
        onClose={() => setSeatFor(null)}
      />

      <WeightDialog
        target={
          weighItem && {
            name: weighItem.item.name,
            pricePerKg: Number(weighItem.item.price ?? 0),
            taxRate: weighItem.item.tax_rate != null ? Number(weighItem.item.tax_rate) : null,
            available: weighItem.item.available != null ? Number(weighItem.item.available) : null,
          }
        }
        onConfirm={(kg) => {
          if (!weighItem) return;
          if (weighItem.toTable) addToTable(weighItem.item, undefined, kg);
          else add(weighItem.item, undefined, undefined, kg);
        }}
        onClose={() => setWeighItem(null)}
      />

      {customizeItem && (
        <CustomizeDialog
          open={!!customizeItem}
          item={customizeItem.item}
          optionGroups={customizeItem.groups}
          onClose={() => setCustomizeItem(null)}
          onConfirm={(optionIds, optionNames, priceDelta) => {
            add(customizeItem.item, customizeItem.tier, { optionIds, optionNames, priceDelta });
          }}
        />
      )}
      </div>
    </div>
  );
}
