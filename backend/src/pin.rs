use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::{self, ApiError, DomainError};
use crate::tenancy::{self, Scope};

type Tx<'a> = Transaction<'a, Postgres>;

#[derive(Debug, Deserialize)]
pub struct SetPinRequest {
    pub pin: String,
    #[serde(default)]
    pub current_pin: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct PinAuthorizationDto {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub order_id: Option<Uuid>,
    pub requested_by: Uuid,
    pub requested_by_name: String,
    pub authorized_by: Uuid,
    pub authorized_by_name: String,
    pub kind: String,
    pub amount: Decimal,
    pub detail: serde_json::Value,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Default)]
pub struct PinAuthorizationFilter {
    pub branch_id: Option<Uuid>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
}

fn is_valid_pin_format(pin: &str) -> bool {
    (4..=6).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit())
}

fn hash_pin(pin: &str) -> Result<String, ApiError> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("salt error: {e}")))?;
    Argon2::default()
        .hash_password(pin.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("hash error: {e}")))
}

fn verify_pin_hash(pin: &str, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(pin.as_bytes(), &parsed)
        .is_ok()
}

/// PUT /v1/me/pin — Solo DUENO.
pub async fn set_owner_pin(
    pool: &PgPool,
    claims: &Claims,
    req: SetPinRequest,
) -> Result<(), ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    if scope.role != "DUENO" {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    if !is_valid_pin_format(&req.pin) {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "PIN_INVALID_FORMAT",
            "El PIN tiene entre 4 y 6 números.",
            None,
        ));
    }

    let existing_hash: Option<String> = sqlx::query_scalar("select private.get_user_pin_hash($1)")
        .bind(scope.user)
        .fetch_one(&mut *tx)
        .await?;

    if let Some(curr_hash) = existing_hash {
        let curr_pin = req.current_pin.as_deref().unwrap_or("");
        if curr_pin.is_empty() || !verify_pin_hash(curr_pin, &curr_hash) {
            return Err(error::coded(
                StatusCode::FORBIDDEN,
                "PIN_WRONG",
                "El PIN actual no es correcto.",
                None,
            ));
        }
    }

    let new_hash = hash_pin(&req.pin)?;

    sqlx::query("select private.upsert_user_pin($1, $2, $3)")
        .bind(scope.user)
        .bind(scope.tenant)
        .bind(&new_hash)
        .execute(&mut *tx)
        .await?;

    crate::audit::record_tx(
        &mut tx,
        &scope,
        "PIN_CHANGED",
        "user_pins",
        scope.user,
        None,
        Some(serde_json::json!({ "updated": true })),
        None,
    )
    .await?;

    tx.commit().await?;
    Ok(())
}

/// Verifica el PIN de algún dueño del negocio usando una transacción de sistema
/// independiente para que los intentos fallidos persistan aunque la venta falle.
pub async fn verify_owner_pin(
    pool: &PgPool,
    scope: &Scope,
    requested_by: Uuid,
    pin: &str,
) -> Result<Uuid, ApiError> {
    let mut tx = crate::db::begin_system_tx(pool, scope.tenant, scope.branch).await?;

    let failure: Option<(i32, Option<DateTime<Utc>>)> =
        sqlx::query_as("select failed, locked_until from private.get_pin_failure($1)")
            .bind(requested_by)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some((_failed, Some(locked_until))) = failure
        && locked_until > Utc::now()
    {
        return Err(error::coded(
            StatusCode::TOO_MANY_REQUESTS,
            "PIN_LOCKED",
            "Demasiados intentos. Probá de nuevo en 15 minutos.",
            None,
        ));
    }

    let owner_hashes: Vec<(Uuid, String)> =
        sqlx::query_as("select user_id, pin_hash from private.list_owner_pin_hashes($1)")
            .bind(scope.tenant)
            .fetch_all(&mut *tx)
            .await?;

    if owner_hashes.is_empty() {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "PIN_NOT_SET",
            "El dueño todavía no creó su PIN.",
            None,
        ));
    }

    if let Some((owner_id, _)) = owner_hashes
        .iter()
        .find(|(_, hash)| verify_pin_hash(pin, hash))
    {
        let owner_id = *owner_id;
        sqlx::query("select private.clear_pin_failure($1)")
            .bind(requested_by)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        return Ok(owner_id);
    }

    sqlx::query("select private.record_pin_failure($1, $2)")
        .bind(requested_by)
        .bind(scope.tenant)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Err(error::coded(
        StatusCode::FORBIDDEN,
        "PIN_WRONG",
        "El PIN no es correcto.",
        None,
    ))
}

#[allow(clippy::too_many_arguments)]
pub(crate) async fn record_authorization_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    branch_id: Uuid,
    order_id: Option<Uuid>,
    requested_by: Uuid,
    authorized_by: Uuid,
    amount: Decimal,
    detail: serde_json::Value,
) -> Result<Uuid, ApiError> {
    let auth_id: Uuid = sqlx::query_scalar(
        "select private.insert_pin_authorization($1, $2, $3, $4, $5, 'DESCUENTO', $6, $7)",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(order_id)
    .bind(requested_by)
    .bind(authorized_by)
    .bind(amount)
    .bind(&detail)
    .fetch_one(&mut **tx)
    .await?;

    crate::audit::record_tx(
        tx,
        scope,
        "DISCOUNT_PIN_AUTH",
        "pin_authorizations",
        auth_id,
        None,
        Some(serde_json::json!({
            "order_id": order_id,
            "requested_by": requested_by,
            "authorized_by": authorized_by,
            "amount": amount,
        })),
        None,
    )
    .await?;

    Ok(auth_id)
}

/// GET /v1/pin-authorizations?branch_id=&from=&to=
pub async fn list_pin_authorizations(
    pool: &PgPool,
    claims: &Claims,
    filter: PinAuthorizationFilter,
) -> Result<Vec<PinAuthorizationDto>, ApiError> {
    let (scope, mut tx) = match filter.branch_id {
        Some(bid) => tenancy::begin_in_branch(pool, claims, bid).await?,
        None => tenancy::begin(pool, claims).await?,
    };
    scope.require_permission("reports:read")?;

    let rows = sqlx::query_as::<_, PinAuthorizationDto>(
        "select pa.id,
                pa.branch_id,
                pa.order_id,
                pa.requested_by,
                coalesce(nullif(trim(req_u.full_name), ''), req_u.email, 'Usuario') as requested_by_name,
                pa.authorized_by,
                coalesce(nullif(trim(auth_u.full_name), ''), auth_u.email, 'Dueño') as authorized_by_name,
                pa.kind,
                pa.amount,
                pa.detail,
                pa.created_at
           from public.pin_authorizations pa
           join public.users req_u on req_u.id = pa.requested_by
           join public.users auth_u on auth_u.id = pa.authorized_by
          where pa.tenant_id = $1
            and ($2::uuid is null or pa.branch_id = $2)
            and ($3::timestamptz is null or pa.created_at >= $3)
            and ($4::timestamptz is null or pa.created_at <= $4)
          order by pa.created_at desc
          limit 200",
    )
    .bind(scope.tenant)
    .bind(filter.branch_id)
    .bind(filter.from)
    .bind(filter.to)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(rows)
}
