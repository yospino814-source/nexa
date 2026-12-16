"use client";

import { useState } from "react";
import Link from "next/link";
import { AlertTriangle, Loader2, RotateCw, Save, Store } from "lucide-react";

import {
  api,
  friendlyError,
  type FiscalNumbering,
  type FiscalSettings,
} from "@/lib/api";
import { useApi } from "@/lib/api/use-api";
import { useCurrentBranch, useSession } from "@/lib/stores/session";
import { FISCAL_LABELS } from "@/components/fiscal/fiscal-status";
import { cn } from "@/lib/utils";


const EMPTY_NUMBERING: FiscalNumbering = {
  prefix: "",
  resolution_number: null,
  next_number: null,
  range_to: null,
  resolution_date: null,
  valid_until: null,
};

const input =
  "h-11 w-full rounded-xl border border-slate-200 bg-white px-3 text-sm outline-none focus:border-indigo-500 focus:ring-4 focus:ring-indigo-100 disabled:bg-slate-50 disabled:text-slate-500";

export function FiscalScreen() {
  const currentBranch = useCurrentBranch();
  const branches = useSession((s) => s.branches);
  const [branchId, setBranchId] = useState<string>(currentBranch.id);
  const issuer = useApi(() => api.business.get(), `fiscal-issuer:${currentBranch.id}`);
  const { data, loading, error, reload } = useApi(() => api.fiscal.settings(branchId), `fiscal:${branchId}`);

  return (
    <div className="space-y-6 p-6 pb-24 lg:p-10 lg:pb-24">
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="text-3xl font-bold tracking-tight">Facturación electrónica</h1>
          <p className="mt-1 max-w-2xl text-slate-500">
            Prepara los datos fiscales de esta sede. NEXA todavía no transmite documentos a la DIAN.
          </p>
        </div>
        {branches.length > 1 && (
          <label className="flex flex-col gap-1 text-sm font-medium text-slate-700">
            Sede
            <span className="flex h-11 items-center gap-2 rounded-xl border border-slate-200 bg-white px-3">
              <Store className="size-4 text-slate-400" aria-hidden />
              <select value={branchId} onChange={(e) => setBranchId(e.target.value)} className="bg-transparent outline-none">
                {branches.map((b) => (
                  <option key={b.id} value={b.id}>
                    {b.name}
                  </option>
                ))}
              </select>
            </span>
          </label>
        )}
      </div>

      {loading && !data ? (
        <div className="flex h-64 items-center justify-center text-slate-500">
          <Loader2 className="size-6 animate-spin" aria-hidden />
          <span className="sr-only">Cargando</span>
        </div>
      ) : error || !data ? (
        <p className="rounded-xl bg-rose-50 p-3 text-sm text-rose-600">{friendlyError(error)}</p>
      ) : (
        <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_380px]">
          <SettingsForm key={branchId} initial={data} onSaved={reload} />
          <aside className="space-y-5">
            <section className="space-y-3 rounded-2xl border border-slate-200 bg-white p-5">
              <h2 className="font-semibold">Emisor del negocio</h2>
              {issuer.error ? (
                <p role="alert" className="text-sm text-rose-700">{friendlyError(issuer.error)}</p>
              ) : issuer.data ? (
                <dl className="space-y-3 text-sm">
                  {[
                    ["Razón social", issuer.data.business_name],
                    ["NIT", issuer.data.nit],
                    ["Dígito de verificación", issuer.data.dv],
                    ["Responsable de IVA", issuer.data.iva_responsible == null ? null : issuer.data.iva_responsible ? "Sí" : "No"],
                  ].map(([label, value]) => (
                    <div key={label} className="flex justify-between gap-3">
                      <dt className="text-slate-500">{label}</dt>
                      <dd className="min-w-0 text-right font-medium wrap-anywhere">{value || "Pendiente"}</dd>
                    </div>
                  ))}
                </dl>
              ) : <p role="status">Consultando emisor…</p>}
              <p className="text-xs text-slate-500">Estos datos se comparten entre las sedes del negocio.</p>
              <Link href="/configuracion/negocio?tab=negocio" className="text-sm font-semibold text-indigo-700">Revisar datos del negocio →</Link>
            </section>
            <section className="rounded-2xl border border-slate-200 bg-white p-5">
              <h2 className="font-semibold">Antes de emitir</h2>
              <p className="mt-2 text-sm text-slate-600">Revisa la dirección y la numeración de la sede. Guardar estos datos no activa la emisión ni valida documentos.</p>
            </section>
          </aside>
          <div className="lg:col-span-2">
            <InvoicePreview key={branchId} branchId={branchId} />
            <RejectedDocuments branchId={branchId} />
          </div>
        </div>
      )}
    </div>
  );
}

function SettingsForm({ initial, onSaved }: { initial: FiscalSettings; onSaved: () => void }) {
  const [s, setS] = useState<FiscalSettings>(initial);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<{ ok: boolean; text: string } | null>(null);


  function set<K extends keyof FiscalSettings>(key: K, value: FiscalSettings[K]) {
    setS((prev) => ({ ...prev, [key]: value }));
    setMessage(null);
  }

  async function save(e: React.FormEvent) {
    e.preventDefault();
    // T-20 (UX-04): Rechazar explícitamente rango hasta <= 0 o siguiente número <= 0
    for (const [label, n] of [
      ["Resolución POS", s.pos],
      ["Notas crédito", s.credit_notes],
    ] as const) {
      if (!n || !n.prefix.trim()) continue;
      if (n.range_to !== null && n.range_to < 1) {
        setMessage({ ok: false, text: `${label}: "Rango hasta" debe ser mayor a 0.` });
        return;
      }
      if (n.next_number !== null && n.next_number < 1) {
        setMessage({ ok: false, text: `${label}: el número inicial debe ser mayor a 0.` });
        return;
      }
      if (n.next_number !== null && n.range_to !== null && n.next_number > n.range_to) {
        setMessage({ ok: false, text: `${label}: el número inicial no puede superar "Rango hasta".` });
        return;
      }
    }
    setSaving(true);
    setMessage(null);
    try {
      // El consecutivo solo se fija al crear la numeración; después lo lleva el backend.
      const clean = (n: FiscalNumbering | null, existing: FiscalNumbering | null) =>
        n && n.prefix.trim() ? { ...n, next_number: existing ? null : n.next_number } : null;
      const saved = await api.fiscal.saveSettings({
        ...s,
        provider: "NEXA", enabled: false,
        pos: clean(s.pos, initial.pos),
        credit_notes: clean(s.credit_notes, initial.credit_notes),
      });
      setS(saved);
      setMessage({ ok: true, text: "Guardado." });
      onSaved();
    } catch (err) {
      setMessage({ ok: false, text: friendlyError(err) });
    } finally {
      setSaving(false);
    }
  }

  return (
    <form onSubmit={save} className="space-y-5">
      <section className="space-y-4 rounded-2xl border border-slate-200 bg-white p-5">
        <h2 className="font-semibold">Facturación propia de NEXA</h2>
        <Warning>Emisión desactivada. Los documentos pendientes se conservan sin enviar.</Warning>
        <Field label="Dirección del punto de venta" hint="Sale en el documento. Si la dejas vacía se usa la de la sede.">
          <input
            className={input}
            value={s.pos_address ?? ""}
            onChange={(e) => set("pos_address", e.target.value || null)}
            maxLength={200}
          />
        </Field>
      </section>

      <NumberingCard
        title="Resolución del POS electrónico"
        hint="La que te autorizó la DIAN para el documento equivalente POS. Está en MUISCA, en Numeración de facturación."
        value={s.pos}
        existing={initial.pos}
        onChange={(n) => set("pos", n)}
        withResolution
      />
      <NumberingCard
        title="Notas crédito (devoluciones)"
        hint="Las notas crédito no necesitan resolución, solo un prefijo propio, por ejemplo NC."
        value={s.credit_notes}
        existing={initial.credit_notes}
        onChange={(n) => set("credit_notes", n)}
      />

      <div className="flex flex-wrap items-center gap-3">
        <button
          type="submit"
          disabled={saving}
          className="flex h-12 items-center gap-2 rounded-xl bg-indigo-600 px-6 text-sm font-semibold text-white disabled:opacity-50"
        >
          {saving ? <Loader2 className="size-4 animate-spin" aria-hidden /> : <Save className="size-4" aria-hidden />}
          Guardar
        </button>
        {message && (
          <p role="status" className={cn("text-sm", message.ok ? "text-emerald-700" : "text-rose-700")}>
            {message.text}
          </p>
        )}
      </div>
    </form>
  );
}

function NumberingCard({
  title,
  hint,
  value,
  existing,
  onChange,
  withResolution = false,
}: {
  title: string;
  hint: string;
  value: FiscalNumbering | null;
  existing: FiscalNumbering | null;
  onChange: (n: FiscalNumbering) => void;
  withResolution?: boolean;
}) {
  const n = value ?? EMPTY_NUMBERING;
  const put = (patch: Partial<FiscalNumbering>) => onChange({ ...n, ...patch });
  const num = (v: string) => { const trimmed = v.trim(); if (trimmed === "") return null; const parsed = Math.floor(Number(trimmed)); return Number.isFinite(parsed) ? parsed : null; };
  const left = existing?.next_number != null && existing.range_to != null ? existing.range_to - existing.next_number + 1 : null;
  // Se calcula una vez al montar: la tarjeta no necesita reloj en vivo.
  const [now] = useState(() => Date.now());
  const expiresSoon = existing?.valid_until != null && new Date(existing.valid_until).getTime() - now < 30 * 86400000;

  return (
    <section className="space-y-4 rounded-2xl border border-slate-200 bg-white p-5">
      <div>
        <h2 className="text-base font-semibold">{title}</h2>
        <p className="mt-1 text-xs text-slate-500">{hint}</p>
      </div>
      <div className="grid gap-3 sm:grid-cols-3">
        <Field label="Prefijo">
          <input
            className={cn(input, "uppercase")}
            value={n.prefix}
            onChange={(e) => put({ prefix: e.target.value.toUpperCase().replace(/[^A-Z0-9]/g, "").slice(0, 4) })}
            placeholder={withResolution ? "POS" : "NC"}
          />
        </Field>
        {withResolution && (
          <Field label="Número de resolución">
            <input
              className={input}
              inputMode="numeric"
              value={n.resolution_number ?? ""}
              onChange={(e) => put({ resolution_number: e.target.value.replace(/\D/g, "") || null })}
            />
          </Field>
        )}
        <Field label={existing ? "Siguiente número" : "Empieza en"}>
          <input
            className={input}
            inputMode="numeric"
            value={existing ? (existing.next_number ?? "") : (n.next_number ?? "")}
            disabled={existing != null}
            onChange={(e) => put({ next_number: num(e.target.value) })}
            placeholder="1"
          />
        </Field>
        {withResolution && (
          <>
            <Field label="Rango hasta">
              <input
                className={input}
                inputMode="numeric"
                value={n.range_to ?? ""}
                onChange={(e) => put({ range_to: num(e.target.value) })}
              />
            </Field>
            <Field label="Fecha de la resolución">
              <input
                type="date"
                className={input}
                value={n.resolution_date ?? ""}
                onChange={(e) => put({ resolution_date: e.target.value || null })}
              />
            </Field>
            <Field label="Vigente hasta">
              <input
                type="date"
                className={input}
                value={n.valid_until ?? ""}
                onChange={(e) => put({ valid_until: e.target.value || null })}
              />
            </Field>
          </>
        )}
      </div>
      {withResolution && (left != null && left < 200 ? (
        <Warning>Quedan {Math.max(left, 0)} números en el rango. Pide una resolución nueva en MUISCA.</Warning>
      ) : expiresSoon ? (
        <Warning>La resolución vence pronto. Pide una nueva en MUISCA antes de que se acabe.</Warning>
      ) : null)}
    </section>
  );
}

function InvoicePreview({ branchId }: { branchId: string }) {
  const [count, setCount] = useState(2);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const [result, setResult] = useState<Awaited<ReturnType<typeof api.fiscal.preview>>>();
  function clear() {
    setResult(undefined);
    setFailure("");
  }
  async function generate(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    clear();
    const form = new FormData(event.currentTarget);
    const lines: Array<{ description: string; quantity: number; unit_cents: number; rate: number }> = [];
    for (let i = 0; i < count; i++) {
      const rawPrice = String(form.get("price" + i) ?? "").trim().replace(",", ".");
      if (!/^\d{1,11}(\.\d{1,2})?$/.test(rawPrice)) {
        setFailure(`Producto ${i + 1}: el precio debe tener máximo 2 decimales (ejemplo: 10000.00).`);
        return;
      }
      const [pesos, fraction = ""] = rawPrice.split(".");
      const unitCents = Number(pesos) * 100 + Number(fraction.padEnd(2, "0"));
      if (!Number.isSafeInteger(unitCents) || unitCents < 1) {
        setFailure(`Producto ${i + 1}: el precio sin IVA debe ser mayor a 0.`);
        return;
      }
      lines.push({
        description: String(form.get("name" + i) ?? "").trim(),
        quantity: Number(form.get("qty" + i)),
        unit_cents: unitCents,
        rate: Number(form.get("rate" + i)),
      });
    }
    setBusy(true);
    try {
      setResult(await api.fiscal.preview(branchId, lines));
    } catch (err) {
      setFailure(friendlyError(err));
    } finally {
      setBusy(false);
    }
  }
  return (
    <section className="mb-6 min-w-0 rounded-2xl border border-slate-200 bg-white p-5">
      <h2 className="font-semibold">Probar una factura electrónica</h2>
      <p className="mt-1 text-sm text-slate-600">Borrador sin validez fiscal. Usa datos de prueba. No registra ventas, reserva números ni envía documentos a la DIAN.</p>
      <p className="mt-1 text-xs text-slate-500">Requiere un emisor responsable de IVA con razón social, NIT y dígito de verificación.</p>
      <form onSubmit={generate} onChange={clear}>
        <fieldset disabled={busy} className="mt-4 space-y-3">
          {Array.from({ length: count }, (_, i) => (
            <fieldset key={i} className="grid grid-cols-2 gap-2 text-sm md:grid-cols-[2fr_1fr_1fr_1fr]">
              <legend className="sr-only">Producto {i + 1}</legend>
              <label>Producto<input className={input} name={"name"+i} maxLength={150} required /></label>
              <label>Unidades<input className={input} name={"qty"+i} type="number" defaultValue={1} min={1} max={10000} required /></label>
              <label>Precio sin IVA (COP)<input className={input} name={"price"+i} inputMode="decimal" pattern="[0-9]{1,11}([.,][0-9]{1,2})?" placeholder="10000,00" required /></label>
              <label>IVA<select className={input} name={"rate"+i}><option value="19">19 %</option><option value="5">5 %</option><option value="0">0 %</option></select></label>
            </fieldset>
          ))}
          <div className="flex flex-wrap items-center gap-4 text-sm font-semibold">
            {count < 100 && <button type="button" className="min-h-[44px] px-2 text-indigo-700" onClick={() => { clear(); setCount(count + 1); }}>+ Agregar producto</button>}
            {count > 1 && <button type="button" className="min-h-[44px] px-2" onClick={() => { clear(); setCount(count - 1); }}>Quitar último</button>}
            <button type="submit" className="rounded-xl bg-indigo-600 px-4 py-3 text-white">{busy ? "Calculando…" : "Generar borrador"}</button>
          </div>
        </fieldset>
      </form>
      {failure && <p role="alert" className="mt-3 text-sm text-rose-700">{failure}</p>}
      {result && <div role="status" className="mt-4 rounded-xl bg-indigo-50 p-4">
        <p className="text-sm">Base $ {result.base} · IVA $ {result.iva} · <strong>Total COP $ {result.total}</strong></p>
        <details className="mt-2"><summary className="cursor-pointer text-sm font-medium">Ver XML sin firma</summary>
          <pre className="mt-2 max-h-72 overflow-auto text-xs whitespace-pre-wrap break-all">{result.xml}</pre>
        </details>
      </div>}
    </section>
  );
}

function RejectedDocuments({ branchId }: { branchId: string }) {
  const { data, loading, error, reload } = useApi(
    () => api.fiscal.documents(branchId, "RECHAZADO"),
    `fiscal-docs:${branchId}`,
  );
  return (
    <section className="space-y-3 rounded-2xl border border-slate-200 bg-white p-5">
      <div className="flex items-center justify-between gap-4">
        <h2 className="text-base font-semibold">Rechazados por la DIAN</h2>
        <button
          type="button"
          onClick={() => void reload()}
          className="flex h-9 items-center gap-1.5 rounded-full border border-slate-200 px-3 text-xs font-semibold text-slate-700"
        >
          <RotateCw className="size-3.5" aria-hidden /> Actualizar
        </button>
      </div>
      {loading && !data ? (
        <Loader2 className="size-5 animate-spin text-slate-400" aria-hidden />
      ) : error ? (
        <p className="text-sm text-rose-600">{friendlyError(error)}</p>
      ) : !data || data.length === 0 ? (
        <p className="text-sm text-slate-500">Sin documentos rechazados en esta sede.</p>
      ) : (
        <ul className="divide-y divide-slate-100">
          {data.map((d) => (
            <li key={d.id} className="flex flex-wrap items-start justify-between gap-3 py-3">
              <div className="min-w-0 flex-1">
                <p className="text-sm font-semibold">
                  {d.doc_type === "NOTA_CREDITO" || d.doc_type === "DEVOLUCION" ? "Nota crédito" : d.doc_type === "FEV_01" ? "Factura electrónica" : "POS"} {d.prefix}-{d.number}{" "}
                  <span className="font-normal text-slate-500">
                    · {FISCAL_LABELS[d.status] ?? d.status} · {d.attempts} intentos ·{" "}
                    {new Date(d.created_at).toLocaleString("es-CO", { hour12: false })}
                  </span>
                </p>
                {d.last_error && <p className="mt-1 text-sm break-words text-rose-700">{d.last_error}</p>}
              </div>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Field({ label, hint, children }: { label: string; hint?: string; children: React.ReactNode }) {
  return (
    <label className="block space-y-1">
      <span className="block text-sm font-medium text-slate-700">{label}</span>
      {children}
      {hint && <span className="block text-xs text-slate-500">{hint}</span>}
    </label>
  );
}

function Warning({ children }: { children: React.ReactNode }) {
  return (
    <p className="flex items-start gap-2 rounded-xl bg-amber-50 p-3 text-sm text-amber-800">
      <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden />
      {children}
    </p>
  );
}
