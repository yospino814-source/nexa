//! API HTTP de NEXI Assistant 1.0:
//! - `POST /v1/assistant/chat` (compatible hacia atrás con el frontend)
//! - CRUD de conversaciones y envío de mensajes con idempotencia
//! - Vinculación/revocación de WhatsApp administrativo
//! - Métricas de consumo y resumen diario de solo lectura para n8n

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use uuid::Uuid;

use super::context;
use super::conversation::{self, ConversationSummary, CreateConversationReq, StoredMessage};
use super::graph::{self, BusinessGraphSnapshot};
use super::orchestrator;
use super::providers::{NexiConfig, TurnMessage};
use super::usage::{self, NexiUsageStats};
use crate::AppState;
use crate::auth::{AuthUser, Claims};
use crate::error::{self, ApiError, DomainError};
use crate::reports::dashboard;
use crate::routes::{Body, Path, Query};
use crate::tenancy;
use crate::whatsapp::cloud;
use crate::whatsapp::engine::Reply;

type ApiResult<T> = Result<T, ApiError>;

const CHAT_LIMIT_PER_MINUTE: u32 = 20;
type ChatRateEntries = HashMap<(Uuid, Uuid), (Instant, u32)>;
static CHAT_RATE: OnceLock<Mutex<ChatRateEntries>> = OnceLock::new();

pub(super) fn check_chat_rate(tenant: Uuid, user: Uuid) -> ApiResult<()> {
    let limiter = CHAT_RATE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut entries = limiter
        .lock()
        .map_err(|_| ApiError::Internal(anyhow::anyhow!("chat limiter poisoned")))?;
    let now = Instant::now();
    entries.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(60));
    let entry = entries.entry((tenant, user)).or_insert((now, 0));
    if entry.1 >= CHAT_LIMIT_PER_MINUTE {
        return Err(error::coded(
            StatusCode::TOO_MANY_REQUESTS,
            "NEXI_RATE_LIMIT",
            "Ha alcanzado el límite de 20 mensajes por minuto. Inténtelo de nuevo en un momento.",
            None,
        ));
    }
    entry.1 += 1;
    Ok(())
}

pub fn router() -> Router<AppState> {
    let core = if let Some(remote) = super::remote::Remote::configured() {
        remote.routes()
    } else {
        Router::new()
            .route("/v1/assistant/chat", post(legacy_chat))
            .route(
                "/v1/assistant/conversations",
                get(list_conversations).post(create_conversation),
            )
            .route("/v1/assistant/conversations/{id}", get(get_conversation))
            .route(
                "/v1/assistant/conversations/{id}/messages",
                get(list_messages).post(send_message),
            )
            .route(
                "/v1/assistant/conversations/{id}/archive",
                post(archive_conversation),
            )
            .route("/v1/assistant/usage", get(get_usage))
            .route("/v1/assistant/graph", get(get_business_graph))
            .route("/v1/assistant/graph/refresh", post(refresh_business_graph))
    };
    core.route("/v1/nexi/connector", get(super::remote::connector))
        .route("/v1/assistant/digest", get(get_daily_digest))
        .route(
            "/v1/assistant/channels/whatsapp",
            get(list_whatsapp_links).post(link_whatsapp_phone),
        )
        .route(
            "/v1/assistant/channels/whatsapp/{id}",
            delete(revoke_whatsapp_link),
        )
        .route(
            "/v1/assistant/channels/whatsapp/{id}/verify",
            post(verify_whatsapp_phone),
        )
}

// ------------------------------------------------------------------ Endpoint compatible /chat

#[derive(Debug, Deserialize)]
pub struct LegacyChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct LegacyChatReq {
    pub messages: Vec<LegacyChatMessage>,
    pub branch_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct LegacyChatResp {
    pub reply: String,
    pub provider: Option<String>,
    pub model: Option<String>,
}

async fn legacy_chat(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<LegacyChatReq>,
) -> ApiResult<Json<LegacyChatResp>> {
    if req.messages.is_empty() || req.messages.len() > 20 {
        return Err(error::validation(
            "messages debe tener entre 1 y 20 elementos",
        ));
    }
    if req.messages.first().map(|m| m.role.as_str()) != Some("user")
        || req.messages.last().map(|m| m.role.as_str()) != Some("user")
    {
        return Err(error::validation(
            "El primer y el último mensaje deben ser del usuario",
        ));
    }

    let mut turns = Vec::with_capacity(req.messages.len());
    for m in &req.messages {
        let len = m.content.chars().count();
        if len == 0 || len > 4000 {
            return Err(error::validation(
                "Cada mensaje debe tener entre 1 y 4000 caracteres",
            ));
        }
        match m.role.as_str() {
            "user" => turns.push(TurnMessage::User(m.content.clone())),
            "assistant" => turns.push(TurnMessage::AssistantText(m.content.clone())),
            _ => return Err(error::validation("role debe ser user o assistant")),
        }
    }

    let cfg = NexiConfig::from_env();
    let ctx =
        context::resolve_context(&state.pool, &user.claims, req.branch_id, "nexi:use").await?;
    check_chat_rate(ctx.scope.tenant, ctx.scope.user)?;
    let latest = req
        .messages
        .last()
        .map(|m| m.content.as_str())
        .unwrap_or("");

    let res = orchestrator::run_reasoning_loop(
        &state.pool,
        &cfg,
        &ctx,
        &user.claims,
        None,
        None,
        turns,
        latest,
    )
    .await?;

    Ok(Json(LegacyChatResp {
        reply: res.reply,
        provider: res.provider,
        model: res.model,
    }))
}

// ------------------------------------------------------------------ Conversaciones persistentes

#[derive(Deserialize)]
struct ListConvsQuery {
    branch_id: Option<Uuid>,
    channel: Option<String>,
}

async fn create_conversation(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<CreateConversationReq>,
) -> ApiResult<(StatusCode, Json<ConversationSummary>)> {
    let conv = conversation::create_conversation(&state.pool, &user.claims, req).await?;
    Ok((StatusCode::CREATED, Json(conv)))
}

async fn list_conversations(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<ListConvsQuery>,
) -> ApiResult<Json<Vec<ConversationSummary>>> {
    let list = conversation::list_conversations(
        &state.pool,
        &user.claims,
        q.branch_id,
        q.channel.as_deref(),
    )
    .await?;
    Ok(Json(list))
}

async fn get_conversation(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ConversationSummary>> {
    let conv = conversation::get_conversation(&state.pool, &user.claims, id).await?;
    Ok(Json(conv))
}

#[derive(Deserialize)]
struct MessagesQuery {
    limit: Option<i64>,
}

async fn list_messages(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<MessagesQuery>,
) -> ApiResult<Json<Vec<StoredMessage>>> {
    let msgs =
        conversation::list_messages(&state.pool, &user.claims, id, q.limit.unwrap_or(100)).await?;
    Ok(Json(msgs))
}

#[derive(Debug, Deserialize)]
pub struct SendMessageReq {
    pub content: String,
    pub branch_id: Option<Uuid>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SendMessageResp {
    pub user_message: StoredMessage,
    pub assistant_message: StoredMessage,
}

async fn send_message(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<SendMessageReq>,
) -> ApiResult<Json<SendMessageResp>> {
    let (scope, tx) = if let Some(branch_id) = req.branch_id {
        tenancy::begin_in_branch(&state.pool, &user.claims, branch_id).await?
    } else {
        tenancy::begin(&state.pool, &user.claims).await?
    };
    scope.require_permission("nexi:use")?;
    check_chat_rate(scope.tenant, scope.user)?;
    tx.commit().await?;
    let cfg = NexiConfig::from_env();
    let (user_message, assistant_message) = orchestrator::send_in_conversation(
        &state.pool,
        &cfg,
        &user.claims,
        id,
        req.branch_id,
        &req.content,
        req.idempotency_key.as_deref(),
        None,
    )
    .await?;
    Ok(Json(SendMessageResp {
        user_message,
        assistant_message,
    }))
}

async fn archive_conversation(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<ConversationSummary>> {
    let conv = conversation::archive_conversation(&state.pool, &user.claims, id).await?;
    Ok(Json(conv))
}

// ------------------------------------------------------------------ WhatsApp administrativo

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct ChannelIdentityItem {
    pub id: Uuid,
    pub channel: String,
    pub external_identity: String,
    pub verified_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct LinkWhatsappReq {
    pub phone: String,
}

async fn list_whatsapp_links(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<ChannelIdentityItem>>> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require_permission("nexi:use")?;

    let rows = sqlx::query_as::<_, ChannelIdentityItem>(
        "select id, channel, external_identity, verified_at, created_at
           from public.nexi_channel_identities
          where user_id = $1 and revoked_at is null
          order by created_at desc",
    )
    .bind(scope.user)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(rows))
}

async fn link_whatsapp_phone(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<LinkWhatsappReq>,
) -> ApiResult<(StatusCode, Json<ChannelIdentityItem>)> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require_permission("nexi:use")?;

    let digits: String = req.phone.chars().filter(char::is_ascii_digit).collect();
    if !(8..=15).contains(&digits.len()) {
        return Err(error::validation(
            "El número de WhatsApp debe incluir indicativo de país (8 a 15 dígitos, ej. 573001234567).",
        ));
    }

    let random = Uuid::new_v4();
    let bytes = random.as_bytes();
    let code = format!(
        "{:06}",
        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) % 1_000_000
    );
    let id = Uuid::new_v4();
    let code_hash = otp_hash(id, &code);
    let row = sqlx::query_as::<_, ChannelIdentityItem>(
        "insert into public.nexi_channel_identities
            (id, tenant_id, user_id, channel, external_identity, verified_at,
             verification_code_hash, verification_expires_at)
         values ($1, $2, $3, 'WHATSAPP', $4, null, $5, now() + interval '10 minutes')
         returning id, channel, external_identity, verified_at, created_at",
    )
    .bind(id)
    .bind(scope.tenant)
    .bind(scope.user)
    .bind(&digits)
    .bind(code_hash)
    .fetch_one(&mut *tx)
    .await?;

    let phone_number_id: Option<String> = sqlx::query_scalar(
        "select phone_number_id from public.whatsapp_bots
          where tenant_id = $1 and active and ($2::uuid is null or branch_id = $2)
          order by branch_id limit 1",
    )
    .bind(scope.tenant)
    .bind(scope.branch)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;
    if let (Some(env), Some(phone_number_id)) = (cloud::env(), phone_number_id) {
        if env.access_token.is_some() {
            cloud::send_all(
                env,
                &phone_number_id,
                &digits,
                &[Reply::Text(format!(
                    "Su código de verificación de NEXI es {code}. Vence en 10 minutos."
                ))],
            )
            .await;
        } else {
            tracing::warn!("WhatsApp sin token de envío: código de verificación no enviado");
        }
    } else {
        tracing::warn!("WhatsApp no configurado para esta sede: código de verificación no enviado");
    }
    Ok((StatusCode::CREATED, Json(row)))
}

pub(super) fn otp_hash(id: Uuid, code: &str) -> String {
    format!("{:x}", Sha256::digest(format!("{id}:{code}").as_bytes()))
}

#[derive(Debug, Deserialize)]
pub struct VerifyWhatsappReq {
    pub code: String,
}

async fn verify_whatsapp_phone(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<VerifyWhatsappReq>,
) -> ApiResult<Json<ChannelIdentityItem>> {
    if req.code.len() != 6 || !req.code.bytes().all(|b| b.is_ascii_digit()) {
        return Err(error::validation("El código debe tener 6 dígitos."));
    }
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require_permission("nexi:use")?;
    let stored: Option<(String,)> = sqlx::query_as(
        "select verification_code_hash from public.nexi_channel_identities
          where id = $1 and user_id = $2 and revoked_at is null and verified_at is null
            and verification_expires_at > now() and verification_attempts < 5
          for update",
    )
    .bind(id)
    .bind(scope.user)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((stored_hash,)) = stored else {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "NEXI_OTP_INVALID",
            "El código venció, se agotaron los intentos o el vínculo no está pendiente.",
            None,
        ));
    };
    let expected = otp_hash(id, &req.code);
    let matches = stored_hash.len() == expected.len()
        && stored_hash
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !matches {
        sqlx::query("update public.nexi_channel_identities set verification_attempts = verification_attempts + 1 where id = $1 and user_id = $2")
            .bind(id).bind(scope.user).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "NEXI_OTP_INVALID",
            "Código incorrecto o vencido.",
            None,
        ));
    }
    let row = sqlx::query_as::<_, ChannelIdentityItem>(
        "update public.nexi_channel_identities
            set verified_at = now(), verification_code_hash = null, verification_expires_at = null
          where id = $1 and user_id = $2
          returning id, channel, external_identity, verified_at, created_at",
    )
    .bind(id)
    .bind(scope.user)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(row))
}

async fn revoke_whatsapp_link(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<StatusCode> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require_permission("nexi:use")?;

    let res = sqlx::query(
        "update public.nexi_channel_identities
            set revoked_at = now()
          where id = $1 and user_id = $2 and revoked_at is null",
    )
    .bind(id)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    if res.rows_affected() == 0 {
        return Err(ApiError::Domain(DomainError::NotFound));
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ------------------------------------------------------------------ Observabilidad y n8n

async fn get_usage(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<NexiUsageStats>> {
    let cfg = NexiConfig::from_env();
    let stats = usage::get_usage_stats(&state.pool, &user.claims, cfg.daily_token_limit).await?;
    Ok(Json(stats))
}

#[derive(Deserialize)]
struct DigestQuery {
    branch_id: Option<Uuid>,
}

#[derive(Serialize)]
struct DailyDigestResp {
    date: String,
    dashboard: dashboard::DashboardResponse,
    nexi_usage: NexiUsageStats,
}

/// Endpoint autenticado de solo lectura para flujos complementarios de n8n (`NEXI Daily Digest` / `Error Alerts`).
async fn get_daily_digest(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<DigestQuery>,
) -> ApiResult<Json<DailyDigestResp>> {
    let cfg = NexiConfig::from_env();
    let today = context::today_colombia();
    let dash = dashboard::get(
        &state.pool,
        &user.claims,
        dashboard::DashboardQuery {
            branch_id: q.branch_id,
            from: Some(today),
            to: Some(today),
        },
    )
    .await?;
    let nexi_usage = if let Some(remote) = super::remote::Remote::configured() {
        remote.usage(&state, &user.claims, q.branch_id).await?
    } else {
        usage::get_usage_stats(&state.pool, &user.claims, cfg.daily_token_limit).await?
    };
    Ok(Json(DailyDigestResp {
        date: today.to_string(),
        dashboard: dash,
        nexi_usage,
    }))
}

#[derive(Deserialize)]
struct GraphQuery {
    branch_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct RefreshGraphReq {
    branch_id: Option<Uuid>,
}

async fn get_business_graph(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<GraphQuery>,
) -> ApiResult<Json<BusinessGraphSnapshot>> {
    let snap = graph::get_or_refresh_graph(&state.pool, &user.claims, q.branch_id, false).await?;
    Ok(Json(snap))
}

async fn refresh_business_graph(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<RefreshGraphReq>,
) -> ApiResult<Json<BusinessGraphSnapshot>> {
    let snap = graph::get_or_refresh_graph(&state.pool, &user.claims, req.branch_id, true).await?;
    Ok(Json(snap))
}

// ------------------------------------------------------------------ Entrada de canal WhatsApp admin

pub async fn handle_whatsapp_inbound(
    pool: &PgPool,
    tenant_id: Uuid,
    branch_id: Uuid,
    admin_user_id: Uuid,
    wa_message_id: &str,
    body_text: &str,
) -> Result<Option<String>, ApiError> {
    let text = body_text.trim();
    if text.is_empty() {
        return Ok(None);
    }

    let claims = Claims {
        sub: admin_user_id,
        app_metadata: serde_json::json!({
            "tenant_id": tenant_id.to_string(),
            "branch_id": branch_id.to_string(),
        }),
    };

    // Deduplicación de reintentos del webhook de Meta sobre `nexi_messages.external_message_id`.
    {
        let (scope, mut tx) = tenancy::begin_in_branch(pool, &claims, branch_id).await?;
        if !scope.has_permission("nexi:use") {
            return Ok(None);
        }
        let dup: Option<Uuid> = sqlx::query_scalar(
            "select id from public.nexi_messages where tenant_id = $1 and external_message_id = $2",
        )
        .bind(scope.tenant)
        .bind(wa_message_id)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        if dup.is_some() {
            return Ok(None);
        }
    }

    // Reutilizar la conversación activa de WhatsApp del administrador o crear una nueva.
    let convs =
        conversation::list_conversations(pool, &claims, Some(branch_id), Some("WHATSAPP")).await?;
    let conv_id = if let Some(c) = convs.first() {
        c.id
    } else {
        conversation::create_conversation(
            pool,
            &claims,
            CreateConversationReq {
                branch_id: Some(branch_id),
                channel: Some("WHATSAPP".into()),
                title: Some("Consultas por WhatsApp".into()),
            },
        )
        .await?
        .id
    };

    let cfg = NexiConfig::from_env();
    let (_, assistant_msg) = orchestrator::send_in_conversation(
        pool,
        &cfg,
        &claims,
        conv_id,
        Some(branch_id),
        text,
        None,
        Some(wa_message_id),
    )
    .await?;

    Ok(Some(assistant_msg.content))
}
