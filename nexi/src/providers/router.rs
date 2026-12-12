//! Model Router: selecciona el proveedor óptimo según el tipo de consulta
//! y `NEXI_ROUTING_MODE` (`free`, `balanced`, `cost`, `quality`), con fallback
//! automático entre todos los proveedores configurados si el primario falla
//! (por ejemplo `429 Too Many Requests`, `5xx` o timeout).

use super::{
    NexiConfig, ProviderError, ProviderKind, ProviderOutput, ToolSpec, TurnMessage, deepseek,
    gemini, groq, openai, openrouter,
};

const ALL_PROVIDERS: [ProviderKind; 6] = [
    ProviderKind::Gemini,
    ProviderKind::Groq,
    ProviderKind::OpenRouter,
    ProviderKind::DeepSeek,
    ProviderKind::OpenAi,
    ProviderKind::Anthropic,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueryComplexity {
    /// Pregunta corta / saludo / navegación rápida -> prioriza menor costo / tier gratis rápido.
    Simple,
    /// Consulta con herramientas del negocio -> prioriza Gemini / Groq / proveedor por defecto.
    ToolReasoning,
    /// Análisis comparativo profundo -> prioriza modelos más fuertes configurados.
    DeepAnalysis,
}

pub fn classify_query(user_text: &str) -> QueryComplexity {
    let lower = user_text.to_lowercase();
    let analytical = [
        "compar",
        "tendencia",
        "por qué",
        "porque",
        "analiz",
        "análisis",
        "analisis",
        "recomend",
        "rentab",
        "margen",
        "estrategia",
        "proyecc",
    ];
    if user_text.chars().count() > 140 || analytical.iter().any(|k| lower.contains(k)) {
        return QueryComplexity::DeepAnalysis;
    }
    let simple = [
        "hola",
        "buenas",
        "gracias",
        "ayuda",
        "qué puede",
        "que puede",
        "qué puedes",
        "que puedes",
    ];
    if user_text.chars().count() < 35 && simple.iter().any(|k| lower.contains(k)) {
        return QueryComplexity::Simple;
    }
    QueryComplexity::ToolReasoning
}

/// Orden de proveedores candidatos para esta consulta (solo incluye los que tienen API key).
pub fn candidate_order(cfg: &NexiConfig, complexity: QueryComplexity) -> Vec<ProviderKind> {
    let desired: [ProviderKind; 5] = match cfg.routing_mode.to_ascii_lowercase().as_str() {
        // Cadena 100% gratuita primero: Gemini (AI Studio) -> GroqCloud -> OpenRouter (:free)
        "free" => [
            ProviderKind::Gemini,
            ProviderKind::Groq,
            ProviderKind::OpenRouter,
            ProviderKind::DeepSeek,
            ProviderKind::OpenAi,
        ],
        "cost" => [
            ProviderKind::Groq,
            ProviderKind::DeepSeek,
            ProviderKind::Gemini,
            ProviderKind::OpenRouter,
            ProviderKind::OpenAi,
        ],
        "quality" => [
            ProviderKind::OpenAi,
            ProviderKind::Gemini,
            ProviderKind::Groq,
            ProviderKind::DeepSeek,
            ProviderKind::OpenRouter,
        ],
        _ => match complexity {
            QueryComplexity::Simple => [
                ProviderKind::Groq,
                ProviderKind::DeepSeek,
                cfg.default_provider,
                ProviderKind::Gemini,
                ProviderKind::OpenRouter,
            ],
            QueryComplexity::ToolReasoning => [
                cfg.default_provider,
                ProviderKind::Gemini,
                ProviderKind::Groq,
                ProviderKind::DeepSeek,
                ProviderKind::OpenRouter,
            ],
            QueryComplexity::DeepAnalysis => [
                ProviderKind::OpenAi,
                cfg.default_provider,
                ProviderKind::Gemini,
                ProviderKind::Groq,
                ProviderKind::DeepSeek,
            ],
        },
    };

    let mut out = Vec::with_capacity(ALL_PROVIDERS.len());
    for kind in desired.into_iter().chain(ALL_PROVIDERS) {
        if cfg.endpoint(kind).is_some() && !out.contains(&kind) {
            out.push(kind);
        }
    }
    out
}

/// Ejecuta un turno probando el proveedor seleccionado y haciendo fallback si falla por red/5xx/429.
pub async fn complete_with_fallback(
    http: &reqwest::Client,
    cfg: &NexiConfig,
    complexity: QueryComplexity,
    pinned: Option<ProviderKind>,
    system: &str,
    messages: &[TurnMessage],
    tools: &[ToolSpec],
) -> Result<ProviderOutput, ProviderError> {
    let mut order = candidate_order(cfg, complexity);
    if let Some(p) = pinned
        && cfg.endpoint(p).is_some()
    {
        order.retain(|k| *k != p);
        order.insert(0, p);
    }

    let mut last_err = ProviderError::Network("sin proveedores configurados".into());
    for kind in order.iter().copied().chain(order.iter().copied()) {
        let Some(ep) = cfg.endpoint(kind) else {
            continue;
        };
        let res = match kind {
            ProviderKind::Gemini => gemini::complete(http, ep, system, messages, tools).await,
            ProviderKind::Groq => groq::complete(http, ep, system, messages, tools).await,
            ProviderKind::OpenRouter => {
                openrouter::complete(http, ep, system, messages, tools).await
            }
            ProviderKind::DeepSeek => deepseek::complete(http, ep, system, messages, tools).await,
            ProviderKind::Anthropic => {
                openai::complete_openai_compatible(
                    http,
                    ep,
                    "/v1/chat/completions",
                    kind,
                    system,
                    messages,
                    tools,
                )
                .await
            }
            ProviderKind::OpenAi => openai::complete(http, ep, system, messages, tools).await,
        };
        match res {
            Ok(output) => return Ok(output),
            Err(err) => {
                tracing::warn!(
                    provider = kind.as_str(),
                    "nexi: fallo en proveedor, intentando fallback"
                );
                last_err = err;
            }
        }
    }
    Err(last_err)
}
