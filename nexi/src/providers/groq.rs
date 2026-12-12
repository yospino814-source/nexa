//! Adaptador GroqCloud (`/v1/chat/completions`, protocolo OpenAI).
//!
//! Tier gratuito con inferencia ultrarrápida y tool calling nativo en modelos
//! como `llama-3.3-70b-versatile` o `openai/gpt-oss-120b`.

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
        ProviderKind::Groq,
        system,
        messages,
        tools,
    )
    .await
}
