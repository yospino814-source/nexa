//! Conversation Manager: persistencia de conversaciones y mensajes en PostgreSQL
//! bajo RLS estricto (`tenant_id` + `user_id` + `branch_id`).

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::assistant::providers::TokenUsage;
use crate::auth::Claims;
use crate::error::{ApiError, DomainError, validation};
use crate::tenancy;

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct ConversationSummary {
    pub id: Uuid,
    pub branch_id: Option<Uuid>,
    pub channel: String,
    pub title: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub last_message_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct StoredMessage {
    pub id: Uuid,
    pub conversation_id: Uuid,
    pub role: String,
    pub content: String,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub prompt_tokens: i32,
    pub completion_tokens: i32,
    pub latency_ms: Option<i32>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateConversationReq {
    pub branch_id: Option<Uuid>,
    pub channel: Option<String>,
    pub title: Option<String>,
}

pub fn auto_title(first_message: &str) -> String {
    let clean: String = first_message
        .lines()
        .next()
        .unwrap_or("Nueva consulta")
        .trim()
        .chars()
        .take(70)
        .collect();
    if clean.is_empty() {
        "Nueva consulta".to_string()
    } else {
        clean
    }
}

pub async fn create_conversation(
    pool: &PgPool,
    claims: &Claims,
    req: CreateConversationReq,
) -> Result<ConversationSummary, ApiError> {
    let (scope, mut tx) = if let Some(bid) = req.branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };
    scope.require_permission("nexi:use")?;

    let channel = req.channel.unwrap_or_else(|| "POS".to_string());
    if !matches!(channel.as_str(), "POS" | "WEB" | "WHATSAPP") {
        return Err(validation("channel debe ser POS, WEB o WHATSAPP"));
    }
    let title = req
        .title
        .as_deref()
        .map(auto_title)
        .unwrap_or_else(|| "Nueva consulta".to_string());

    let row = sqlx::query_as::<_, ConversationSummary>(
        "insert into public.nexi_conversations (tenant_id, branch_id, user_id, channel, title)
         values ($1, $2, $3, $4, $5)
         returning id, branch_id, channel, title, status, created_at, updated_at, last_message_at",
    )
    .bind(scope.tenant)
    .bind(scope.branch)
    .bind(scope.user)
    .bind(&channel)
    .bind(&title)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(row)
}

pub async fn list_conversations(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    channel: Option<&str>,
) -> Result<Vec<ConversationSummary>, ApiError> {
    let (scope, mut tx) = if let Some(bid) = branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };
    scope.require_permission("nexi:history")?;

    let rows = sqlx::query_as::<_, ConversationSummary>(
        "select id, branch_id, channel, title, status, created_at, updated_at, last_message_at
           from public.nexi_conversations
          where user_id = $1
            and status = 'ACTIVE'
            and ($2::uuid is null or branch_id is null or branch_id = $2)
            and ($3::text is null or channel = $3)
          order by last_message_at desc
          limit 50",
    )
    .bind(scope.user)
    .bind(branch_id)
    .bind(channel)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(rows)
}

pub async fn get_conversation(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
) -> Result<ConversationSummary, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:history")?;

    let row = sqlx::query_as::<_, ConversationSummary>(
        "select id, branch_id, channel, title, status, created_at, updated_at, last_message_at
           from public.nexi_conversations
          where id = $1 and user_id = $2",
    )
    .bind(conversation_id)
    .bind(scope.user)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Domain(DomainError::NotFound))?;

    tx.commit().await?;
    Ok(row)
}

pub async fn list_messages(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
    limit: i64,
) -> Result<Vec<StoredMessage>, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:history")?;

    // Verificar pertenencia de la conversación bajo RLS.
    let exists: Option<Uuid> = sqlx::query_scalar(
        "select id from public.nexi_conversations where id = $1 and user_id = $2",
    )
    .bind(conversation_id)
    .bind(scope.user)
    .fetch_optional(&mut *tx)
    .await?;
    if exists.is_none() {
        return Err(ApiError::Domain(DomainError::NotFound));
    }

    let mut rows = sqlx::query_as::<_, StoredMessage>(
        "select id, conversation_id, role, content, provider, model,
                prompt_tokens, completion_tokens, latency_ms, created_at
           from public.nexi_messages
          where conversation_id = $1
          order by created_at desc
          limit $2",
    )
    .bind(conversation_id)
    .bind(limit.clamp(1, 200))
    .fetch_all(&mut *tx)
    .await?;
    rows.reverse();

    tx.commit().await?;
    Ok(rows)
}

pub async fn archive_conversation(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
) -> Result<ConversationSummary, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:history")?;

    let row = sqlx::query_as::<_, ConversationSummary>(
        "update public.nexi_conversations
            set status = 'ARCHIVED', updated_at = now()
          where id = $1 and user_id = $2
         returning id, branch_id, channel, title, status, created_at, updated_at, last_message_at",
    )
    .bind(conversation_id)
    .bind(scope.user)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Domain(DomainError::NotFound))?;

    tx.commit().await?;
    Ok(row)
}

/// Si existe una respuesta previa para el mismo `idempotency_key`, devuelve el par `(user_msg, assistant_msg)`.
pub async fn find_idempotent_reply(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
    idempotency_key: &str,
) -> Result<Option<(StoredMessage, StoredMessage)>, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:use")?;

    let user_msg = sqlx::query_as::<_, StoredMessage>(
        "select id, conversation_id, role, content, provider, model,
                prompt_tokens, completion_tokens, latency_ms, created_at
           from public.nexi_messages
          where conversation_id = $1 and idempotency_key = $2 and role = 'user'",
    )
    .bind(conversation_id)
    .bind(idempotency_key)
    .fetch_optional(&mut *tx)
    .await?;

    let Some(u) = user_msg else {
        tx.commit().await?;
        return Ok(None);
    };

    let assistant_msg = sqlx::query_as::<_, StoredMessage>(
        "select id, conversation_id, role, content, provider, model,
                prompt_tokens, completion_tokens, latency_ms, created_at
           from public.nexi_messages
          where conversation_id = $1 and role = 'assistant' and created_at >= $2
          order by created_at asc
          limit 1",
    )
    .bind(conversation_id)
    .bind(u.created_at)
    .fetch_optional(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(assistant_msg.map(|a| (u, a)))
}

#[allow(clippy::too_many_arguments)]
pub async fn append_exchange(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
    user_text: &str,
    assistant_text: &str,
    provider: Option<&str>,
    model: Option<&str>,
    usage: TokenUsage,
    latency_ms: i32,
    idempotency_key: Option<&str>,
    external_message_id: Option<&str>,
) -> Result<(StoredMessage, StoredMessage), ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:use")?;

    let cur_title: Option<String> = sqlx::query_scalar(
        "select title from public.nexi_conversations where id = $1 and user_id = $2 for update",
    )
    .bind(conversation_id)
    .bind(scope.user)
    .fetch_optional(&mut *tx)
    .await?;
    let Some(title) = cur_title else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    let user_row = sqlx::query_as::<_, StoredMessage>(
        "insert into public.nexi_messages
            (tenant_id, conversation_id, role, content, idempotency_key, external_message_id)
         values ($1, $2, 'user', $3, $4, $5)
         returning id, conversation_id, role, content, provider, model,
                   prompt_tokens, completion_tokens, latency_ms, created_at",
    )
    .bind(scope.tenant)
    .bind(conversation_id)
    .bind(user_text)
    .bind(idempotency_key)
    .bind(external_message_id)
    .fetch_one(&mut *tx)
    .await?;

    let usage_json: Value = json!({
        "prompt_tokens": usage.prompt_tokens,
        "completion_tokens": usage.completion_tokens,
        "total_tokens": usage.total_tokens,
    });

    let assistant_row = sqlx::query_as::<_, StoredMessage>(
        "insert into public.nexi_messages
            (tenant_id, conversation_id, role, content, provider, model,
             token_usage, prompt_tokens, completion_tokens, latency_ms)
         values ($1, $2, 'assistant', $3, $4, $5, $6, $7, $8, $9)
         returning id, conversation_id, role, content, provider, model,
                   prompt_tokens, completion_tokens, latency_ms, created_at",
    )
    .bind(scope.tenant)
    .bind(conversation_id)
    .bind(assistant_text)
    .bind(provider)
    .bind(model)
    .bind(usage_json)
    .bind(usage.prompt_tokens as i32)
    .bind(usage.completion_tokens as i32)
    .bind(latency_ms)
    .fetch_one(&mut *tx)
    .await?;

    let new_title = if title == "Nueva consulta" {
        auto_title(user_text)
    } else {
        title
    };

    sqlx::query(
        "update public.nexi_conversations
            set title = $2, updated_at = now(), last_message_at = now()
          where id = $1",
    )
    .bind(conversation_id)
    .bind(&new_title)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((user_row, assistant_row))
}
