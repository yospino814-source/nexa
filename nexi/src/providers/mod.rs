//! Capa común multimodelo para NEXI 1.0:
//! - Tier gratuito recomendado: Google Gemini (AI Studio), GroqCloud y OpenRouter (`:free`)
//! - Alternativas de pago bajo costo: DeepSeek y OpenAI (o Ollama local vía `OPENAI_BASE_URL`)
//!
//! Ningún nombre de modelo queda atado: todos se leen de variables de entorno
//! con valores por defecto razonables y URLs base configurables para pruebas.

pub mod deepseek;
pub mod gemini;
pub mod groq;
pub mod openai;
pub mod openrouter;
pub mod router;

use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ProviderKind {
    Gemini,
    Groq,
    OpenRouter,
    DeepSeek,
    OpenAi,
    Anthropic,
}

impl ProviderKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ProviderKind::Gemini => "gemini",
            ProviderKind::Groq => "groq",
            ProviderKind::OpenRouter => "openrouter",
            ProviderKind::DeepSeek => "deepseek",
            ProviderKind::OpenAi => "openai",
            ProviderKind::Anthropic => "anthropic",
        }
    }

    pub fn from_name(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gemini" | "google" => Some(ProviderKind::Gemini),
            "groq" => Some(ProviderKind::Groq),
            "openrouter" | "open-router" => Some(ProviderKind::OpenRouter),
            "deepseek" => Some(ProviderKind::DeepSeek),
            "openai" | "gpt" | "ollama" => Some(ProviderKind::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ProviderEndpoint {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
}

#[derive(Debug, Clone)]
pub struct NexiConfig {
    pub enabled: bool,
    pub routing_mode: String,
    pub default_provider: ProviderKind,
    pub timeout: Duration,
    pub max_tool_rounds: usize,

    pub gemini: Option<ProviderEndpoint>,
    pub groq: Option<ProviderEndpoint>,
    pub openrouter: Option<ProviderEndpoint>,
    pub deepseek: Option<ProviderEndpoint>,
    pub anthropic: Option<ProviderEndpoint>,
    pub openai: Option<ProviderEndpoint>,
}

fn env_trimmed(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
}

impl NexiConfig {
    pub fn from_env() -> Self {
        let enabled = env_trimmed("NEXI_ENABLED")
            .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "no"))
            .unwrap_or(true);
        let routing_mode = env_trimmed("NEXI_ROUTING_MODE").unwrap_or_else(|| "free".into());
        let default_provider = env_trimmed("NEXI_DEFAULT_PROVIDER")
            .and_then(|s| ProviderKind::from_name(&s))
            .unwrap_or(ProviderKind::Gemini);
        let timeout_ms = env_trimmed("NEXI_TIMEOUT_MS")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(12_000)
            .clamp(2_000, 14_000);
        let max_tool_rounds = env_trimmed("NEXI_MAX_TOOL_ROUNDS")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(4)
            .clamp(1, 8);

        let gemini = env_trimmed("GEMINI_API_KEY").map(|api_key| ProviderEndpoint {
            api_key,
            model: env_trimmed("NEXI_MODEL_GEMINI")
                .unwrap_or_else(|| "gemini-3.1-flash-lite".into()),
            base_url: env_trimmed("GEMINI_BASE_URL")
                .unwrap_or_else(|| "https://generativelanguage.googleapis.com".into())
                .trim_end_matches('/')
                .to_string(),
        });

        let groq = env_trimmed("GROQ_API_KEY").map(|api_key| ProviderEndpoint {
            api_key,
            model: env_trimmed("NEXI_MODEL_GROQ").unwrap_or_else(|| "openai/gpt-oss-120b".into()),
            base_url: env_trimmed("GROQ_BASE_URL")
                .unwrap_or_else(|| "https://api.groq.com/openai".into())
                .trim_end_matches('/')
                .to_string(),
        });

        let openrouter = env_trimmed("OPENROUTER_API_KEY").map(|api_key| ProviderEndpoint {
            api_key,
            model: env_trimmed("NEXI_MODEL_OPENROUTER")
                .unwrap_or_else(|| "google/gemma-4-26b-a4b-it:free".into()),
            base_url: env_trimmed("OPENROUTER_BASE_URL")
                .unwrap_or_else(|| "https://openrouter.ai/api".into())
                .trim_end_matches('/')
                .to_string(),
        });

        let deepseek = env_trimmed("DEEPSEEK_API_KEY").map(|api_key| ProviderEndpoint {
            api_key,
            model: env_trimmed("NEXI_MODEL_DEEPSEEK").unwrap_or_else(|| "deepseek-chat".into()),
            base_url: env_trimmed("DEEPSEEK_BASE_URL")
                .unwrap_or_else(|| "https://api.deepseek.com".into())
                .trim_end_matches('/')
                .to_string(),
        });

        let openai = env_trimmed("OPENAI_API_KEY").map(|api_key| ProviderEndpoint {
            api_key,
            model: env_trimmed("NEXI_MODEL_OPENAI").unwrap_or_else(|| "gpt-4o-mini".into()),
            base_url: env_trimmed("OPENAI_BASE_URL")
                .unwrap_or_else(|| "https://api.openai.com".into())
                .trim_end_matches('/')
                .to_string(),
        });

        Self {
            enabled,
            routing_mode,
            default_provider,
            timeout: Duration::from_millis(timeout_ms),
            max_tool_rounds,

            gemini,
            groq,
            openrouter,
            deepseek,
            openai,
            anthropic: env_trimmed("ANTHROPIC_API_KEY").map(|api_key| ProviderEndpoint {
                api_key,
                model: env_trimmed("NEXI_MODEL_ANTHROPIC")
                    .unwrap_or_else(|| "claude-sonnet-4-5".into()),
                base_url: "https://api.anthropic.com".into(),
            }),
        }
    }

    pub fn has_any_provider(&self) -> bool {
        self.enabled
            && (self.gemini.is_some()
                || self.groq.is_some()
                || self.openrouter.is_some()
                || self.deepseek.is_some()
                || self.anthropic.is_some()
                || self.openai.is_some())
    }

    pub fn endpoint(&self, kind: ProviderKind) -> Option<&ProviderEndpoint> {
        match kind {
            ProviderKind::Gemini => self.gemini.as_ref(),
            ProviderKind::Groq => self.groq.as_ref(),
            ProviderKind::OpenRouter => self.openrouter.as_ref(),
            ProviderKind::DeepSeek => self.deepseek.as_ref(),
            ProviderKind::Anthropic => self.anthropic.as_ref(),
            ProviderKind::OpenAi => self.openai.as_ref(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought_signature: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    pub call_id: String,
    pub name: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum TurnMessage {
    User(String),
    AssistantText(String),
    AssistantToolCalls {
        text: Option<String>,
        calls: Vec<ToolCall>,
    },
    ToolResults(Vec<ToolResult>),
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    #[serde(default)]
    pub cache_hit_tokens: u32,
}

impl TokenUsage {
    pub fn accumulate(&mut self, other: TokenUsage) {
        self.prompt_tokens = self.prompt_tokens.saturating_add(other.prompt_tokens);
        self.completion_tokens = self
            .completion_tokens
            .saturating_add(other.completion_tokens);
        self.total_tokens = self.total_tokens.saturating_add(other.total_tokens);
        self.cache_hit_tokens = self.cache_hit_tokens.saturating_add(other.cache_hit_tokens);
    }
}

#[derive(Debug, Clone)]
pub struct ProviderOutput {
    pub text: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub usage: TokenUsage,
    pub provider: ProviderKind,
    pub model: String,
}

#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("timeout")]
    Timeout,
    #[error("http {status}: {body}")]
    Http { status: u16, body: String },
    #[error("network: {0}")]
    Network(String),
    #[error("decode: {0}")]
    Decode(String),
}
