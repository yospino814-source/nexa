//! Adaptador OpenRouter (`/v1/chat/completions`, protocolo OpenAI).
//!
//! Permite usar modelos gratuitos `:free` (ej. `meta-llama/llama-3.3-70b-instruct:free`,
//! `qwen/qwen3-32b:free`, `openrouter/free`) como respaldo sin costo.

use super::{
    ProviderEndpoint, ProviderError, ProviderKind, ProviderOutput, ToolSpec, TurnMessage, openai,
};

pub async fn complete(
    http: &reqwest::Client,
    ep: &ProviderEndpoint,
    system: &str,
    messages: &[TurnMessage],
    tools: &[ToolSpec],
) -> Result<ProviderOutput, ProviderError> {
    openai::complete_openai_compatible(
        http,
        ep,
        "/v1/chat/completions",
        ProviderKind::OpenRouter,
        system,
        messages,
        tools,
    )
    .await
}
