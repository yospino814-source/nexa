"use client";

import { useEffect, useRef, useState } from "react";
import {
  Archive,
  MessageSquarePlus,
  Network,
  Phone,
  RefreshCw,
  RotateCcw,
  Send,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";

import { ExecTopbar } from "@/components/nexa/exec-topbar";
import { Nexi } from "@/components/nexa/nexi";
import { NexiMessageContent } from "@/components/nexi/nexi-message-content";
import { api, ApiError, USE_MOCKS } from "@/lib/api";
import {
  nexiApi,
  type NexiBusinessGraphSnapshot,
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
  return <BranchChat key={branch.id} branch={branch} />;
}

type Retry = { text: string; id: string | null; key?: string };

function BranchChat({ branch }: { branch: ReturnType<typeof useCurrentBranch> }) {
  const generation = useRef(0);
  const busy = useRef(false);
  const [conversations, setConversations] = useState<NexiConversation[]>([]);
  const [activeId, setActiveId] = useState<string | null>(null);
  const [messages, setMessages] = useState<NexiMessage[]>([]);
  const [usage, setUsage] = useState<NexiUsageStats | null>(null);
  const [graph, setGraph] = useState<NexiBusinessGraphSnapshot | null>(null);
  const [graphModalOpen, setGraphModalOpen] = useState(false);
  const [refreshingGraph, setRefreshingGraph] = useState(false);
  const [waLinks, setWaLinks] = useState<NexiWhatsappIdentity[]>([]);
  const [waModalOpen, setWaModalOpen] = useState(false);
  const [waPhoneInput, setWaPhoneInput] = useState("");
  const [waCodes, setWaCodes] = useState<Record<string, string>>({});

  const [text, setText] = useState("");
  const [thinking, setThinking] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [retryPrompt, setRetryPrompt] = useState<Retry | null>(null);
  const [refreshFailed, setRefreshFailed] = useState(false);
  const endRef = useRef<HTMLDivElement>(null);

  const storageKey = `nexa.nexi.conv.${branch.id}`;

  useEffect(() => {
    const navigation = generation;
    const current = navigation.current;
    let cancelled = false;
    Promise.all([
      nexiApi.listConversations(branch.id),
      nexiApi.getUsage().catch(() => null),
      api.nexi.listWhatsappLinks().catch(() => []),
      nexiApi.getGraph(branch.id).catch(() => null),
    ])
      .then(async ([list, u, links, g]) => {
        if (cancelled || generation.current !== current) return;
        setConversations(list);
        setUsage(u);
        setWaLinks(links);
        setGraph(g);
        const saved = typeof window !== "undefined" ? localStorage.getItem(storageKey) : null;
        const target = list.find((c) => c.id === saved)?.id ?? list[0]?.id ?? null;
        setActiveId(target);
        if (target) {
          busy.current = true;
          setThinking(true);
          const msgs = await nexiApi.listMessages(target, 100);
          if (!cancelled && current === generation.current) setMessages(msgs);
        } else {
          setMessages([]);
        }
      })
      .catch((e) => {
        if (!cancelled && current === generation.current) setError(e instanceof Error ? e.message : "No se pudo cargar NEXI");
      })
      .finally(() => {
        if (!cancelled && current === navigation.current) {
          busy.current = false;
          setThinking(false);
        }
      });
    return () => {
      cancelled = true;
      navigation.current++;
    };
  }, [branch.id, storageKey]);

  useEffect(() => {
    endRef.current?.scrollIntoView({ behavior: "smooth", block: "end" });
  }, [messages, thinking]);

  function resetChat() {
    generation.current++;
    busy.current = false;
    setText("");
    setThinking(false);
    setRetryPrompt(null);
    setRefreshFailed(false);
    setMessages([]);
    setError(null);
    return generation.current;
  }

  async function selectConv(id: string) {
    const current = resetChat();
    busy.current = true;
    setThinking(true);
    setActiveId(id);
    if (typeof window !== "undefined") localStorage.setItem(storageKey, id);
    try {
      const msgs = await nexiApi.listMessages(id, 100);
      if (current === generation.current) setMessages(msgs);
    } catch (e) {
      if (current !== generation.current) return;
      setError(e instanceof Error ? e.message : "No se pudieron cargar los mensajes");
    } finally {
      if (current === generation.current) {
        busy.current = false;
        setThinking(false);
      }
    }
  }

  function startNew() {
    resetChat();
    setActiveId(null);
    if (typeof window !== "undefined") localStorage.removeItem(storageKey);
  }

  async function handleArchive(id: string) {
    const current = generation.current;
    try {
      await nexiApi.archiveConversation(id);
      setConversations(prev => prev.filter(c => c.id !== id));
      if (current !== generation.current) return;
      if (activeId === id) startNew();
    } catch (e) {
      if (current !== generation.current) return;
      setError(e instanceof Error ? e.message : "No se pudo archivar la conversación");
    }
  }

  async function refreshList(current: number) {
    try {
      const [list, u] = await Promise.all([
        nexiApi.listConversations(branch.id),
        nexiApi.getUsage().catch(() => null),
      ]);
      if (current !== generation.current) return;
      setConversations(list);
      if (u) setUsage(u);
      setRefreshFailed(false);
    } catch {
      if (current === generation.current) setRefreshFailed(true);
    }
  }

  async function send(promptText: string, retry?: Retry) {
    const clean = promptText.trim();
    if (!clean || thinking || busy.current) return;
    if (retry && (retry.id !== activeId || retry.text !== clean)) return;
    busy.current = true;
    const current = ++generation.current;
    let convId = activeId;
    let key = retry?.key;

    setError(null);
    setRetryPrompt(null);
    setText("");
    setThinking(true);

    try {
      if (!convId) {
        const created = await nexiApi.createConversation({
          branch_id: branch.id,
          channel: "WEB",
        });
        if (current !== generation.current) return;
        convId = created.id;
        setActiveId(convId);
        setConversations((prev) => [created, ...prev]);
        if (typeof window !== "undefined") localStorage.setItem(storageKey, convId);
      }

      key ??= nextIdempotencyKey(convId);
      const res = await nexiApi.sendMessage(convId, {
        content: clean,
        branch_id: branch.id,
        idempotency_key: key,
      });
      if (current !== generation.current) return;
      setMessages((prev) => [...prev, res.user_message, res.assistant_message]);
      void refreshList(current);
    } catch (e) {
      if (current !== generation.current) return;
      setRetryPrompt({ text: clean, id: convId, key });
      if (e instanceof ApiError && e.code === "NEXI_PROVIDER_UNAVAILABLE") {
        setError("Los proveedores de Nexi no están disponibles. Inténtalo más tarde.");
      } else if (e instanceof ApiError && (e.code === "NEXI_PROVIDER_TIMEOUT" || e.status === 504)) {
        setError("Nexi agotó el tiempo de espera. Puedes reintentar la consulta.");
      } else if (e instanceof ApiError && e.status === 503) {
        setError("Nexi está temporalmente fuera de servicio.");
      } else {
        setError("No se pudo completar la consulta.");
      }
    } finally {
      if (current === generation.current) {
        busy.current = false;
        setThinking(false);
      }
    }
  }

  async function handleLinkWhatsapp(e: React.FormEvent) {
    e.preventDefault();
    if (!waPhoneInput.trim()) return;
    setError(null);
    try {
      const created = await api.nexi.linkWhatsappPhone(waPhoneInput.trim());
      setWaLinks((prev) => [created, ...prev]);
      setWaPhoneInput("");
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo vincular el número");
    }
  }

  async function handleRevokeWhatsapp(id: string) {
    try {
      await api.nexi.revokeWhatsappLink(id);
      setWaLinks((prev) => prev.filter((item) => item.id !== id));
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo desvincular el número");
    }
  }

  async function handleVerifyWhatsapp(id: string) {
    setError(null);
    try {
      const updated = await api.nexi.verifyWhatsappPhone(id, waCodes[id] ?? "");
      setWaLinks((prev) => prev.map((item) => item.id === id ? updated : item));
      setWaCodes((prev) => ({ ...prev, [id]: "" }));
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo verificar el número");
    }
  }

  async function handleRefreshGraph() {
    setRefreshingGraph(true);
    setError(null);
    try {
      const updated = await nexiApi.refreshGraph(branch.id);
      setGraph(updated);
    } catch (err) {
      setError(err instanceof Error ? err.message : "No se pudo actualizar el mapa del negocio");
    } finally {
      setRefreshingGraph(false);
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

          {/* Pie de barra: Mapa del negocio, WhatsApp admin + consumo */}
          <div className="space-y-2.5 border-t border-slate-100 bg-slate-50/70 p-3.5 text-xs">
            <button
              type="button"
              onClick={() => setGraphModalOpen(true)}
              className="flex w-full items-center justify-between rounded-xl border border-slate-200 bg-white px-3 py-2 font-medium text-slate-700 transition hover:border-indigo-200 hover:text-indigo-700"
            >
              <span className="flex items-center gap-2">
                <Network className="size-3.5 text-indigo-600" />
                Mapa del negocio
              </span>
              <span className="rounded-full bg-indigo-50 px-2 py-0.5 text-[10px] font-semibold text-indigo-700">
                {graph ? `${graph.node_count} nodos` : "—"}
              </span>
            </button>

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

              {refreshFailed && (
                <Button variant="outline" size="sm" onClick={() => void refreshList(generation.current)}>
                  Volver a actualizar la lista de chats
                </Button>
              )}
              {error && (
                <div className="flex items-center justify-between gap-3 rounded-xl border border-rose-200 bg-rose-50 px-4 py-3 text-sm text-rose-700">
                  <span>{error}</span>
                  {retryPrompt && (
                    <Button
                      size="sm"
                      variant="outline"
                      onClick={() => void send(retryPrompt.text, retryPrompt)}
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

      {/* Modal del grafo estructural del negocio */}
      <Dialog open={graphModalOpen} onOpenChange={setGraphModalOpen}>
        <DialogContent className="max-h-[82vh] max-w-2xl overflow-y-auto">
          <DialogHeader>
            <DialogTitle>Mapa estructural del negocio (Grafo NEXI)</DialogTitle>
            <DialogDescription>
              Contexto propio y aislado de su negocio que NEXI mantiene listo para responder con
              precisión. Las cifras de ventas y existencias del día siempre se consultan en vivo.
            </DialogDescription>
          </DialogHeader>

          <div className="flex items-center justify-between rounded-xl border border-slate-200 bg-slate-50 px-3.5 py-2.5 text-xs">
            <div className="space-y-0.5 text-slate-600">
              <p className="font-semibold text-slate-900">
                {graph
                  ? `${graph.node_count} nodos · ${graph.edge_count} relaciones · v${graph.version}`
                  : "Sin mapa generado todavía"}
              </p>
              {graph && (
                <p>
                  Actualizado:{" "}
                  {new Date(graph.generated_at).toLocaleString("es-CO", {
                    dateStyle: "short",
                    timeStyle: "short",
                  })}
                </p>
              )}
            </div>
            <Button
              size="sm"
              variant="outline"
              disabled={refreshingGraph}
              onClick={() => void handleRefreshGraph()}
            >
              <RefreshCw
                className={`mr-1.5 size-3.5 ${refreshingGraph ? "animate-spin" : ""}`}
              />
              {refreshingGraph ? "Actualizando…" : "Actualizar"}
            </Button>
          </div>

          {graph && (
            <div className="space-y-4 text-xs">
              <div className="rounded-xl border border-indigo-100 bg-indigo-50/40 p-3">
                <p className="mb-1.5 text-[11px] font-semibold uppercase tracking-wide text-indigo-700">
                  Resumen activo en NEXI
                </p>
                <div className="whitespace-pre-wrap leading-relaxed text-slate-700">
                  {graph.prompt_summary}
                </div>
              </div>

              <div className="grid gap-3 sm:grid-cols-2">
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                  <p className="mb-2 font-semibold text-slate-900">
                    Categorías ({graph.graph.categories.length})
                  </p>
                  {graph.graph.categories.length === 0 ? (
                    <p className="text-slate-400">Sin categorías cargadas.</p>
                  ) : (
                    <ul className="space-y-1 text-slate-700">
                      {graph.graph.categories.slice(0, 8).map((c) => (
                        <li key={c.name} className="flex justify-between gap-2">
                          <span className="truncate font-medium">{c.name}</span>
                          <span className="shrink-0 text-slate-500">{c.product_count} prod.</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>

                <div className="rounded-xl border border-slate-200 bg-white p-3">
                  <p className="mb-2 font-semibold text-slate-900">
                    Proveedores ({graph.graph.suppliers.length})
                  </p>
                  {graph.graph.suppliers.length === 0 ? (
                    <p className="text-slate-400">Sin proveedores registrados.</p>
                  ) : (
                    <ul className="space-y-1 text-slate-700">
                      {graph.graph.suppliers.slice(0, 8).map((s) => (
                        <li key={s.name} className="truncate">
                          <span className="font-medium">{s.name}</span>
                          {s.products_supplied.length > 0 && (
                            <span className="text-slate-500">
                              {" "}
                              → {s.products_supplied.slice(0, 2).join(", ")}
                            </span>
                          )}
                        </li>
                      ))}
                    </ul>
                  )}
                </div>
              </div>

              {graph.graph.affinities.length > 0 && (
                <div className="rounded-xl border border-slate-200 bg-white p-3">
                  <p className="mb-2 font-semibold text-slate-900">
                    Productos que se venden juntos (últimos 90 días)
                  </p>
                  <div className="flex flex-wrap gap-1.5">
                    {graph.graph.affinities.slice(0, 8).map((a) => (
                      <span
                        key={`${a.product_a}-${a.product_b}`}
                        className="rounded-full border border-slate-200 bg-slate-50 px-2.5 py-1 text-[11px] text-slate-700"
                      >
                        {a.product_a} + {a.product_b} ({a.co_occurrences})
                      </span>
                    ))}
                  </div>
                </div>
              )}
            </div>
          )}
        </DialogContent>
      </Dialog>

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
          {USE_MOCKS && <p className="text-xs text-slate-500">En el demo, utilice el código 123456.</p>}

          <div className="space-y-2 pt-2">
            {waLinks.length === 0 ? (
              <p className="text-xs text-slate-500">No tiene números administrativos vinculados.</p>
            ) : (
              waLinks.map((item) => (
                <div
                  key={item.id}
                  className="rounded-lg border border-slate-200 px-3 py-2 text-sm"
                >
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-xs text-slate-800">+{item.external_identity}</span>
                    <span className="text-xs">{item.verified_at ? "Verificado" : "Pendiente de código"}</span>
                    <button
                      type="button"
                      onClick={() => void handleRevokeWhatsapp(item.id)}
                      className="text-rose-600 hover:text-rose-700"
                      title="Desvincular número"
                    >
                      <Trash2 className="size-4" />
                    </button>
                  </div>
                  {!item.verified_at && (
                    <div className="mt-2 flex gap-2">
                      <Input
                        aria-label={`Código de verificación para +${item.external_identity}`}
                        inputMode="numeric"
                        maxLength={6}
                        placeholder="Código de 6 dígitos"
                        value={waCodes[item.id] ?? ""}
                        onChange={(e) => setWaCodes((prev) => ({ ...prev, [item.id]: e.target.value.replace(/\D/g, "") }))}
                      />
                      <Button type="button" disabled={(waCodes[item.id] ?? "").length !== 6} onClick={() => void handleVerifyWhatsapp(item.id)}>Verificar</Button>
                    </div>
                  )}
                </div>
              ))
            )}
          </div>
        </DialogContent>
      </Dialog>
    </div>
  );
}
