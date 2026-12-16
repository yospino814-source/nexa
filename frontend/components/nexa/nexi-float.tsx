"use client";

import { useEffect, useRef, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import { Maximize2, MessageSquarePlus, RotateCcw, Send, X } from "lucide-react";

import { Nexi } from "@/components/nexa/nexi";
import { NexiMessageContent } from "@/components/nexi/nexi-message-content";
import { ApiError } from "@/lib/api";
import { nexiApi, type NexiConversation, type NexiMessage } from "@/lib/api/nexi";
import { useSession } from "@/lib/stores/session";

type Destino = { label: string; href: string; palabras: string[] };

const DESTINOS: Destino[] = [
  { label: "Punto de venta", href: "/pos", palabras: ["vender", "venta", "cobrar", "pos", "punto de venta"] },
  { label: "Caja", href: "/caja", palabras: ["caja", "arqueo", "turno", "cerrar caja", "abrir caja"] },
  { label: "Inventario", href: "/inventario", palabras: ["inventario", "producto", "stock", "existencias"] },
  { label: "Compras", href: "/compras", palabras: ["compra", "proveedor", "recepcion"] },
  { label: "Domicilios", href: "/domicilios", palabras: ["domicilio", "despacho", "repartidor"] },
  { label: "Mesas del salón", href: "/salon", palabras: ["mesa", "mesas", "salon", "zona"] },
  { label: "Reportes", href: "/ventas", palabras: ["reporte", "informe"] },
];

const SUGERENCIAS = [
  "¿Cuánto vendí hoy?",
  "¿Qué productos tienen stock bajo?",
  "¿Cuáles fueron los más vendidos?",
  "¿Cómo van las ventas por medio de pago?",
];

function normalizar(s: string) {
  return s.toLowerCase().normalize("NFD").replace(/[\u0300-\u036f]/g, "");
}

const VERBOS_IR = ["llevame", "llevarme", "lléveme", "lleveme", "abrime", "abrir", "ir a", "mostrame la pantalla", "muestreme la pantalla"];

function destinoPedido(pregunta: string): Destino | undefined {
  const q = normalizar(pregunta);
  if (!VERBOS_IR.some((v) => q.includes(v))) return undefined;
  return DESTINOS.find((d) => d.palabras.some((p) => q.includes(normalizar(p))));
}

/**
 * NEXI flotante persistente: conserva conversación e historial en servidor
 * entre páginas y recargas, con selector de conversaciones y reintento.
 */
const nextIdempotencyKey = (prefix: string) =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? `${prefix}-${crypto.randomUUID()}`
    : `${prefix}-${Math.random().toString(36).slice(2)}`;

export function NexiFloat() {
  const router = useRouter();
  const pathname = usePathname();
  const { branchId, can } = useSession();

  const [open, setOpen] = useState(false);
  const [conversations, setConversations] = useState<NexiConversation[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [messages, setMessages] = useState<NexiMessage[]>([]);
  const [text, setText] = useState("");
  const [thinking, setThinking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastFailedText, setLastFailedText] = useState<string | null>(null);
  const [navHint, setNavHint] = useState<Destino | null>(null);
  const endRef = useRef<HTMLDivElement>(null);
  const trigger = useRef<HTMLButtonElement>(null);

  function closeChat() {
    setOpen(false);
    requestAnimationFrame(() => trigger.current?.focus({ preventScroll: true }));
  }

  const canUseNexi = can("nexi:use") || can("reports:read");
  const storageKey = branchId ? `nexa.nexi.conv.${branchId}` : "nexa.nexi.conv.global";

  useEffect(() => {
    if (!open || !canUseNexi) return;
    let cancelled = false;
    nexiApi
      .listConversations(branchId)
      .then(async (list) => {
        if (cancelled) return;
        setConversations(list);
        const saved = typeof window !== "undefined" ? localStorage.getItem(storageKey) : null;
        const target = list.find((c) => c.id === saved)?.id ?? list[0]?.id ?? null;
        setActiveId(target);
        if (target) {
          const msgs = await nexiApi.listMessages(target, 60);
          if (!cancelled) setMessages(msgs);
        } else {
          setMessages([]);
        }
      })
      .catch(() => {
        // Silencioso al cargar en segundo plano
      });
    return () => {
      cancelled = true;
    };
  }, [open, branchId, canUseNexi, storageKey]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [messages, thinking, open]);

  if (!canUseNexi || pathname === "/nexi" || pathname === "/pos") {
    return null;
  }

  async function selectConversation(id: string) {
    setActiveId(id);
    if (typeof window !== "undefined") localStorage.setItem(storageKey, id);
    setError(null);
    try {
      const msgs = await nexiApi.listMessages(id, 60);
      setMessages(msgs);
    } catch {
      setError("No se pudo cargar el historial de esa conversación.");
    }
  }

  async function startNewConversation() {
    setError(null);
    setMessages([]);
    setActiveId(null);
    if (typeof window !== "undefined") localStorage.removeItem(storageKey);
  }

  async function send(promptText: string) {
    const clean = promptText.trim();
    if (!clean || thinking) return;

    setError(null);
    setLastFailedText(null);
    setNavHint(destinoPedido(clean) ?? null);
    setText("");
    setThinking(true);

    try {
      let convId = activeId;
      if (!convId) {
        const created = await nexiApi.createConversation({
          branch_id: branchId,
          channel: "POS",
        });
        convId = created.id;
        setActiveId(convId);
        setConversations((prev) => [created, ...prev]);
        if (typeof window !== "undefined") localStorage.setItem(storageKey, convId);
      }

      const idem = nextIdempotencyKey(convId);
      const res = await nexiApi.sendMessage(convId, {
        content: clean,
        branch_id: branchId,
        idempotency_key: idem,
      });
      setMessages((prev) => [...prev, res.user_message, res.assistant_message]);
    } catch (e) {
      setLastFailedText(clean);
      if (e instanceof ApiError && e.status === 503) {
        setError(e.message);
      } else {
        setError(e instanceof Error ? e.message : "No fue posible consultar ahora. Intente de nuevo.");
      }
    } finally {
      setThinking(false);
    }
  }

  return (
    <>
      {!open && (
        <button
          type="button"
          onClick={() => setOpen(true)}
          ref={trigger}
          aria-label="Abrir asistente NEXI"
          title="Asistente NEXI"
          className="navparent"
        >
          <Nexi size={26} simple />
          <span>Asistente NEXI</span>
        </button>
      )}

      {open && (
        <aside
          aria-label="Asistente NEXI"
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation();
              closeChat();
            }
          }}
          className="nexi-docked flex h-full min-w-0 flex-col overflow-hidden bg-white text-sm text-slate-900"
        >
          {/* Encabezado */}
          <div className="flex items-center justify-between gap-2 border-b border-slate-100 bg-slate-900 px-3.5 py-2.5 text-white">
            <div className="flex items-center gap-2.5 min-w-0">
              <Nexi expr={thinking ? "think" : "happy"} size={32} />
              <div className="min-w-0">
                <p className="text-xs font-bold leading-tight">NEXI Assistant</p>
                <p className="truncate text-[11px] text-slate-300">
                  {thinking ? "Consultando datos reales…" : "Solo lectura · Datos en vivo"}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-1">
              <button
                type="button"
                title="Nueva conversación"
                onClick={() => void startNewConversation()}
                className="grid size-7 place-items-center rounded-lg text-slate-300 hover:bg-white/10 hover:text-white"
              >
                <MessageSquarePlus className="size-4" />
              </button>
              <Link
                href="/nexi"
                onClick={() => setOpen(false)}
                title="Abrir vista completa"
                className="grid size-7 place-items-center rounded-lg text-slate-300 hover:bg-white/10 hover:text-white"
              >
                <Maximize2 className="size-3.5" />
              </Link>
              <button
                type="button"
                aria-label="Cerrar NEXI"
                onClick={closeChat}
                autoFocus
                className="grid size-7 place-items-center rounded-lg text-slate-300 hover:bg-white/10 hover:text-white"
              >
                <X className="size-4" />
              </button>
            </div>
          </div>

          {/* Selector rápido de conversaciones */}
          {conversations.length > 0 && (
            <div className="border-b border-slate-100 bg-slate-50 px-3 py-1.5">
              <select
                aria-label="Conversación activa"
                value={activeId ?? ""}
                onChange={(e) => {
                  if (e.target.value) void selectConversation(e.target.value);
                  else void startNewConversation();
                }}
                className="h-7 w-full rounded-md border border-slate-200 bg-white px-2 text-xs text-slate-700"
              >
                <option value="">+ Nueva consulta…</option>
                {conversations.map((c) => (
                  <option key={c.id} value={c.id}>
                    {c.title}
                  </option>
                ))}
              </select>
            </div>
          )}

          {/* Mensajes */}
          <div className="flex-1 space-y-3 overflow-y-auto bg-[#F8FAFC] p-3.5 text-sm">
            {messages.length === 0 && !thinking && (
              <div className="space-y-3">
                <div className="rounded-2xl rounded-tl-sm border border-slate-200/80 bg-white p-3 text-xs text-slate-700 shadow-2xs">
                  Hola. Soy <strong>NEXI</strong>. Consulto en vivo sus ventas, inventario,
                  rotación y compras sin modificar nada. ¿Qué desea revisar?
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {SUGERENCIAS.map((s) => (
                    <button
                      key={s}
                      type="button"
                      onClick={() => void send(s)}
                      className="rounded-full border border-indigo-200 bg-indigo-50/70 px-2.5 py-1 text-[11px] font-medium text-indigo-800 transition hover:bg-indigo-100"
                    >
                      {s}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {messages.map((m) => (
              <div
                key={m.id}
                className={`flex flex-col ${m.role === "user" ? "items-end" : "items-start"}`}
              >
                <div
                  className={`max-w-[85%] rounded-2xl px-3 py-2 text-xs leading-relaxed ${
                    m.role === "user"
                      ? "whitespace-pre-wrap rounded-br-sm bg-indigo-600 text-white"
                      : "rounded-bl-sm border border-slate-200/80 bg-white text-slate-800 shadow-2xs"
                  }`}
                >
                  {m.role === "assistant" ? (
                    <NexiMessageContent content={m.content} />
                  ) : (
                    m.content
                  )}
                </div>
                {m.role === "assistant" && m.provider && (
                  <span className="mt-0.5 px-1 text-[10px] text-slate-400">
                    {m.provider}
                  </span>
                )}
              </div>
            ))}

            {thinking && (
              <div className="inline-flex items-center gap-2 rounded-2xl border border-slate-200 bg-white px-3 py-2 text-xs text-slate-500">
                <span className="size-2 animate-pulse rounded-full bg-indigo-500" />
                Consultando herramientas de NEXA…
              </div>
            )}

            {navHint && !thinking && (
              <button
                type="button"
                onClick={() => {
                  setOpen(false);
                  router.push(navHint.href);
                }}
                className="inline-flex items-center gap-1.5 rounded-xl bg-indigo-50 px-3 py-1.5 text-xs font-semibold text-indigo-700 hover:bg-indigo-100"
              >
                Ir a {navHint.label} →
              </button>
            )}

            {error && (
              <div className="space-y-1.5 rounded-xl border border-rose-200 bg-rose-50 p-2.5 text-xs text-rose-700">
                <p>{error}</p>
                {lastFailedText && (
                  <button
                    type="button"
                    onClick={() => void send(lastFailedText)}
                    className="inline-flex items-center gap-1 font-semibold text-rose-800 underline"
                  >
                    <RotateCcw className="size-3" />
                    Reintentar
                  </button>
                )}
              </div>
            )}
            <div ref={endRef} />
          </div>

          {/* Entrada */}
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void send(text);
            }}
            className="flex items-center gap-2 border-t border-slate-200 bg-white p-2.5"
          >
            <input
              value={text}
              onChange={(e) => setText(e.target.value)}
              placeholder="Pregúntele a NEXI sobre su negocio…"
              maxLength={2000}
              disabled={thinking}
              className="h-9 min-w-0 flex-1 rounded-xl border border-slate-200 bg-slate-50 px-3 text-xs text-slate-900 outline-none focus:border-indigo-500 focus:bg-white"
            />
            <button
              type="submit"
              disabled={!text.trim() || thinking}
              aria-label="Enviar consulta"
              className="grid size-9 place-items-center rounded-xl bg-indigo-600 text-white transition hover:bg-indigo-700 disabled:opacity-40"
            >
              <Send className="size-4" />
            </button>
          </form>
        </aside>
      )}
    </>
  );
}
