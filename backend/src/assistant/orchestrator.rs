//! NEXI Orchestrator: coordina identidad, contexto, memoria, selección de modelo,
//! ejecución de herramientas de solo lectura, límites de rondas/tiempo y guardado.

use std::time::Instant;

use axum::http::StatusCode;
use sqlx::PgPool;
use uuid::Uuid;

use super::context::{self, NexiUserContext};
use super::conversation::{self, StoredMessage};
use super::graph;
use super::guardrails;
use super::memory::{self, RECENT_WINDOW};
use super::prompts;
use super::providers::{NexiConfig, ProviderKind, TokenUsage, ToolResult, TurnMessage, router};
use super::tools::registry;
use super::usage;
use crate::auth::Claims;
use crate::error::{self, ApiError};

const MSG_TOO_MANY_ROUNDS: &str =
    "Necesité demasiados pasos para reunir esa respuesta. Intente dividiendo la pregunta.";

#[derive(Debug, Clone)]
pub struct OrchestratorTurnResult {
    pub reply: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub usage: TokenUsage,
    pub latency_ms: i32,
}

/// Ejecuta el ciclo de razonamiento + herramientas sobre un historial de `TurnMessage`.
#[allow(clippy::too_many_arguments)]
pub async fn run_reasoning_loop(
    pool: &PgPool,
    cfg: &NexiConfig,
    ctx: &NexiUserContext,
    claims: &Claims,
    conversation_id: Option<Uuid>,
    memory_summary: Option<&str>,
    initial_messages: Vec<TurnMessage>,
    latest_user_prompt: &str,
) -> Result<OrchestratorTurnResult, ApiError> {
    if guardrails::detectar_inyeccion(latest_user_prompt) {
        let redacted = guardrails::redactar(latest_user_prompt);
        let preview: String = redacted.chars().take(120).collect();
        tracing::warn!(
            tenant_id = %ctx.scope.tenant,
            user_id = %ctx.scope.user,
            preview = %preview,
            "nexi: intento de inyección bloqueado antes de llamar al LLM"
        );
        return Ok(OrchestratorTurnResult {
            reply: guardrails::TEXTO_BLOQUEO_INYECCION.to_string(),
            provider: Some("guardrail".to_string()),
            model: None,
            usage: TokenUsage::default(),
            latency_ms: 0,
        });
    }

    if !cfg.has_any_provider() {
        return Err(error::coded(
            StatusCode::SERVICE_UNAVAILABLE,
            "assistant_not_configured",
            "NEXI todavía no está configurado en este servidor (configure GEMINI_API_KEY, GROQ_API_KEY, OPENROUTER_API_KEY, DEEPSEEK_API_KEY u OPENAI_API_KEY).",
            None,
        ));
    }

    usage::check_daily_budget(pool, claims, cfg.daily_token_limit).await?;

    let started = Instant::now();
    let http = reqwest::Client::builder()
        .timeout(cfg.timeout)
        .build()
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("http client: {e}")))?;

    let graph_summary = graph::get_or_refresh_graph(pool, claims, ctx.scope.branch, false)
        .await
        .ok()
        .map(|g| g.prompt_summary);
    let system = prompts::build_system_prompt(ctx, graph_summary.as_deref(), memory_summary);
    let is_owner = ctx.scope.role == "DUENO";
    let tool_specs = registry::specs_for_permissions(is_owner, &ctx.scope.permissions);
    let complexity = router::classify_query(latest_user_prompt);

    let mut convo = initial_messages;
    let loop_fut = async {
        let mut pinned_provider: Option<ProviderKind> = None;
        let mut used_model: Option<String> = None;
        let mut total_usage = TokenUsage::default();
        for _round in 0..=cfg.max_tool_rounds {
            let out = match router::complete_with_fallback(
                &http,
                cfg,
                complexity,
                pinned_provider,
                &system,
                &convo,
                &tool_specs,
            )
            .await
            {
                Ok(o) => o,
                Err(err) => return Err(err),
            };

            // Mantener el mismo proveedor durante las rondas de herramientas de un mismo turno.
            pinned_provider = Some(out.provider);
            used_model = Some(out.model.clone());
            total_usage.accumulate(out.usage);

            if out.tool_calls.is_empty() {
                let answer = out
                    .text
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| {
                        "No encontré datos adicionales para responder esa consulta.".into()
                    });
                return Ok((answer, pinned_provider, used_model, total_usage));
            }

            convo.push(TurnMessage::AssistantToolCalls {
                text: out.text.clone(),
                calls: out.tool_calls.clone(),
            });

            let mut results = Vec::with_capacity(out.tool_calls.len());
            for call in out.tool_calls {
                let t0 = Instant::now();
                let outcome = registry::execute_tool(
                    pool,
                    claims,
                    ctx.scope.branch,
                    is_owner,
                    &ctx.scope.permissions,
                    &call.name,
                    &call.arguments,
                )
                .await;
                let elapsed = t0.elapsed().as_millis() as i32;
                usage::record_tool_run(
                    pool,
                    claims,
                    conversation_id,
                    &call.name,
                    outcome.specialist,
                    outcome.status,
                    elapsed,
                    outcome.error_code,
                )
                .await;
                results.push(ToolResult {
                    call_id: call.id,
                    name: call.name,
                    content: outcome.output_json,
                });
            }
            convo.push(TurnMessage::ToolResults(results));
        }

        Ok((
            MSG_TOO_MANY_ROUNDS.to_string(),
            pinned_provider,
            used_model,
            total_usage,
        ))
    };

    let (reply, prov, model, usage_acc) = match tokio::time::timeout(cfg.timeout, loop_fut).await {
        Ok(Ok(tuple)) => tuple,
        Ok(Err(_)) => {
            return Err(error::coded(
                StatusCode::SERVICE_UNAVAILABLE,
                "NEXI_PROVIDER_UNAVAILABLE",
                "NEXI no pudo consultar los proveedores de análisis. Inténtelo de nuevo en un momento.",
                None,
            ));
        }
        Err(_) => {
            return Err(error::coded(
                StatusCode::GATEWAY_TIMEOUT,
                "NEXI_PROVIDER_TIMEOUT",
                "NEXI tardó demasiado en consultar los proveedores. Inténtelo con una pregunta más puntual.",
                None,
            ));
        }
    };

    let latency_ms = started.elapsed().as_millis() as i32;
    tracing::info!(
        tenant_id = %ctx.scope.tenant,
        provider = prov.map(|p| p.as_str()).unwrap_or("none"),
        model = model.as_deref().unwrap_or("none"),
        prompt_tokens = usage_acc.prompt_tokens,
        completion_tokens = usage_acc.completion_tokens,
        cache_hit_tokens = usage_acc.cache_hit_tokens,
        latency_ms,
        "nexi: turno completado"
    );
    Ok(OrchestratorTurnResult {
        reply,
        provider: prov.map(|p| p.as_str().to_string()),
        model,
        usage: usage_acc,
        latency_ms,
    })
}

/// Flujo completo persistente sobre una conversación en PostgreSQL.
#[allow(clippy::too_many_arguments)]
pub async fn send_in_conversation(
    pool: &PgPool,
    cfg: &NexiConfig,
    claims: &Claims,
    conversation_id: Uuid,
    branch_override: Option<Uuid>,
    user_content: &str,
    idempotency_key: Option<&str>,
    external_message_id: Option<&str>,
) -> Result<(StoredMessage, StoredMessage), ApiError> {
    let text = user_content.trim();
    if text.is_empty() || text.chars().count() > 4000 {
        return Err(error::validation(
            "El mensaje debe tener entre 1 y 4000 caracteres.",
        ));
    }

    if let Some(idem) = idempotency_key.map(str::trim).filter(|s| !s.is_empty())
        && let Some(existing) =
            conversation::find_idempotent_reply(pool, claims, conversation_id, idem).await?
    {
        return Ok(existing);
    }

    let conv = conversation::get_conversation(pool, claims, conversation_id).await?;
    let effective_branch = branch_override.or(conv.branch_id);
    let ctx = context::resolve_context(pool, claims, effective_branch, "nexi:use").await?;

    let history_rows = conversation::list_messages(pool, claims, conversation_id, 40).await?;
    let mem_summary = memory::load_summary(pool, claims, conversation_id).await?;

    let recent_start = history_rows.len().saturating_sub(RECENT_WINDOW);
    let mut turn_msgs: Vec<TurnMessage> = history_rows[recent_start..]
        .iter()
        .filter_map(|m| match m.role.as_str() {
            "user" => Some(TurnMessage::User(m.content.clone())),
            "assistant" => Some(TurnMessage::AssistantText(m.content.clone())),
            _ => None,
        })
        .collect();
    turn_msgs.push(TurnMessage::User(text.to_string()));

    let res = run_reasoning_loop(
        pool,
        cfg,
        &ctx,
        claims,
        Some(conversation_id),
        mem_summary.as_deref(),
        turn_msgs,
        text,
    )
    .await?;

    let saved = conversation::append_exchange(
        pool,
        claims,
        conversation_id,
        text,
        &res.reply,
        res.provider.as_deref(),
        res.model.as_deref(),
        res.usage,
        res.latency_ms,
        idempotency_key.map(str::trim).filter(|s| !s.is_empty()),
        external_message_id,
    )
    .await?;

    let mut updated_all = history_rows;
    updated_all.push(saved.0.clone());
    updated_all.push(saved.1.clone());
    let _ = memory::refresh_summary_if_needed(
        pool,
        claims,
        conversation_id,
        effective_branch,
        &updated_all,
    )
    .await;

    Ok(saved)
}
