import { request, USE_MOCKS } from "./client";
import type { NexiWhatsappVerifyRequest } from "./types";

export type NexiChannel = "POS" | "WEB" | "WHATSAPP";

export type NexiConversation = {
  id: string;
  branch_id: string | null;
  channel: NexiChannel;
  title: string;
  status: "ACTIVE" | "ARCHIVED";
  created_at: string;
  updated_at: string;
  last_message_at: string;
};

export type NexiMessage = {
  id: string;
  conversation_id: string;
  role: "user" | "assistant" | "system";
  content: string;
  provider: string | null;
  model: string | null;
  prompt_tokens: number;
  completion_tokens: number;
  latency_ms: number | null;
  created_at: string;
};

export type NexiSendResponse = {
  user_message: NexiMessage;
  assistant_message: NexiMessage;
};

export type NexiWhatsappIdentity = {
  id: string;
  channel: string;
  external_identity: string;
  verified_at: string | null;
  created_at: string;
};

const mockWhatsappLinks: NexiWhatsappIdentity[] = [];
const mockWhatsappCode = "123456";
const mockWhatsappVerification = new Map<string, { attempts: number; expiresAt: number }>();

export type NexiUsageStats = {
  messages_today: number;
  tokens_today: number;
  daily_token_limit: number;
  avg_latency_ms: number;
  tool_runs_today: number;
  tool_errors_today: number;
};

export type NexiBusinessGraphData = {
  profile: {
    tenant_name: string;
    business_name: string | null;
    iva_responsible: boolean;
    uses_tables: boolean;
    uses_delivery: boolean;
    uses_fiscal: boolean;
    active_products_count: number;
    active_suppliers_count: number;
    active_customers_count: number;
  };
  branches: {
    id: string;
    name: string;
    code: string;
    timezone: string;
    registers_count: number;
    tables_count: number;
    zones: string[];
  }[];
  categories: {
    name: string;
    product_count: number;
    top_products: string[];
  }[];
  suppliers: {
    name: string;
    category: string | null;
    delivery_days: number | null;
    products_supplied: string[];
  }[];
  affinities: {
    product_a: string;
    product_b: string;
    co_occurrences: number;
  }[];
  peak_windows: {
    day_of_week: string;
    hour: number;
    order_count: number;
  }[];
  top_customers: {
    name: string;
    orders_90d: number;
    open_receivables_count: number;
  }[];
};

export type NexiBusinessGraphSnapshot = {
  id: string;
  tenant_id: string;
  branch_id: string | null;
  scope_key: string;
  version: number;
  node_count: number;
  edge_count: number;
  generated_at: string;
  expires_at: string;
  prompt_summary: string;
  graph: NexiBusinessGraphData;
};

export const nexiApi = {
  chat: (messages: { role: "user" | "assistant"; content: string }[], branchId?: string | null) =>
    request<{ reply: string; provider: string | null; model: string | null }>(
      "/v1/assistant/chat",
      {
        method: "POST",
        body: JSON.stringify({ messages, branch_id: branchId ?? null }),
      },
    ),

  listConversations: (branchId?: string | null, channel?: NexiChannel) => {
    const qs = new URLSearchParams();
    if (branchId) qs.set("branch_id", branchId);
    if (channel) qs.set("channel", channel);
    const suffix = qs.toString() ? `?${qs.toString()}` : "";
    return request<NexiConversation[]>(`/v1/assistant/conversations${suffix}`);
  },

  createConversation: (payload: {
    branch_id?: string | null;
    channel?: NexiChannel;
    title?: string;
  }) =>
    request<NexiConversation>("/v1/assistant/conversations", {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  getConversation: (id: string) =>
    request<NexiConversation>(`/v1/assistant/conversations/${id}`),

  listMessages: (conversationId: string, limit = 100) =>
    request<NexiMessage[]>(`/v1/assistant/conversations/${conversationId}/messages?limit=${limit}`),

  sendMessage: (
    conversationId: string,
    payload: { content: string; branch_id?: string | null; idempotency_key?: string },
  ) =>
    request<NexiSendResponse>(`/v1/assistant/conversations/${conversationId}/messages`, {
      method: "POST",
      body: JSON.stringify(payload),
    }),

  archiveConversation: (conversationId: string) =>
    request<NexiConversation>(`/v1/assistant/conversations/${conversationId}/archive`, {
      method: "POST",
      body: JSON.stringify({}),
    }),

  listWhatsappLinks: () => USE_MOCKS
    ? Promise.resolve([...mockWhatsappLinks])
    : request<NexiWhatsappIdentity[]>("/v1/assistant/channels/whatsapp"),

  linkWhatsappPhone: (phone: string) => USE_MOCKS
    ? Promise.resolve((() => {
      const item: NexiWhatsappIdentity = {
        id: crypto.randomUUID(), channel: "WHATSAPP",
        external_identity: phone.replace(/\D/g, ""), verified_at: null,
        created_at: new Date().toISOString(),
      };
      mockWhatsappLinks.unshift(item);
      mockWhatsappVerification.set(item.id, { attempts: 0, expiresAt: Date.now() + 10 * 60_000 });
      return item;
    })())
    : request<NexiWhatsappIdentity>("/v1/assistant/channels/whatsapp", {
      method: "POST",
      body: JSON.stringify({ phone }),
    }),

  verifyWhatsappPhone: (id: string, code: string) => USE_MOCKS
    ? Promise.resolve((() => {
      if (!/^\d{6}$/.test(code)) throw new Error("El código debe tener 6 dígitos.");
      const item = mockWhatsappLinks.find((link) => link.id === id);
      const verification = mockWhatsappVerification.get(id);
      if (!item || !verification || item.verified_at || verification.expiresAt <= Date.now() || verification.attempts >= 5) {
        throw new Error("El código venció, se agotaron los intentos o el vínculo no está pendiente.");
      }
      if (code !== mockWhatsappCode) {
        verification.attempts += 1;
        throw new Error("Código incorrecto.");
      }
      item.verified_at = new Date().toISOString();
      mockWhatsappVerification.delete(id);
      return { ...item };
    })())
    : request<NexiWhatsappIdentity>(`/v1/assistant/channels/whatsapp/${id}/verify`, {
      method: "POST",
      body: JSON.stringify({ code } satisfies NexiWhatsappVerifyRequest),
    }),

  revokeWhatsappLink: (id: string) => USE_MOCKS
    ? Promise.resolve((() => {
      const index = mockWhatsappLinks.findIndex((link) => link.id === id);
      if (index >= 0) mockWhatsappLinks.splice(index, 1);
      mockWhatsappVerification.delete(id);
    })())
    : request<void>(`/v1/assistant/channels/whatsapp/${id}`, {
      method: "DELETE",
    }),

  getUsage: () => request<NexiUsageStats>("/v1/assistant/usage"),

  getGraph: (branchId?: string | null) => {
    const suffix = branchId ? `?branch_id=${encodeURIComponent(branchId)}` : "";
    return request<NexiBusinessGraphSnapshot>(`/v1/assistant/graph${suffix}`);
  },

  refreshGraph: (branchId?: string | null) =>
    request<NexiBusinessGraphSnapshot>("/v1/assistant/graph/refresh", {
      method: "POST",
      body: JSON.stringify({ branch_id: branchId ?? null }),
    }),
};
