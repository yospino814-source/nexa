import { request } from "./client";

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

export type NexiUsageStats = {
  messages_today: number;
  tokens_today: number;
  daily_token_limit: number;
  avg_latency_ms: number;
  tool_runs_today: number;
  tool_errors_today: number;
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

  listWhatsappLinks: () =>
    request<NexiWhatsappIdentity[]>("/v1/assistant/channels/whatsapp"),

  linkWhatsappPhone: (phone: string) =>
    request<NexiWhatsappIdentity>("/v1/assistant/channels/whatsapp", {
      method: "POST",
      body: JSON.stringify({ phone }),
    }),

  revokeWhatsappLink: (id: string) =>
    request<void>(`/v1/assistant/channels/whatsapp/${id}`, {
      method: "DELETE",
    }),

  getUsage: () => request<NexiUsageStats>("/v1/assistant/usage"),
};
