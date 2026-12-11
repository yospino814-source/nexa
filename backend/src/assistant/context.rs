//! Identity & Context: resuelve usuario, tenant, sucursal, permisos y fecha/hora
//! en la zona horaria de la sede (Colombia UTC-5 por defecto).

use chrono::{Duration as ChronoDuration, NaiveDate, Utc};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::ApiError;
use crate::tenancy::{self, Scope};

#[derive(Debug, Clone)]
pub struct NexiUserContext {
    pub scope: Scope,
    pub tenant_name: String,
    pub branch_name: Option<String>,
    pub user_name: String,
    pub today: NaiveDate,
}

/// Fecha actual en hora de Colombia (America/Bogota, UTC-5 sin horario de verano).
pub fn today_colombia() -> NaiveDate {
    (Utc::now() - ChronoDuration::hours(5)).date_naive()
}

pub async fn resolve_context(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    required_perm: &str,
) -> Result<NexiUserContext, ApiError> {
    let (scope, mut tx) = if let Some(bid) = branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };
    scope.require_permission(required_perm)?;

    let tenant_name: String =
        sqlx::query_scalar("select name from public.tenants where id = $1")
            .bind(scope.tenant)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or_else(|| "Negocio".to_string());

    let branch_name: Option<String> = if let Some(bid) = scope.branch {
        sqlx::query_scalar("select name from public.branches where id = $1")
            .bind(bid)
            .fetch_optional(&mut *tx)
            .await?
    } else {
        None
    };

    let user_name: String =
        sqlx::query_scalar("select full_name from public.users where id = $1")
            .bind(scope.user)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or_else(|| "Usuario".to_string());

    tx.commit().await?;

    Ok(NexiUserContext {
        scope,
        tenant_name,
        branch_name,
        user_name,
        today: today_colombia(),
    })
}
