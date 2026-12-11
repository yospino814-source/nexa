"use client";

import { useCallback, useEffect, useRef, useState } from "react";
import {
  Archive,
  MessageSquarePlus,
  Phone,
  RotateCcw,
  Send,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";

import { ExecTopbar } from "@/components/nexa/exec-topbar";
import { Nexi } from "@/components/nexa/nexi";
import { NexiMessageContent } from "@/components/nexi/nexi-message-content";
import { ApiError } from "@/lib/api";
import {
  nexiApi,
  type NexiConversation,
  type NexiMessage,
  type NexiUsageStats,
  type NexiWhatsappIdentity,
} from "@/lib/api/nexi";
import { useCurrentBranch } from "@/lib/stores/session";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

const QUICK_PROMPTS = [
  "Dé un resumen ejecutivo de las ventas de hoy y qué productos tienen existencias bajas.",
  "Compare las ventas por categoría de los últimos 7 días.",
  "¿Cuáles son los 10 productos con mejor rotación este mes?",
  "Muestre las ventas por medio de pago y por cajero de hoy.",
  "¿Cuánto se ha comprado a cada proveedor este mes?",
];

const nextIdempotencyKey = (prefix: string) =>
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? `${prefix}-${crypto.randomUUID()}`
    : `${prefix}-${Math.random().toString(36).slice(2)}`;

export function NexiWebScreen() {
  const branch = useCurrentBranch();
  const [conversations, setConversations] = useState<NexiConversation[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [messages, setMessages] = useState<NexiMessage[]>([]);
  const [usage, setUsage] = useState<NexiUsageStats | null>(null);
  const [waLinks, setWaLinks] = useState<NexiWhatsappIdentity[]>([]);
  const [waModalOpen, setWaModalOpen] = useState(false);
  const [waPhoneInput, setWaPhoneInput] = useState("");

  const [text, setText] = useState("");
  const [thinking, setThinking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [retryPrompt, setRetryPrompt] = useState<string | null>(null);
  const [reloadKey, setReloadKey] = useState(0);
  const endRef = useRef<HTMLDivElement>(null);

  const storageKey = `nexa.nexi.conv.${branch.id}`;

  const triggerReload = useCallback(() => {
    setReloadKey((k) => k + 1);
  }, []);

  useEffect(() => {
    let cancelled = false;
    Promise.all([
      nexiApi.listConversations(branch.id),
      nexiApi.getUsage().catch(() => null),
      nexiApi.listWhatsappLinks().catch(() => []),
    ])
      .then(async ([list, u, links]) => {
        if (cancelled) return;
        setConversations(list);
        setUsage(u);
        setWaLinks(links);
        const saved = typeof window !== "undefined" ? localStorage.getItem(storageKey) : null;
        const target = list.find((c) => c.id === saved)?.id ?? list[0]?.id ?? null;
        setActiveId(target);
        if (target) {
          const msgs = await nexiApi.listMessages(target, 100);
          if (!cancelled) setMessages(msgs);
        } else {
          setMessages([]);
        }
      })
      .catch((e) => {
        if (!cancelled) setError(e instanceof Error ? e.message : "No se pudo cargar NEXI");
      });
    return () => {
      cancelled = true;
    };
  }, [branch.id, reloadKey, storageKey]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [messages, thinking]);

  async function selectConv(id: string) {
    setActiveId(id);
    if (typeof window !== "undefined") localStorage.setItem(storageKey, id);
    setError(null);
    try {
      const msgs = await nexiApi.listMessages(id, 100);
      setMessages(msgs);
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudieron cargar los mensajes");
    }
  }

  function startNew() {
    setActiveId(null);
    setMessages([]);
    setError(null);
    if (typeof window !== "undefined") localStorage.removeItem(storageKey);
  }

  async function handleArchive(id: string) {
    try {
      await nexiApi.archiveConversation(id);
      if (activeId === id) startNew();
      triggerReload();
    } catch (e) {
      setError(e instanceof Error ? e.message : "No se pudo archivar la conversación");
    }
  }

  async function send(promptText: string) {
    const clean = promptText.trim();
    if (!clean || thinking) return;

    setError(null);
    setRetryPrompt(null);
    setText("");
    setThinking(true);

    try {
      let convId = activeId;
      if (!convId) {
        const created = await nexiApi.createConversation({
          branch_id: branch.id,
          channel: "WEB",
        });
        convId = created.id;
        setActiveId(convId);
        setConversations((prev) => [created, ...prev]);
        if (typeof window !== "undefined") localStorage.setItem(storageKey, convId);
      }

      const res = await nexiApi.sendMessage(convId, {
        content: clean,
        branch_id: branch.id,
        idempotency_key: nextIdempotencyKey(convId),
      });
      setMessages((prev) => [...prev, res.user_message, res.assistant_message]);
      // Refrescar lista de títulos y métricas de uso
      const [list, u] = await Promise.all([
        nexiApi.listConversations(branch.id),
        nexiApi.getUsage().catch(() => null),
      ]);
      setConversations(list);
      if (u) setUsage(u);
    } catch (e) {
      setRetryPrompt(clean);
      if (e instanceof ApiError && e.status === 503) {
        setError(
          "NEXI requiere configurar al menos un proveedor en el backend (GEMINI_API_KEY, GROQ_API_KEY u OPENROUTER_API_KEY).",
        );
      } else {
        setError(e instanceof Error ? e.message : "No se pudo completar la consulta.");
      }
    } finally {
      setThinking(false);
    }
  }

  async function handleLinkWhatsapp(e: React.FormEvent) {
    e.preventDefault();
    if (!waPhoneInput.trim()) return;
    setError(null);
    try {
      const created = await nexiApi.linkWhatsappPhone(waPhoneInput.trim());
      setWaLinks((prev) => [created, ...prev]);
      setWaPhoneInput("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo vincular el número");
    }
  }

  async function handleRevokeWhatsapp(id: string) {
    try {
      await nexiApi.revokeWhatsappLink(id);
      setWaLinks((prev) => prev.filter((item) => item.id !== id));
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo desvincular el número");
    }
  }

  const activeConv = conversations.find((c) => c.id === activeId) ?? null;

  return (
    <div className="flex h-screen flex-col bg-[#F5F7FB] text-slate-900">
      <ExecTopbar />

      <div className="flex min-h-0 flex-1">
        {/* Columna izquierda: historial de conversaciones, WhatsApp admin y uso */}
        <aside className="hidden w-76 shrink-0 flex-col border-r border-slate-200/80 bg-white md:flex">
          <div className="flex items-center justify-between border-b border-slate-100 p-4">
            <div className="flex items-center gap-2">
              <Nexi expr="happy" size={30} />
              <div>
                <h2 className="text-sm font-bold text-slate-900">NEXI 1.0</h2>
                <p className="text-[11px] text-slate-500">Sede {branch.name}</p>
              </div>
            </div>
            <Button size="sm" variant="outline" onClick={startNew}>
              <MessageSquarePlus className="mr-1.5 size-3.5" />
              Nueva
            </Button>
          </div>

          <div className="flex-1 space-y-1 overflow-y-auto p-2.5">
            {conversations.length === 0 ? (
              <p className="px-2 py-8 text-center text-xs text-slate-400">
                Sus conversaciones persistentes aparecerán aquí.
              </p>
            ) : (
              conversations.map((c) => {
                const on = c.id === activeId;
                return (
                  <div
                    key={c.id}
                    className={`group flex items-center justify-between rounded-xl px-3 py-2 text-xs transition ${
                      on
                        ? "bg-indigo-50 text-indigo-900 font-semibold"
                        : "text-slate-700 hover:bg-slate-50"
                    }`}
                  >
                    <button
                      type="button"
                      onClick={() => void selectConv(c.id)}
                      className="min-w-0 flex-1 text-left"
                    >
                      <p className="truncate">{c.title}</p>
                      <span className="text-[10px] font-normal text-slate-400">
                        {c.channel} · {new Date(c.last_message_at).toLocaleDateString("es-CO")}
                      </span>
                    </button>
                    <button
                      type="button"
                      title="Archivar conversación"
                      onClick={() => void handleArchive(c.id)}
                      className="ml-1 hidden rounded p-1 text-slate-400 hover:bg-white hover:text-rose-600 group-hover:block"
                    >
                      <Archive className="size-3.5" />
                    </button>
                  </div>
                );
              })
            )}
          </div>

          {/* Pie de barra: WhatsApp admin + consumo */}
          <div className="space-y-2.5 border-t border-slate-100 bg-slate-50/70 p-3.5 text-xs">
            <button
              type="button"
              onClick={() => setWaModalOpen(true)}
              className="flex w-full items-center justify-between rounded-xl border border-slate-200 bg-white px-3 py-2 font-medium text-slate-700 transition hover:border-indigo-200 hover:text-indigo-700"
            >
              <span className="flex items-center gap-2">
                <Phone className="size-3.5 text-emerald-600" />
                WhatsApp administrativo
              </span>
              <span className="rounded-full bg-emerald-50 px-2 py-0.5 text-[10px] font-semibold text-emerald-700">
                {waLinks.length}
              </span>
            </button>

            {usage && (
              <div className="rounded-xl border border-slate-200/80 bg-white p-2.5 text-[11px] text-slate-600">
                <div className="flex items-center justify-between">
                  <span>Consultas hoy</span>
                  <strong className="text-slate-900">{usage.messages_today}</strong>
                </div>
                <div className="mt-1 flex items-center justify-between">
                  <span>Herramientas ejecutadas</span>
                  <strong className="text-slate-900">{usage.tool_runs_today}</strong>
                </div>
                <div className="mt-1 flex items-center justify-between">
                  <span>Tokens hoy</span>
                  <strong className="text-slate-900">
                    {usage.tokens_today.toLocaleString("es-CO")}
                  </strong>
                </div>
              </div>
            )}
          </div>
        </aside>

        {/* Área central de chat */}
        <section className="flex min-w-0 flex-1 flex-col">
          <div className="flex items-center justify-between border-b border-slate-200/80 bg-white px-5 py-3">
            <div>
              <h1 className="text-base font-bold text-slate-900">
                {activeConv ? activeConv.title : "Nueva consulta con NEXI"}
              </h1>
              <p className="flex items-center gap-1.5 text-xs text-slate-500">
                <ShieldCheck className="size-3.5 text-emerald-600" />
                Modo solo lectura · RLS multiempresa activo · Datos reales de {branch.name}
              </p>
            </div>
            <Button size="sm" variant="outline" className="md:hidden" onClick={startNew}>
              Nueva consulta
            </Button>
          </div>

          <div className="flex-1 overflow-y-auto px-5 py-6">
            <div className="mx-auto max-w-3xl space-y-4">
              {messages.length === 0 && !thinking && (
                <div className="rounded-2xl border border-slate-200/80 bg-white p-6 shadow-2xs">
                  <div className="flex items-center gap-3">
                    <Nexi expr="happy" size={48} />
                    <div>
                      <h2 className="text-lg font-bold text-slate-900">
                        ¿Qué analizamos hoy en {branch.name}?
                      </h2>
                      <p className="text-xs text-slate-500">
                        Consulto reportes reales de ventas, productos, medios de pago, cajeros,
                        horarios pico, inventario y compras a proveedores.
                      </p>
                    </div>
                  </div>
                  <div className="mt-5 grid gap-2 sm:grid-cols-2">
                    {QUICK_PROMPTS.map((q) => (
                      <button
                        key={q}
                        type="button"
                        onClick={() => void send(q)}
                        className="flex items-start gap-2 rounded-xl border border-slate-200 bg-slate-50/70 p-3 text-left text-xs font-medium text-slate-700 transition hover:border-indigo-300 hover:bg-indigo-50/40 hover:text-indigo-900"
                      >
                        <Sparkles className="mt-0.5 size-3.5 shrink-0 text-indigo-500" />
                        <span>{q}</span>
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
                    className={`max-w-[85%] rounded-2xl px-4 py-3 text-sm leading-relaxed ${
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
                  {m.role === "assistant" && (
                    <span className="mt-1 px-1 text-[11px] text-slate-400">
                      {m.provider ? `${m.provider}${m.model ? ` · ${m.model}` : ""}` : "NEXI"}
                      {m.latency_ms ? ` · ${(m.latency_ms / 1000).toFixed(1)}s` : ""}
                    </span>
                  )}
                </div>
              ))}

              {thinking && (
                <div className="inline-flex items-center gap-2.5 rounded-2xl border border-slate-200 bg-white px-4 py-3 text-sm text-slate-600 shadow-2xs">
                  <Nexi expr="think" size={26} />
                  <span>Consultando herramientas autorizadas de NEXA…</span>
                </div>
              )}

              {error && (
                <div className="flex items-center justify-between gap-3 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
                  <span>{error}</span>
                  {retryPrompt && (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => void send(retryPrompt)}
                      className="shrink-0 border-rose-300 text-rose-800"
                    >
                      <RotateCcw className="mr-1.5 size-3.5" />
                      Reintentar
                    </Button>
                  )}
                </div>
              )}

              <div ref={endRef} />
            </div>
          </div>

          {/* Compositor */}
          <div className="border-t border-slate-200/80 bg-white p-4">
            <form
              onSubmit={(e) => {
                e.preventDefault();
                void send(text);
              }}
              className="mx-auto flex max-w-3xl items-center gap-2.5"
            >
              <Input
                value={text}
                onChange={(e) => setText(e.target.value)}
                placeholder="Escriba su consulta sobre ventas, inventario, rotación o compras…"
                maxLength={4000}
                disabled={thinking}
                className="h-11 flex-1 rounded-xl"
              />
              <Button type="submit" disabled={!text.trim() || thinking} className="h-11 px-5">
                <Send className="mr-2 size-4" />
                Consultar
              </Button>
            </form>
          </div>
        </section>
      </div>

      {/* Modal vinculación de WhatsApp administrativo */}
      <Dialog open={waModalOpen} onOpenChange={setWaModalOpen}>
        <DialogContent className="max-w-md">
          <DialogHeader>
            <DialogTitle>WhatsApp administrativo de NEXI</DialogTitle>
            <DialogDescription>
              Los números vinculados aquí conversan con NEXI Assistant usando sus permisos, sin
              mezclarse con el bot de pedidos de clientes.
            </DialogDescription>
          </DialogHeader>

          <form onSubmit={handleLinkWhatsapp} className="flex gap-2">
            <Input
              value={waPhoneInput}
              onChange={(e) => setWaPhoneInput(e.target.value)}
              placeholder="Ej: 573001234567"
            />
            <Button type="submit">Vincular</Button>
          </form>

          <div className="space-y-2 pt-2">
            {waLinks.length === 0 ? (
              <p className="text-xs text-slate-500">No tiene números administrativos vinculados.</p>
            ) : (
              waLinks.map((item) => (
                <div
                  key={item.id}
                  className="flex items-center justify-between rounded-lg border border-slate-200 px-3 py-2 text-sm"
                >
                  <span className="font-mono text-xs text-slate-800">+{item.external_identity}</span>
                  <button
                    type="button"
                    onClick={() => void handleRevokeWhatsapp(item.id)}
                    className="text-rose-600 hover:text-rose-700"
                    title="Desvincular número"
                  >
                    <Trash2 className="size-4" />
                  </button>
                </div>
              ))
            )}
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
