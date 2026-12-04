"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import Link from "next/link";

import { NxPage } from "@/components/nexa/nx";
import { api, friendlyError, type BranchSettings, type CatalogItem, type OptionGroupDetail } from "@/lib/api";
import { formatCOP } from "@/lib/format";
import { useCashVersion } from "@/lib/stores/cash";
import { useCart, type AddItemTier } from "@/lib/stores/cart";
import { useCurrentBranch, useSession } from "@/lib/stores/session";

import { CartPanel } from "./cart-panel";
import { CatalogPanel } from "./catalog-panel";
import { CheckoutDialog } from "./checkout-dialog";
import { CustomItemDialog } from "./custom-item-dialog";
import { CustomizeDialog } from "./customize-dialog";
import { holdCurrentSale } from "./held-sales";
import { useLiveQuote } from "./use-live-quote";

type SettingsWithTables = BranchSettings & { features?: { uses_tables?: boolean; [k: string]: unknown } };

const hour = (iso: string) => new Date(iso).toLocaleTimeString("es-CO", { hour: "2-digit", minute: "2-digit" });

/** Punto de venta del diseño definitivo: catálogo a la izquierda y ticket "Venta directa" a la derecha. */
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

  const lines = useCart((state) => state.lines);
  const add = useCart((state) => state.add);
  const clear = useCart((state) => state.clear);
  const quote = useCart((state) => state.quote);
  const units = lines.reduce((s, l) => s + l.qty, 0);
  const canSeeCash = can("cash:open");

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
        setCashOpenedAt(null);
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

  const openCheckout = useCallback(() => {
    const { lines: current, delivery } = useCart.getState();
    if (current.length === 0) return;
    if (delivery.mode === "DOMICILIO" && !delivery.address.trim()) {
      setNotice("Escribí la dirección de entrega antes de cobrar.");
      return;
    }
    setCheckoutOpen(true);
  }, []);

  const handleCatalogAdd = useCallback(
    async (item: CatalogItem, tier?: AddItemTier) => {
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
      setNotice(on ? "Atención en mesas activada. Abrí las mesas desde «Mesas»." : "Atención en mesas desactivada.");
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
        !!document.querySelector("dialog[open]");
      if (fKey) e.preventDefault(); // El navegador no actúa con F1–F12.
      if (dialogOpen) return; // Esc lo maneja cada diálogo; F10 lo maneja el cobro.

      const target = e.target as HTMLElement | null;
      const typing =
        !!target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT");

      if (e.key === "F2") {
        searchRef.current?.focus();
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
  }, [checkoutOpen, customerDialogOpen, customItemOpen, discountOpen, can, branchId, openCheckout]);

  const subtitle =
    businessType === "TIENDA" || businessType === "BODEGA"
      ? "Escaneá códigos, pesá productos y cobrá."
      : businessType === "LICORERA"
        ? "Venta rápida por botella, unidad y combo."
        : "Venta rápida en mostrador o para llevar.";

  const actions = (
    <>
      {canSeeCash && cashOpenedAt !== undefined && (
        <Link
          href="/caja"
          className="pvswitch"
          title={cashOpenedAt ? "Ver la caja del turno" : "Abrí la caja para vender"}
        >
          <span className={`pvcashdot${cashOpenedAt ? "" : " off"}`} aria-hidden="true" />
          {cashOpenedAt ? `Caja abierta · ${hour(cashOpenedAt)}` : "Caja cerrada · abrir turno"}
        </Link>
      )}
      {can("settings:write") && settings && (
        <label className="pvswitch" title="Activar la atención en mesas">
          <input
            type="checkbox"
            role="switch"
            checked={usesTables}
            aria-checked={usesTables}
            disabled={savingTables}
            onChange={(e) => toggleTables(e.target.checked)}
          />
          <span className="pvsw" aria-hidden="true" />
          <span>Mesas</span>
        </label>
      )}
    </>
  );

  return (
    <NxPage kind="pv" title="Punto de venta" subtitle={subtitle} actions={actions}>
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

      <div className="pvsplit">
        <CatalogPanel
          items={catalog}
          loading={loading}
          onAdd={handleCatalogAdd}
          searchRef={searchRef}
          onCustomItem={can("pos:custom_item") ? () => setCustomItemOpen(true) : undefined}
        />
        <CartPanel
          onCharge={openCheckout}
          customerDialogOpen={customerDialogOpen}
          onCustomerDialogOpenChange={setCustomerDialogOpen}
          discountDialogOpen={discountOpen}
          onDiscountDialogOpenChange={setDiscountOpen}
          allowPriceOverride={settings?.pos.allow_price_override ?? false}
          maxDiscountPct={Number(settings?.pos.max_discount_pct ?? 0)}
          ticketWidth={settings?.print.ticket_width_mm ?? 80}
        />
      </div>

      {/* Celular y tablet vertical: barra fija que lleva al ticket. */}
      {units > 0 && (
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
        onRequestInvoice={() => {
          setCheckoutOpen(false);
          setCustomerDialogOpen(true);
        }}
        onCompleted={() => {
          clear();
          loadCatalog();
          searchRef.current?.focus();
        }}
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
    </NxPage>
  );
}
