//! Adaptador DeepSeek (`/chat/completions`, protocolo compatible con OpenAI).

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
        "/chat/completions",
        ProviderKind::DeepSeek,
        system,
        messages,
        tools,
    )
    .await
}
