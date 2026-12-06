"use client";

import { useEffect, useRef, useState } from "react";
import { usePathname, useRouter } from "next/navigation";

import { Nexi, type NexiExpression } from "@/components/nexa/nexi";
import { api, ApiError, type AssistantMessage } from "@/lib/api";
import { useSession } from "@/lib/stores/session";

type Destino = { label: string; href: string; palabras: string[] };

/** Pantallas a las que Nexi sabe llevarte. Las rutas protegidas las vigila el RouteGuard. */
const DESTINOS: Destino[] = [
  { label: "Vender", href: "/pos", palabras: ["vender", "venta", "cobrar", "pos", "punto de venta", "carrito"] },
  { label: "Caja", href: "/caja", palabras: ["caja", "arqueo", "turno", "cerrar caja", "abrir caja"] },
  { label: "Inventario", href: "/inventario", palabras: ["inventario", "producto", "stock", "existencias", "precio"] },
  { label: "Compras", href: "/compras", palabras: ["compra", "proveedor", "recepcion", "recepción", "factura de compra"] },
  { label: "Pedidos de WhatsApp", href: "/pedidos", palabras: ["pedido", "whatsapp", "domicilio", "domiciliario", "recogida"] },
  { label: "Mesas del salón", href: "/salon", palabras: ["mesa", "mesas", "salon", "salón", "zona"] },
  { label: "Cuentas abiertas", href: "/cuentas", palabras: ["cuenta abierta", "cuentas", "comanda"] },
  { label: "Cartera (fiado)", href: "/cartera", palabras: ["fiado", "cartera", "deuda", "debe", "cobrar fiado"] },
  { label: "Clientes", href: "/clientes", palabras: ["cliente", "clientes"] },
  { label: "Reportes", href: "/ventas", palabras: ["reporte", "ventas del dia", "cuanto vendi", "cuánto vendí", "informe"] },
  { label: "Indicadores del negocio", href: "/ventas/indicadores", palabras: ["indicador", "margen", "utilidad", "ganancia", "ticket"] },
  { label: "Gastos", href: "/gastos", palabras: ["gasto", "gastos"] },
  { label: "Empleados y permisos", href: "/configuracion/usuarios", palabras: ["empleado", "usuario", "permiso", "cajero"] },
  { label: "Facturación electrónica", href: "/configuracion/facturacion", palabras: ["dian", "factura electronica", "factura electrónica", "facturacion", "facturación"] },
  { label: "Promociones", href: "/marketing/promociones", palabras: ["promocion", "promoción", "descuento", "oferta"] },
  { label: "Mi negocio", href: "/configuracion/negocio", palabras: ["mi negocio", "configuracion", "configuración", "datos del negocio"] },
];

const SUGERENCIAS = ["¿Cuánto vendí hoy?", "¿Qué se está acabando?", "¿Cuál es lo más vendido?", "¿Quién me debe?"];

type Mensaje = { de: "yo" | "nexi"; texto: string; destino?: Destino };

function normalizar(s: string) {
  return s.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}

const VERBOS_IR = ["llevame", "llevarme", "abrime", "abrir", "ir a", "andar a", "mostrame la pantalla", "quiero ir"];

/** Si pide ir a una pantalla («llevame a caja»), devuelve el destino para mostrar el botón. */
function destinoPedido(pregunta: string): Destino | undefined {
  const q = normalizar(pregunta);
  if (!VERBOS_IR.some((v) => q.includes(v))) return undefined;
  let mejor: { d: Destino; puntos: number } | null = null;
  for (const d of DESTINOS) {
    let puntos = 0;
    for (const p of d.palabras) if (q.includes(normalizar(p))) puntos += p.length;
    if (puntos > 0 && (!mejor || puntos > mejor.puntos)) mejor = { d, puntos };
  }
  return mejor?.d;
}

/**
 * Nexi flotante: un botón fijo en la esquina que abre un chat en cualquier
 * pantalla. Las preguntas las responde la IA del servidor con los datos reales
 * del negocio (solo lectura: no crea, cambia ni cobra nada). Si pedís ir a una
 * pantalla, además muestra el botón para llevarte.
 */
export function NexiFloat() {
  const router = useRouter();
  const pathname = usePathname();
  const { branchId } = useSession();
  const [open, setOpen] = useState(false);
  const [pensando, setPensando] = useState(false);
  const [text, setText] = useState("");
  const [mensajes, setMensajes] = useState<Mensaje[]>([
    { de: "nexi", texto: "¡Hola! Soy Nexi. Preguntame por tus ventas, tu inventario o tu fiado, y te respondo con los datos de tu negocio." },
  ]);
  const fin = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    fin.current?.scrollIntoView({ block: "end" });
  }, [mensajes, open]);

  useEffect(() => {
    if (open) input.current?.focus();
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open]);

  async function enviar(pregunta: string) {
    const t = pregunta.trim();
    if (!t || pensando) return;
    const destino = destinoPedido(t);
    const historial = [...mensajes, { de: "yo" as const, texto: t }];
    setMensajes(historial);
    setText("");
    setPensando(true);
    const paraApi: AssistantMessage[] = historial
      .slice(-12)
      .map((m) => ({ role: m.de === "yo" ? ("user" as const) : ("assistant" as const), content: m.texto }));
    while (paraApi.length > 0 && paraApi[0].role !== "user") paraApi.shift();
    let respuesta: string;
    try {
      respuesta = await api.assistant.chat(paraApi, branchId);
    } catch (e) {
      respuesta =
        e instanceof ApiError && e.status === 503
          ? "Todavía no estoy activada en este servidor. Pedile a quien administra Nexa que la active."
          : "No pude consultar ahora. Probá de nuevo en un momento.";
    }
    setMensajes((m) => [...m, { de: "nexi", texto: respuesta, destino }]);
    setPensando(false);
  }

  function ir(d: Destino) {
    setOpen(false);
    if (pathname !== d.href) router.push(d.href);
  }

  const expresion: NexiExpression = pensando ? "think" : open ? "wink" : "idle";

  return (
    <div className="fixed right-4 bottom-4 z-50 flex flex-col items-end gap-3 print:hidden">
      {open && (
        <section
          role="dialog"
          aria-label="Chat con Nexi"
          className="flex h-[min(520px,calc(100dvh-7rem))] w-[min(360px,calc(100vw-2rem))] flex-col overflow-hidden rounded-2xl bg-white shadow-2xl ring-1 ring-slate-900/10"
        >
          <header className="flex items-center gap-3 bg-[#1A1D24] px-4 py-3 text-white">
            <Nexi expr={pensando ? "think" : "happy"} size={36} label="" />
            <div className="min-w-0 flex-1">
              <p className="text-sm font-semibold">Nexi</p>
              <p className="text-xs text-[#A9AFBB]">Tu asistente de Nexa</p>
            </div>
            <button
              type="button"
              onClick={() => setOpen(false)}
              aria-label="Cerrar el chat"
              className="grid h-8 w-8 place-items-center rounded-lg text-lg text-[#A9AFBB] hover:bg-white/10"
            >
              ×
            </button>
          </header>
          <div className="flex-1 space-y-2.5 overflow-y-auto bg-slate-50 px-3 py-3" aria-live="polite">
            {mensajes.map((m, i) => (
              <div key={i} className={m.de === "yo" ? "flex justify-end" : "flex justify-start"}>
                <div
                  className={`max-w-[85%] whitespace-pre-line rounded-2xl px-3 py-2 text-sm leading-snug ${
                    m.de === "yo" ? "bg-indigo-600 text-white" : "bg-white text-slate-800 shadow-sm ring-1 ring-slate-200"
                  }`}
                >
                  {m.texto}
                  {m.destino && (
                    <button
                      type="button"
                      onClick={() => ir(m.destino!)}
                      className="mt-2 block min-h-9 w-full rounded-lg bg-indigo-600 px-3 text-sm font-semibold text-white hover:bg-indigo-700"
                    >
                      Ir a {m.destino.label}
                    </button>
                  )}
                </div>
              </div>
            ))}
            {pensando && (
              <div className="flex items-center gap-2 px-1 text-xs text-slate-500" role="status">
                <Nexi expr="think" size={22} label="" />
                Nexi está consultando…
              </div>
            )}
            {mensajes.length <= 1 && (
              <div className="flex flex-wrap gap-2 pt-1">
                {SUGERENCIAS.map((s) => (
                  <button
                    key={s}
                    type="button"
                    onClick={() => enviar(s)}
                    className="rounded-full border border-indigo-200 bg-white px-3 py-1.5 text-xs font-semibold text-indigo-700 hover:bg-indigo-50"
                  >
                    {s}
                  </button>
                ))}
              </div>
            )}
            <div ref={fin} />
          </div>
          <form
            className="flex items-center gap-2 border-t border-slate-200 bg-white p-2.5"
            onSubmit={(e) => {
              e.preventDefault();
              enviar(text);
            }}
          >
            <label className="min-w-0 flex-1">
              <span className="sr-only">Escribile a Nexi</span>
              <input
                ref={input}
                value={text}
                onChange={(e) => setText(e.target.value)}
                maxLength={200}
                placeholder="Preguntale o pedile algo…"
                className="min-h-10 w-full rounded-xl border border-slate-200 px-3 text-sm text-slate-900 focus:border-indigo-500 focus:outline-none"
              />
            </label>
            <button
              type="submit"
              disabled={!text.trim() || pensando}
              className="min-h-10 rounded-xl bg-indigo-600 px-4 text-sm font-semibold text-white disabled:opacity-50"
            >
              Enviar
            </button>
          </form>
        </section>
      )}
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        aria-label={open ? "Cerrar el chat con Nexi" : "Hablar con Nexi"}
        aria-expanded={open}
        className="group grid h-16 w-16 place-items-center rounded-full bg-white shadow-xl ring-1 ring-slate-900/10 transition-transform hover:-translate-y-0.5"
      >
        <span className="transition-transform duration-200 group-hover:-rotate-6">
          <Nexi expr={expresion} size={46} animated label="" />
        </span>
      </button>
    </div>
  );
}
