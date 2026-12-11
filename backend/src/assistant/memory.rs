//! Memory Engine: recupera y actualiza resúmenes temáticos de conversaciones
//! largas en PostgreSQL sin cachear cifras comerciales como fuente de verdad.

use sqlx::PgPool;
use uuid::Uuid;

use super::conversation::StoredMessage;
use crate::auth::Claims;
use crate::error::ApiError;
use crate::tenancy;

/// A partir de cuántos mensajes se resume la parte antigua de la conversación.
pub const RECENT_WINDOW: usize = 10;
const SUMMARY_TRIGGER: usize = 12;

pub async fn load_summary(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
) -> Result<Option<String>, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    let summary: Option<String> = sqlx::query_scalar(
        "select summary from public.nexi_memory_summaries
          where tenant_id = $1 and user_id = $2 and conversation_id = $3",
    )
    .bind(scope.tenant)
    .bind(scope.user)
    .bind(conversation_id)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(summary)
}

/// Si la conversación supera `SUMMARY_TRIGGER` mensajes, condensa los temas
/// preguntados en los turnos antiguos para conservar contexto sin inflar tokens.
pub async fn refresh_summary_if_needed(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Uuid,
    branch_id: Option<Uuid>,
    all_messages: &[StoredMessage],
) -> Result<(), ApiError> {
    if all_messages.len() < SUMMARY_TRIGGER {
        return Ok(());
    }
    let older_end = all_messages.len().saturating_sub(RECENT_WINDOW);
    let older = &all_messages[..older_end];
    let topics: Vec<String> = older
        .iter()
        .filter(|m| m.role == "user")
        .map(|m| {
            let line: String = m.content.lines().next().unwrap_or("").chars().take(90).collect();
            format!("- {}", line.trim())
        })
        .collect();
    if topics.is_empty() {
        return Ok(());
    }

    let mut summary = format!(
        "Temas consultados anteriormente en esta conversación:\n{}",
        topics.join("\n")
    );
    if summary.chars().count() > 2000 {
        summary = summary.chars().take(2000).collect();
    }
    let last_source_id = older.last().map(|m| m.id);

    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    sqlx::query(
        "insert into public.nexi_memory_summaries
            (tenant_id, user_id, branch_id, conversation_id, summary, source_message_id, updated_at)
         values ($1, $2, $3, $4, $5, $6, now())
         on conflict (tenant_id, user_id, conversation_id) do update
            set summary = excluded.summary,
                source_message_id = excluded.source_message_id,
                updated_at = now()",
    )
    .bind(scope.tenant)
    .bind(scope.user)
    .bind(branch_id)
    .bind(conversation_id)
    .bind(&summary)
    .bind(last_source_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}
