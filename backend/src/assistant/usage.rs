//! Usage Monitor: registra ejecuciones de herramientas, latencias, errores y
//! controla límites diarios de consumo de tokens por negocio.

use axum::http::StatusCode;
use serde::Serialize;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::{self, ApiError};
use crate::tenancy;

#[derive(Debug, Serialize, serde::Deserialize)]
pub struct NexiUsageStats {
    pub messages_today: i64,
    pub tokens_today: i64,
    pub daily_token_limit: i64,
    pub avg_latency_ms: i64,
    pub tool_runs_today: i64,
    pub tool_errors_today: i64,
}

/// Verifica que el usuario/negocio no haya superado el presupuesto diario configurado.
pub async fn check_daily_budget(
    pool: &PgPool,
    claims: &Claims,
    daily_limit: i64,
) -> Result<(), ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    let used_today: i64 = sqlx::query_scalar(
        "select coalesce(sum(prompt_tokens + completion_tokens), 0)::bigint
           from public.nexi_messages
          where tenant_id = $1
            and created_at >= date_trunc('day', now())",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;

    if used_today >= daily_limit {
        return Err(error::coded(
            StatusCode::TOO_MANY_REQUESTS,
            "nexi_daily_budget_exceeded",
            "Se alcanzó el límite diario de consultas de NEXI para este negocio.",
            None,
        ));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn record_tool_run(
    pool: &PgPool,
    claims: &Claims,
    conversation_id: Option<Uuid>,
    tool_name: &str,
    specialist: &str,
    status: &str,
    duration_ms: i32,
    error_code: Option<&str>,
) {
    let Ok((scope, mut tx)) = tenancy::begin(pool, claims).await else {
        return;
    };
    let _ = sqlx::query(
        "insert into public.nexi_tool_runs
            (tenant_id, conversation_id, user_id, tool_name, specialist, status, duration_ms, error_code)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(scope.tenant)
    .bind(conversation_id)
    .bind(scope.user)
    .bind(tool_name)
    .bind(specialist)
    .bind(status)
    .bind(duration_ms.max(0))
    .bind(error_code)
    .execute(&mut *tx)
    .await;
    let _ = tx.commit().await;
}

pub async fn get_usage_stats(
    pool: &PgPool,
    claims: &Claims,
    daily_token_limit: i64,
) -> Result<NexiUsageStats, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("nexi:use")?;

    let (messages_today, tokens_today, avg_latency_ms): (i64, i64, i64) = sqlx::query_as(
        "select count(*)::bigint,
                coalesce(sum(prompt_tokens + completion_tokens), 0)::bigint,
                coalesce(avg(latency_ms), 0)::bigint
           from public.nexi_messages
          where tenant_id = $1
            and role = 'assistant'
            and created_at >= date_trunc('day', now())",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;

    let (tool_runs_today, tool_errors_today): (i64, i64) = sqlx::query_as(
        "select count(*)::bigint,
                coalesce(sum(case when status <> 'OK' then 1 else 0 end), 0)::bigint
           from public.nexi_tool_runs
          where tenant_id = $1
            and created_at >= date_trunc('day', now())",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(NexiUsageStats {
        messages_today,
        tokens_today,
        daily_token_limit,
        avg_latency_ms,
        tool_runs_today,
        tool_errors_today,
    })
}
