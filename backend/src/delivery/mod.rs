//! Módulo de Domicilios P0 (MVP operativo).
//!
//! - Configuración por sede, zonas y tarifas (cálculo server-side).
//! - Domiciliarios, vehículos y control de turnos (ACTIVE / PAUSED / CLOSED).
//! - Entregas (`delivery_jobs`) con máquina de estados tipada, bloqueo optimista
//!   (`version`), idempotencia y bitácora append-only (`delivery_status_events`).
//! - Despacho manual y recomendación de domiciliarios disponibles por carga.
//! - Portal del domiciliario (`/v1/delivery/courier/me/jobs`) con aislamiento por usuario.
//! - Recaudo contraentrega (COD) y cierres de liquidación (`delivery_settlements`).

#[cfg(test)]
mod db_tests;
pub(crate) mod maps;
mod couriers;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, NaiveTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::AppState;
use crate::auth::AuthUser;
use crate::error::{ApiError, DomainError, state, validation};
use crate::routes::{Body, Path, Query};
use crate::tenancy;

type Tx<'a> = Transaction<'a, Postgres>;
type ApiResult<T> = Result<T, ApiError>;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/delivery/distance", post(maps::distance))
        .route("/v1/delivery/couriers/{id}/invite", post(couriers::invite))
        .route("/v1/delivery/accept", post(couriers::accept))
        .route("/v1/delivery/settings", get(get_settings).put(put_settings))
        .route("/v1/delivery/zones", get(list_zones).post(create_zone))
        .route("/v1/delivery/zones/{id}", put(update_zone))
        .route(
            "/v1/delivery/couriers",
            get(list_couriers).post(create_courier),
        )
        .route("/v1/delivery/couriers/{id}", put(update_courier))
        .route("/v1/delivery/couriers/{id}/shift", post(manage_shift))
        .route(
            "/v1/delivery/couriers/{id}/settlement-preview",
            get(settlement_preview),
        )
        .route("/v1/delivery/jobs", get(list_jobs).post(create_job))
        .route("/v1/delivery/jobs/{id}", get(get_job))
        .route("/v1/delivery/jobs/{id}/assign", post(assign_job))
        .route("/v1/delivery/jobs/{id}/transition", post(transition_job))
        .route("/v1/delivery/jobs/{id}/sale", post(register_sale))
        .route("/v1/delivery/jobs/{id}/cash", post(record_cash_movement))
        .route(
            "/v1/delivery/dispatch/recommendations",
            get(dispatch_recommendations),
        )
        .route("/v1/delivery/courier/me/jobs", get(courier_my_jobs))
        .route(
            "/v1/delivery/settlements",
            get(list_settlements).post(create_settlement),
        )
}

// ------------------------------------------------------------------ Máquina de estados

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum JobStatus {
    Created,
    WaitingForAssignment,
    Assigned,
    Accepted,
    PickedUp,
    InTransit,
    Arrived,
    Delivered,
    DeliveryFailed,
    Returning,
    ReturnedToStore,
    OnHold,
    Cancelled,
}

impl JobStatus {
    pub fn as_db(self) -> &'static str {
        match self {
            JobStatus::Created => "CREATED",
            JobStatus::WaitingForAssignment => "WAITING_FOR_ASSIGNMENT",
            JobStatus::Assigned => "ASSIGNED",
            JobStatus::Accepted => "ACCEPTED",
            JobStatus::PickedUp => "PICKED_UP",
            JobStatus::InTransit => "IN_TRANSIT",
            JobStatus::Arrived => "ARRIVED",
            JobStatus::Delivered => "DELIVERED",
            JobStatus::DeliveryFailed => "DELIVERY_FAILED",
            JobStatus::Returning => "RETURNING",
            JobStatus::ReturnedToStore => "RETURNED_TO_STORE",
            JobStatus::OnHold => "ON_HOLD",
            JobStatus::Cancelled => "CANCELLED",
        }
    }

    pub fn from_db(raw: &str) -> Option<Self> {
        Some(match raw {
            "CREATED" => JobStatus::Created,
            "WAITING_FOR_ASSIGNMENT" => JobStatus::WaitingForAssignment,
            "ASSIGNED" => JobStatus::Assigned,
            "ACCEPTED" => JobStatus::Accepted,
            "PICKED_UP" => JobStatus::PickedUp,
            "IN_TRANSIT" => JobStatus::InTransit,
            "ARRIVED" => JobStatus::Arrived,
            "DELIVERED" => JobStatus::Delivered,
            "DELIVERY_FAILED" => JobStatus::DeliveryFailed,
            "RETURNING" => JobStatus::Returning,
            "RETURNED_TO_STORE" => JobStatus::ReturnedToStore,
            "ON_HOLD" => JobStatus::OnHold,
            "CANCELLED" => JobStatus::Cancelled,
            _ => return None,
        })
    }

    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            JobStatus::Delivered | JobStatus::ReturnedToStore | JobStatus::Cancelled
        )
    }
}

pub fn can_transition(from: JobStatus, to: JobStatus) -> bool {
    use JobStatus::*;
    if from.is_terminal() {
        return false;
    }
    matches!(
        (from, to),
        (Created, WaitingForAssignment | OnHold | Cancelled)
            | (WaitingForAssignment, Assigned | OnHold | Cancelled)
            | (
                Assigned,
                Accepted | WaitingForAssignment | OnHold | Cancelled
            )
            | (
                Accepted,
                PickedUp | WaitingForAssignment | OnHold | Cancelled
            )
            | (
                PickedUp,
                InTransit | Arrived | Delivered | DeliveryFailed | Returning | OnHold
            )
            | (
                InTransit,
                Arrived | Delivered | DeliveryFailed | Returning | OnHold
            )
            | (Arrived, Delivered | DeliveryFailed | Returning | OnHold)
            | (
                DeliveryFailed,
                WaitingForAssignment | Returning | ReturnedToStore | Cancelled
            )
            | (Returning, ReturnedToStore)
            | (OnHold, WaitingForAssignment | Assigned | Cancelled)
    )
}

// ------------------------------------------------------------------ DTOs

#[derive(Deserialize)]
struct BranchQuery {
    branch_id: Uuid,
}

#[derive(Deserialize)]
struct JobsQuery {
    branch_id: Uuid,
    status: Option<String>,
    courier_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliverySettings {
    pub courier_pay: serde_json::Value,
    pub id: Uuid,
    pub branch_id: Uuid,
    pub enabled: bool,
    pub dispatch_mode: String,
    pub fleet_mode: String,
    pub require_proof: String,
    pub max_open_deliveries: i32,
    pub default_fee: Decimal,
    pub maps_origin: String,
    pub maps_daily_limit: i32,
    pub fee_mode: String,
    pub fee_per_km: Decimal,
    pub free_delivery_from: Option<Decimal>,
    pub opens_at: String,
    pub closes_at: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSettingsReq {
    pub courier_pay: Option<serde_json::Value>,
    pub branch_id: Uuid,
    pub enabled: Option<bool>,
    pub dispatch_mode: Option<String>,
    pub fleet_mode: Option<String>,
    pub require_proof: Option<String>,
    pub max_open_deliveries: Option<i32>,
    pub default_fee: Option<Decimal>,
    pub maps_origin: Option<String>,
    pub maps_daily_limit: Option<i32>,
    pub fee_mode: Option<String>,
    pub fee_per_km: Option<Decimal>,
    #[serde(default)]
    pub clear_free_delivery_from: bool,
    pub free_delivery_from: Option<Decimal>,
    pub opens_at: Option<String>,
    pub closes_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryZone {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub name: String,
    pub active: bool,
    pub priority: i32,
    pub fee: Decimal,
    pub min_order: Decimal,
    pub free_from: Option<Decimal>,
    pub eta_min: i32,
    pub eta_max: i32,
    pub neighborhoods: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateZoneReq {
    pub branch_id: Uuid,
    pub name: String,
    pub fee: Decimal,
    #[serde(default)]
    pub min_order: Decimal,
    pub free_from: Option<Decimal>,
    pub eta_min: Option<i32>,
    pub eta_max: Option<i32>,
    #[serde(default)]
    pub priority: Option<i32>,
    #[serde(default)]
    pub neighborhoods: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateZoneReq {
    #[serde(default)]
    pub clear_free_from: bool,
    pub branch_id: Uuid,
    pub name: Option<String>,
    pub active: Option<bool>,
    pub fee: Option<Decimal>,
    pub min_order: Option<Decimal>,
    pub free_from: Option<Decimal>,
    pub eta_min: Option<i32>,
    pub eta_max: Option<i32>,
    pub priority: Option<i32>,
    pub neighborhoods: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryCourier {
    pub courier_kind: String,
    pub document_type: Option<String>,
    pub document_last4: Option<String>,
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub display_name: String,
    pub phone: Option<String>,
    pub vehicle_type: String,
    pub vehicle_plate: Option<String>,
    pub commission_pct: Decimal,
    pub commission_fixed: Decimal,
    pub active: bool,
    pub allowed_branch_ids: Vec<Uuid>,
    pub shift_id: Option<Uuid>,
    pub shift_status: Option<String>,
    pub shift_started_at: Option<DateTime<Utc>>,
    pub active_jobs: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateCourierReq {
    pub courier_kind: Option<String>,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub document_last4: Option<String>,
    pub branch_id: Uuid,
    pub user_id: Option<Uuid>,
    pub display_name: String,
    pub phone: Option<String>,
    pub vehicle_type: Option<String>,
    pub vehicle_plate: Option<String>,
    #[serde(default)]
    pub commission_pct: Decimal,
    #[serde(default)]
    pub commission_fixed: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCourierReq {
    pub courier_kind: Option<String>,
    pub document_type: Option<String>,
    pub document_number: Option<String>,
    pub document_last4: Option<String>,
    pub branch_id: Uuid,
    pub display_name: Option<String>,
    pub phone: Option<String>,
    pub vehicle_type: Option<String>,
    pub vehicle_plate: Option<String>,
    pub commission_pct: Option<Decimal>,
    pub commission_fixed: Option<Decimal>,
    pub active: Option<bool>,
    pub user_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct ShiftActionReq {
    pub branch_id: Uuid,
    /// START | PAUSE | RESUME | CLOSE
    pub action: String,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct CourierShift {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub courier_id: Uuid,
    pub status: String,
    pub started_at: DateTime<Utc>,
    pub ended_at: Option<DateTime<Utc>>,
    pub close_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryJobSummary {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub code: String,
    #[serde(skip)]
    #[sqlx(default)]
    receipt_number: Option<String>,
    #[serde(skip)]
    #[sqlx(default)]
    eta_minutes: Option<i32>,
    pub source_order_id: Option<Uuid>,
    pub source_channel: String,
    pub status: String,
    pub delivery_type: String,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub address_text: String,
    pub neighborhood: Option<String>,
    pub address_reference: Option<String>,
    pub zone_id: Option<Uuid>,
    pub zone_name: Option<String>,
    pub order_total: Decimal,
    pub delivery_fee: Decimal,
    pub cod_expected: Decimal,
    pub assigned_courier_id: Option<Uuid>,
    pub assigned_courier_name: Option<String>,
    pub instructions: Option<String>,
    pub version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub delivered_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryStatusEvent {
    pub id: Uuid,
    pub from_status: Option<String>,
    pub to_status: String,
    pub actor_user_id: Option<Uuid>,
    pub reason_code: Option<String>,
    pub note: Option<String>,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryProof {
    pub id: Uuid,
    pub proof_type: String,
    pub otp_verified: Option<bool>,
    pub note: Option<String>,
    pub object_key: Option<String>,
    pub captured_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliveryCashMovement {
    pub id: Uuid,
    pub courier_id: Uuid,
    pub delivery_job_id: Option<Uuid>,
    pub movement_type: String,
    pub amount: Decimal,
    pub reference: Option<String>,
    pub settlement_id: Option<Uuid>,
    pub occurred_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct DeliveryJobDetail {
    pub job: DeliveryJobSummary,
    pub events: Vec<DeliveryStatusEvent>,
    pub proofs: Vec<DeliveryProof>,
    pub cash_movements: Vec<DeliveryCashMovement>,
}

#[derive(Debug, Deserialize)]
pub struct CreateJobReq {
    pub distance_km: Option<Decimal>,
    pub manual_fee: Option<Decimal>,
    pub quoted_fee: Option<Decimal>,
    pub branch_id: Uuid,
    pub source_order_id: Option<Uuid>,
    pub source_channel: Option<String>,
    pub delivery_type: Option<String>,
    pub customer_name: String,
    pub customer_phone: Option<String>,
    pub address_text: String,
    pub neighborhood: Option<String>,
    pub address_reference: Option<String>,
    pub zone_id: Option<Uuid>,
    #[serde(default)]
    pub order_total: Decimal,
    /// Monto esperado contraentrega (0 si ya fue pagado).
    #[serde(default)]
    pub cod_expected: Decimal,
    pub instructions: Option<String>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AssignJobReq {
    pub branch_id: Uuid,
    pub courier_id: Uuid,
    pub mode: Option<String>,
    pub note: Option<String>,
    pub expected_version: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct TransitionJobReq {
    pub branch_id: Uuid,
    pub to_status: JobStatus,
    pub reason_code: Option<String>,
    pub note: Option<String>,
    pub otp_code: Option<String>,
    pub proof_note: Option<String>,
    pub cash_collected: Option<Decimal>,
    pub change_given: Option<Decimal>,
    pub tip_collected: Option<Decimal>,
    pub expected_version: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct RecordCashReq {
    pub branch_id: Uuid,
    pub courier_id: Uuid,
    pub movement_type: String,
    pub amount: Decimal,
    pub reference: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CourierRecommendation {
    pub courier_id: Uuid,
    pub display_name: String,
    pub vehicle_type: String,
    pub shift_status: String,
    pub active_jobs: i64,
    pub max_open_deliveries: i32,
    pub available: bool,
}

#[derive(Debug, Serialize)]
pub struct CourierMyJobsResp {
    pub courier: Option<DeliveryCourier>,
    pub jobs: Vec<DeliveryJobSummary>,
}

#[derive(Debug, Serialize)]
pub struct SettlementPreview {
    pub courier_id: Uuid,
    pub courier_name: String,
    pub jobs_delivered: i64,
    pub expected_cash: Decimal,
    pub tips_total: Decimal,
    pub commission_total: Decimal,
    pub unsettled_movements: Vec<DeliveryCashMovement>,
}

#[derive(Debug, Deserialize)]
pub struct CreateSettlementReq {
    pub branch_id: Uuid,
    pub courier_id: Uuid,
    pub counted_cash: Decimal,
    pub note: Option<String>,
    #[serde(default)]
    pub close_shift: bool,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct DeliverySettlement {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub courier_id: Uuid,
    pub courier_name: String,
    pub status: String,
    pub jobs_delivered: i32,
    pub expected_cash: Decimal,
    pub counted_cash: Decimal,
    pub commission_total: Decimal,
    pub tips_total: Decimal,
    pub difference: Decimal,
    pub note: Option<String>,
    pub closed_at: DateTime<Utc>,
}

// ------------------------------------------------------------------ Helpers

pub(crate) async fn ensure_settings_tx(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    branch: Uuid,
) -> Result<DeliverySettings, ApiError> {
    sqlx::query(
        "insert into public.delivery_settings (tenant_id, branch_id)
         values ($1, $2)
         on conflict (tenant_id, branch_id) do nothing",
    )
    .bind(tenant)
    .bind(branch)
    .execute(&mut **tx)
    .await?;

    let row = sqlx::query_as::<_, DeliverySettings>(
        "select id, branch_id, enabled, dispatch_mode, fleet_mode, require_proof,
                max_open_deliveries, default_fee, free_delivery_from, fee_mode, fee_per_km, maps_origin, maps_daily_limit, courier_pay,
                to_char(opens_at, 'HH24:MI') as opens_at,
                to_char(closes_at, 'HH24:MI') as closes_at
           from public.delivery_settings
          where tenant_id = $1 and branch_id = $2",
    )
    .bind(tenant)
    .bind(branch)
    .fetch_one(&mut **tx)
    .await?;

    Ok(row)
}

async fn fetch_job_summary_tx(
    tx: &mut Tx<'_>,
    job_id: Uuid,
) -> Result<Option<DeliveryJobSummary>, ApiError> {
    let row = sqlx::query_as::<_, DeliveryJobSummary>(
        "select j.id, j.branch_id, j.code, j.source_order_id, j.source_channel,
                j.status, j.delivery_type, j.customer_name, j.customer_phone,
                j.address_text, j.neighborhood, j.address_reference,
                j.zone_id, z.name as zone_name, z.eta_max as eta_minutes,
                case when o.receipt_number is not null then concat_ws('-', o.receipt_prefix, o.receipt_number) end as receipt_number,
                j.order_total, j.delivery_fee, j.cod_expected,
                j.assigned_courier_id, c.display_name as assigned_courier_name,
                j.instructions, j.version, j.created_at, j.updated_at, j.delivered_at
           from public.delivery_jobs j
           left join public.orders o on o.id = j.source_order_id
           left join public.delivery_zones z on z.id = j.zone_id
           left join public.delivery_couriers c on c.id = j.assigned_courier_id
          where j.id = $1",
    )
    .bind(job_id)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row)
}

fn validate_time(s: &str, field: &str) -> Result<NaiveTime, ApiError> {
    NaiveTime::parse_from_str(s.trim(), "%H:%M")
        .map_err(|_| validation(format!("{field} debe tener formato HH:MM")))
}

// ------------------------------------------------------------------ Settings

async fn get_settings(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<DeliverySettings>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    if !scope.has_permission("delivery:read") && !scope.has_permission("delivery:courier") && !scope.has_permission("pos:sell") {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let settings = ensure_settings_tx(&mut tx, scope.tenant, q.branch_id).await?;
    tx.commit().await?;
    Ok(Json(settings))
}

async fn put_settings(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<UpdateSettingsReq>,
) -> ApiResult<Json<DeliverySettings>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;

    let current = ensure_settings_tx(&mut tx, scope.tenant, req.branch_id).await?;

    let dispatch_mode = req.dispatch_mode.unwrap_or(current.dispatch_mode);
    if !matches!(dispatch_mode.as_str(), "MANUAL" | "SUGGESTED" | "AUTOMATIC") {
        return Err(validation("dispatch_mode inválido"));
    }
    let fleet_mode = req.fleet_mode.unwrap_or(current.fleet_mode);
    if !matches!(fleet_mode.as_str(), "OWN" | "EXTERNAL" | "MIXED") {
        return Err(validation("fleet_mode inválido"));
    }
    let require_proof = req.require_proof.unwrap_or(current.require_proof);
    if !matches!(require_proof.as_str(), "NONE" | "NOTE" | "OTP") {
        return Err(validation("require_proof inválido"));
    }
    let max_open = req.max_open_deliveries.unwrap_or(current.max_open_deliveries);
    if !(1..=50).contains(&max_open) {
        return Err(validation("max_open_deliveries debe estar entre 1 y 50"));
    }
    if let Some(rules) = &req.courier_pay {
        couriers::validate_rules(rules)?;
    }
    let origin = req.maps_origin.as_deref().unwrap_or(&current.maps_origin).trim();
    let limit = req.maps_daily_limit.unwrap_or(current.maps_daily_limit);
    if !(0..=1000).contains(&limit) || origin.chars().count() > 200
        || (limit > 0 && origin.chars().count() < 5) {
        return Err(validation("Revisa el origen y el límite de consultas de Google Maps"));
    }
    if limit > 0 && current.maps_daily_limit == 0 && !maps::configured() {
        return Err(validation("Falta configurar Google Routes en el servidor"));
    }
    let mode = req.fee_mode.unwrap_or(current.fee_mode);
    let rate = req.fee_per_km.unwrap_or(current.fee_per_km);
    if !matches!(mode.as_str(), "ZONE" | "FIXED" | "MANUAL" | "DISTANCE")
        || rate < Decimal::ZERO || (mode == "DISTANCE" && rate.is_zero())
    {
        return Err(validation("Modalidad o precio por kilómetro inválido"));
    }
    let default_fee = req.default_fee.unwrap_or(current.default_fee);
    if default_fee < Decimal::ZERO {
        return Err(validation("default_fee no puede ser negativo"));
    }
    let free_from = match req.free_delivery_from {
        Some(v) if v < Decimal::ZERO => {
            return Err(validation("free_delivery_from no puede ser negativo"));
        }
        Some(v) => Some(v),
        None if req.clear_free_delivery_from => None,
        None => current.free_delivery_from,
    };
    let opens_at = validate_time(
        req.opens_at.as_deref().unwrap_or(&current.opens_at),
        "opens_at",
    )?;
    let closes_at = validate_time(
        req.closes_at.as_deref().unwrap_or(&current.closes_at),
        "closes_at",
    )?;

    sqlx::query(
        "update public.delivery_settings
            set enabled = $3,
                dispatch_mode = $4,
                fleet_mode = $5,
                require_proof = $6,
                max_open_deliveries = $7,
                default_fee = $8,
                free_delivery_from = $9,
                opens_at = $10,
                closes_at = $11, fee_mode = $12, fee_per_km = $13, maps_origin = $14, maps_daily_limit = $15, courier_pay = coalesce($16,courier_pay),
                updated_at = now()
          where tenant_id = $1 and branch_id = $2",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(req.enabled.unwrap_or(current.enabled))
    .bind(&dispatch_mode)
    .bind(&fleet_mode)
    .bind(&require_proof)
    .bind(max_open)
    .bind(default_fee)
    .bind(free_from)
    .bind(opens_at)
    .bind(closes_at)
    .bind(mode)
    .bind(rate)
    .bind(origin)
    .bind(limit)
    .bind(req.courier_pay)
    .execute(&mut *tx)
    .await?;

    let updated = ensure_settings_tx(&mut tx, scope.tenant, req.branch_id).await?;
    tx.commit().await?;
    Ok(Json(updated))
}

// ------------------------------------------------------------------ Zones

async fn list_zones(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<Vec<DeliveryZone>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    if !scope.has_permission("pos:sell") { scope.require_permission("delivery:read")?; }

    let rows = sqlx::query_as::<_, DeliveryZone>(
        "select id, branch_id, name, active, priority, fee, min_order, free_from,
                eta_min, eta_max, neighborhoods
           from public.delivery_zones
          where branch_id = $1
          order by active desc, priority asc, name asc",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

async fn create_zone(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<CreateZoneReq>,
) -> ApiResult<(StatusCode, Json<DeliveryZone>)> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;

    let name = req.name.trim();
    if name.is_empty() || name.len() > 80 {
        return Err(validation("El nombre de la zona debe tener entre 1 y 80 caracteres"));
    }
    if req.fee < Decimal::ZERO || req.min_order < Decimal::ZERO {
        return Err(validation("Tarifa y pedido mínimo deben ser mayores o iguales a 0"));
    }
    let eta_min = req.eta_min.unwrap_or(20);
    let eta_max = req.eta_max.unwrap_or(45);
    if eta_min < 0 || eta_max < eta_min {
        return Err(validation("El rango de tiempo estimado es inválido"));
    }
    let neighborhoods: Vec<String> = req
        .neighborhoods
        .into_iter()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();

    let row = sqlx::query_as::<_, DeliveryZone>(
        "insert into public.delivery_zones
            (tenant_id, branch_id, name, priority, fee, min_order, free_from, eta_min, eta_max, neighborhoods)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
         returning id, branch_id, name, active, priority, fee, min_order, free_from,
                   eta_min, eta_max, neighborhoods",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(name)
    .bind(req.priority.unwrap_or(100))
    .bind(req.fee)
    .bind(req.min_order)
    .bind(req.free_from)
    .bind(eta_min)
    .bind(eta_max)
    .bind(&neighborhoods)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update_zone(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<UpdateZoneReq>,
) -> ApiResult<Json<DeliveryZone>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;

    let existing = sqlx::query_as::<_, DeliveryZone>(
        "select id, branch_id, name, active, priority, fee, min_order, free_from,
                eta_min, eta_max, neighborhoods
           from public.delivery_zones
          where id = $1 and branch_id = $2",
    )
    .bind(id)
    .bind(req.branch_id)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(ApiError::Domain(DomainError::NotFound))?;

    let name = req
        .name
        .map(|s| s.trim().to_string())
        .unwrap_or(existing.name);
    if name.is_empty() || name.len() > 80 {
        return Err(validation("El nombre de la zona es inválido"));
    }
    let eta_min = req.eta_min.unwrap_or(existing.eta_min);
    let eta_max = req.eta_max.unwrap_or(existing.eta_max);
    if eta_min < 0 || eta_max < eta_min {
        return Err(validation("El rango de tiempo estimado es inválido"));
    }
    let neighborhoods = req.neighborhoods.unwrap_or(existing.neighborhoods);

    let updated = sqlx::query_as::<_, DeliveryZone>(
        "update public.delivery_zones
            set name = $2,
                active = $3,
                priority = $4,
                fee = $5,
                min_order = $6,
                free_from = $7,
                eta_min = $8,
                eta_max = $9,
                neighborhoods = $10,
                updated_at = now()
          where id = $1
         returning id, branch_id, name, active, priority, fee, min_order, free_from,
                   eta_min, eta_max, neighborhoods",
    )
    .bind(id)
    .bind(&name)
    .bind(req.active.unwrap_or(existing.active))
    .bind(req.priority.unwrap_or(existing.priority))
    .bind(req.fee.unwrap_or(existing.fee))
    .bind(req.min_order.unwrap_or(existing.min_order))
    .bind(if req.clear_free_from { None } else { req.free_from.or(existing.free_from) })
    .bind(eta_min)
    .bind(eta_max)
    .bind(&neighborhoods)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(updated))
}

// ------------------------------------------------------------------ Couriers & Shifts

async fn list_couriers(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<Vec<DeliveryCourier>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    scope.require_permission("delivery:read")?;

    let rows = sqlx::query_as::<_, DeliveryCourier>(
        "select c.id, c.courier_kind, c.document_type, c.document_last4, c.user_id, c.display_name, c.phone, c.vehicle_type, c.vehicle_plate,
                c.commission_pct, c.commission_fixed, c.active, c.allowed_branch_ids,
                s.id as shift_id, s.status as shift_status, s.started_at as shift_started_at,
                coalesce((
                  select count(*) from public.delivery_jobs j
                   where j.assigned_courier_id = c.id
                     and j.status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED')
                ), 0) as active_jobs
           from public.delivery_couriers c
           left join public.delivery_courier_shifts s
             on s.courier_id = c.id and s.status in ('ACTIVE', 'PAUSED')
          where cardinality(c.allowed_branch_ids) = 0 or $1 = any(c.allowed_branch_ids)
          order by c.active desc, (s.status = 'ACTIVE') desc nulls last, c.display_name asc",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(rows))
}

async fn create_courier(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<CreateCourierReq>,
) -> ApiResult<(StatusCode, Json<DeliveryCourier>)> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;
    let (cipher,last) = couriers::identity(req.document_type.as_deref(),req.document_number.as_deref(),req.courier_kind.as_deref(),req.phone.as_deref())?;
    if req.document_last4.as_ref().is_some_and(|v| v.len() != 4 || !v.bytes().all(|b| b.is_ascii_digit())) {
        return Err(validation("Escribe los últimos cuatro dígitos de la cédula"));
    }


    if req.courier_kind.is_some() && cipher.is_none() { return Err(validation("El documento es obligatorio")); }
    let display_name = req.display_name.trim();
    if display_name.is_empty() || display_name.len() > 80 {
        return Err(validation("El nombre del domiciliario es obligatorio"));
    }
    let vehicle_type = req
        .vehicle_type
        .unwrap_or_else(|| "MOTORCYCLE".to_string());
    if !matches!(
        vehicle_type.as_str(),
        "MOTORCYCLE" | "BICYCLE" | "CAR" | "WALKING" | "OTHER"
    ) {
        return Err(validation("Tipo de vehículo inválido"));
    }
    if req.commission_pct < Decimal::ZERO
        || req.commission_pct > Decimal::from(100)
        || req.commission_fixed < Decimal::ZERO
    {
        return Err(validation("Comisión inválida"));
    }

    let id: Uuid = sqlx::query_scalar(
        "insert into public.delivery_couriers
            (tenant_id, user_id, display_name, phone, vehicle_type, vehicle_plate,
             commission_pct, commission_fixed, allowed_branch_ids, document_last4, courier_kind, document_type, document_cipher)
         values ($1, $2, $3, $4, $5, $6, $7, $8, array[$9::uuid], $10, coalesce($11,'OWN'), $12, $13)
         returning id",
    )
    .bind(scope.tenant)
    .bind(req.user_id)
    .bind(display_name)
    .bind(req.phone.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&vehicle_type)
    .bind(
        req.vehicle_plate
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.commission_pct)
    .bind(req.commission_fixed)
    .bind(req.branch_id)
    .bind(last.as_deref().or(req.document_last4.as_deref()))
    .bind(req.courier_kind)
    .bind(req.document_type)
    .bind(cipher)
    .fetch_one(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, DeliveryCourier>(
        "select c.id, c.courier_kind, c.document_type, c.document_last4, c.user_id, c.display_name, c.phone, c.vehicle_type, c.vehicle_plate,
                c.commission_pct, c.commission_fixed, c.active, c.allowed_branch_ids,
                null::uuid as shift_id, null::text as shift_status, null::timestamptz as shift_started_at,
                0::bigint as active_jobs
           from public.delivery_couriers c where c.id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn update_courier(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<UpdateCourierReq>,
) -> ApiResult<Json<DeliveryCourier>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:manage")?;
    let (cipher,last) = couriers::identity(req.document_type.as_deref(),req.document_number.as_deref(),req.courier_kind.as_deref(),req.phone.as_deref())?;
    if req.document_last4.as_ref().is_some_and(|v| v.len() != 4 || !v.bytes().all(|b| b.is_ascii_digit())) {
        return Err(validation("Escribe los últimos cuatro dígitos de la cédula"));
    }


    if req.display_name.as_ref().is_some_and(|n| n.trim().is_empty() || n.trim().len() > 80)
        || req.commission_fixed.is_some_and(|v| v < Decimal::ZERO)
        || req.commission_pct.is_some_and(|v| v < Decimal::ZERO || v > Decimal::from(100))
    {
        return Err(validation("Revisa el nombre y las comisiones"));
    }
    let exists: Option<Uuid> = sqlx::query_scalar(
        "select id from public.delivery_couriers where id=$1 and
         (cardinality(allowed_branch_ids)=0 or $2=any(allowed_branch_ids)) for update")
        .bind(id).bind(req.branch_id).fetch_optional(&mut *tx).await?;
    if exists.is_none() {
        return Err(ApiError::Domain(DomainError::NotFound));
    }
    if req.active == Some(false) {
        let busy: bool = sqlx::query_scalar(
            "select exists(select 1 from public.delivery_courier_shifts where courier_id=$1 and status in ('ACTIVE','PAUSED'))
             or exists(select 1 from public.delivery_jobs where assigned_courier_id=$1
             and status not in ('DELIVERED','CANCELLED','RETURNED_TO_STORE'))")
            .bind(id).fetch_one(&mut *tx).await?;
        if busy { return Err(state("Finaliza los turnos y entregas antes de desactivar")); }
    }

    if let Some(ref vt) = req.vehicle_type
        && !matches!(
            vt.as_str(),
            "MOTORCYCLE" | "BICYCLE" | "CAR" | "WALKING" | "OTHER"
        )
    {
        return Err(validation("Tipo de vehículo inválido"));
    }

    sqlx::query(
        "update public.delivery_couriers
            set display_name     = coalesce($2, display_name),
                phone            = nullif(coalesce($3, phone), ''),
                vehicle_type     = coalesce($4, vehicle_type),
                vehicle_plate    = nullif(coalesce($5, vehicle_plate), ''),
                commission_pct   = coalesce($6, commission_pct),
                commission_fixed = coalesce($7, commission_fixed),
                active           = coalesce($8, active),
                user_id          = coalesce($9, user_id),
                document_last4   = case when $13::bytea is not null then $10 when document_cipher is not null then document_last4 else coalesce($10,document_last4) end,
                courier_kind = coalesce($11,courier_kind),
                document_type = coalesce($12,document_type),
                document_cipher = coalesce($13,document_cipher),
                invite_digest = case when $8=false or $3 is not null or $13 is not null then null else invite_digest end,
                updated_at       = now()
          where id = $1",
    )
    .bind(id)
    .bind(req.display_name.as_deref().map(str::trim))
    .bind(req.phone.as_deref().map(str::trim))
    .bind(req.vehicle_type.as_deref())
    .bind(req.vehicle_plate.as_deref().map(str::trim))
    .bind(req.commission_pct)
    .bind(req.commission_fixed)
    .bind(req.active)
    .bind(req.user_id)
    .bind(last.as_deref().or(req.document_last4.as_deref()))
    .bind(req.courier_kind)
    .bind(req.document_type)
    .bind(cipher)
    .execute(&mut *tx)
    .await?;

    let row = sqlx::query_as::<_, DeliveryCourier>(
        "select c.id, c.courier_kind, c.document_type, c.document_last4, c.user_id, c.display_name, c.phone, c.vehicle_type, c.vehicle_plate,
                c.commission_pct, c.commission_fixed, c.active, c.allowed_branch_ids,
                s.id as shift_id, s.status as shift_status, s.started_at as shift_started_at,
                coalesce((
                  select count(*) from public.delivery_jobs j
                   where j.assigned_courier_id = c.id
                     and j.status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED')
                ), 0) as active_jobs
           from public.delivery_couriers c
           left join public.delivery_courier_shifts s
             on s.courier_id = c.id and s.status in ('ACTIVE', 'PAUSED')
          where c.id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(row))
}

async fn manage_shift(
    State(app): State<AppState>,
    user: AuthUser,
    Path(courier_id): Path<Uuid>,
    Body(req): Body<ShiftActionReq>,
) -> ApiResult<Json<CourierShift>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;

    let courier: Option<(Option<Uuid>, bool)> = sqlx::query_as(
        "select user_id, active from public.delivery_couriers where id = $1",
    )
    .bind(courier_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((courier_user_id, active)) = courier else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    let is_self = courier_user_id == Some(scope.user) && scope.has_permission("delivery:courier");
    let is_manager =
        scope.has_permission("delivery:manage") || scope.has_permission("delivery:dispatch");
    if !is_self && !is_manager {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    let open_shift = sqlx::query_as::<_, CourierShift>(
        "select id, branch_id, courier_id, status, started_at, ended_at, close_reason
           from public.delivery_courier_shifts
          where courier_id = $1 and status in ('ACTIVE', 'PAUSED')
          for update",
    )
    .bind(courier_id)
    .fetch_optional(&mut *tx)
    .await?;

    let shift = match req.action.as_str() {
        "START" => {
            if !active {
                return Err(state("El domiciliario está inactivo"));
            }
            if open_shift.is_some() {
                return Err(state("El domiciliario ya tiene un turno abierto"));
            }
            sqlx::query_as::<_, CourierShift>(
                "insert into public.delivery_courier_shifts (tenant_id, branch_id, courier_id, status)
                 values ($1, $2, $3, 'ACTIVE')
                 returning id, branch_id, courier_id, status, started_at, ended_at, close_reason",
            )
            .bind(scope.tenant)
            .bind(req.branch_id)
            .bind(courier_id)
            .fetch_one(&mut *tx)
            .await?
        }
        "PAUSE" => {
            let s = open_shift.ok_or_else(|| state("No hay turno activo para pausar"))?;
            sqlx::query_as::<_, CourierShift>(
                "update public.delivery_courier_shifts set status = 'PAUSED'
                  where id = $1
                 returning id, branch_id, courier_id, status, started_at, ended_at, close_reason",
            )
            .bind(s.id)
            .fetch_one(&mut *tx)
            .await?
        }
        "RESUME" => {
            let s = open_shift.ok_or_else(|| state("No hay turno pausado para reanudar"))?;
            sqlx::query_as::<_, CourierShift>(
                "update public.delivery_courier_shifts set status = 'ACTIVE'
                  where id = $1
                 returning id, branch_id, courier_id, status, started_at, ended_at, close_reason",
            )
            .bind(s.id)
            .fetch_one(&mut *tx)
            .await?
        }
        "CLOSE" => {
            let s = open_shift.ok_or_else(|| state("No hay turno abierto para cerrar"))?;
            sqlx::query_as::<_, CourierShift>(
                "update public.delivery_courier_shifts
                    set status = 'CLOSED', ended_at = now(), close_reason = $2
                  where id = $1
                 returning id, branch_id, courier_id, status, started_at, ended_at, close_reason",
            )
            .bind(s.id)
            .bind(req.reason.as_deref())
            .fetch_one(&mut *tx)
            .await?
        }
        _ => return Err(validation("action debe ser START, PAUSE, RESUME o CLOSE")),
    };

    tx.commit().await?;
    Ok(Json(shift))
}

// ------------------------------------------------------------------ Jobs & Dispatch

async fn list_jobs(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<JobsQuery>,
) -> ApiResult<Json<Vec<DeliveryJobSummary>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    scope.require_permission("delivery:read")?;

    let rows = sqlx::query_as::<_, DeliveryJobSummary>(
        "select j.id, j.branch_id, j.code, j.source_order_id, j.source_channel,
                j.status, j.delivery_type, j.customer_name, j.customer_phone,
                j.address_text, j.neighborhood, j.address_reference,
                j.zone_id, z.name as zone_name,
                j.order_total, j.delivery_fee, j.cod_expected,
                j.assigned_courier_id, c.display_name as assigned_courier_name,
                j.instructions, j.version, j.created_at, j.updated_at, j.delivered_at
           from public.delivery_jobs j
           left join public.delivery_zones z on z.id = j.zone_id
           left join public.delivery_couriers c on c.id = j.assigned_courier_id
          where j.branch_id = $1
            and ($2::text is null or j.status = $2)
            and ($3::uuid is null or j.assigned_courier_id = $3)
          order by j.created_at desc
          limit 200",
    )
    .bind(q.branch_id)
    .bind(q.status.as_deref())
    .bind(q.courier_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(rows))
}

async fn get_job(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<DeliveryJobDetail>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    if !scope.has_permission("delivery:read") && !scope.has_permission("delivery:courier") {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    let job = fetch_job_summary_tx(&mut tx, id)
        .await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;

    // Un domiciliario sin permiso delivery:read solo puede ver entregas asignadas a él.
    if !scope.has_permission("delivery:read") {
        let my_courier_id: Option<Uuid> = sqlx::query_scalar(
            "select id from public.delivery_couriers where user_id = $1",
        )
        .bind(scope.user)
        .fetch_optional(&mut *tx)
        .await?;
        if job.assigned_courier_id != my_courier_id || my_courier_id.is_none() {
            return Err(ApiError::Domain(DomainError::Forbidden));
        }
    }

    let events = sqlx::query_as::<_, DeliveryStatusEvent>(
        "select id, from_status, to_status, actor_user_id, reason_code, note, occurred_at
           from public.delivery_status_events
          where delivery_job_id = $1
          order by occurred_at asc",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let proofs = sqlx::query_as::<_, DeliveryProof>(
        "select id, proof_type, otp_verified, note, object_key, captured_at
           from public.delivery_proofs
          where delivery_job_id = $1
          order by captured_at asc",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    let cash_movements = sqlx::query_as::<_, DeliveryCashMovement>(
        "select id, courier_id, delivery_job_id, movement_type, amount, reference,
                settlement_id, occurred_at
           from public.delivery_cash_movements
          where delivery_job_id = $1
          order by occurred_at asc",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(DeliveryJobDetail {
        job,
        events,
        proofs,
        cash_movements,
    }))
}

#[derive(Deserialize)]
struct RegisterSale {
    branch_id: Uuid,
    order_tax: String,
    fee_tax: Option<String>,
}

// Solo el cajero puede convertir un recaudo completo en una venta de líneas libres.
async fn register_sale(
    State(app): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
    Body(req): Body<RegisterSale>,
) -> ApiResult<Json<DeliveryJobSummary>> {
    use crate::sales::{self, PaymentMethod, SaleItem, SalePayment, SaleRequest};
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:read")?;
    scope.require(tenancy::Action::Charge)?;
    let row: Option<(String, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select code, order_total, delivery_fee, cod_expected from public.delivery_jobs
         where id=$1 and branch_id=$2 and status='DELIVERED' and source_order_id is null for update",
    )
    .bind(id)
    .bind(req.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let (code, subtotal, fee, expected) =
        row.ok_or_else(|| state("La entrega no está disponible o ya tiene una venta"))?;
    let collected: Decimal = sqlx::query_scalar(
        "select coalesce(sum(case when movement_type='CHANGE_GIVEN' then -amount else amount end),0)
         from public.delivery_cash_movements where delivery_job_id=$1 and branch_id=$2
         and movement_type in ('COLLECTED_FROM_CUSTOMER','CHANGE_GIVEN')",
    )
    .bind(id)
    .bind(req.branch_id)
    .fetch_one(&mut *tx)
    .await?;
    if subtotal <= Decimal::ZERO || subtotal + fee != expected || expected != collected {
        return Err(validation("Solo se admiten pedidos cobrados por completo en efectivo, incluido el envío"));
    }
    let line = |name: String, price, tax| SaleItem {
        product_id: None,
        custom_name: Some(name),
        qty: Decimal::ONE,
        unit_price_override: Some(price),
        discount_pct: None,
        tier_id: None,
        price_override_reason: None,
        custom_tax: Some(tax),
        option_ids: vec![],
        note: None,
    };
    let mut items = vec![line(format!("Pedido {code}"), subtotal, req.order_tax)];
    if fee > Decimal::ZERO {
        let tax = req.fee_tax.ok_or_else(|| validation("Selecciona el impuesto del envío"))?;
        items.push(line("Domicilio".into(), fee, tax));
    }
    let sale = SaleRequest {
        id: Uuid::new_v4(),
        branch_id: req.branch_id,
        items,
        payments: vec![SalePayment { method: PaymentMethod::Efectivo, amount: expected, reference: None }],
        quoted_total: expected,
        note: Some(format!("Recaudo de domicilio {code}")),
        ..Default::default()
    };
    sales::validate(&sale)?;
    sales::checkout_tx(&mut tx, &scope, &sale).await?;
    sqlx::query("update public.delivery_jobs set source_order_id=$2, version=version+1, updated_at=now() where id=$1")
        .bind(id)
        .bind(sale.id)
        .execute(&mut *tx)
        .await?;
    let job = fetch_job_summary_tx(&mut tx, id).await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;
    tx.commit().await?;
    Ok(Json(job))
}

async fn create_job(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<CreateJobReq>,
) -> ApiResult<(StatusCode, Json<DeliveryJobSummary>)> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:dispatch")?;

    let customer_name = req.customer_name.trim();
    let address_text = req.address_text.trim();
    if customer_name.is_empty() || address_text.is_empty() {
        return Err(validation("Nombre del cliente y dirección son obligatorios"));
    }
    if req.order_total < Decimal::ZERO || req.cod_expected < Decimal::ZERO {
        return Err(validation("Montos del pedido deben ser mayores o iguales a 0"));
    }

    let idempotency_key = req
        .idempotency_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    // Idempotencia: si ya existe con la misma clave, devolver el existente.
    if let Some(existing_id) = sqlx::query_scalar::<_, Uuid>(
        "select id from public.delivery_jobs where tenant_id = $1 and idempotency_key = $2",
    )
    .bind(scope.tenant)
    .bind(&idempotency_key)
    .fetch_optional(&mut *tx)
    .await?
    {
        let job = fetch_job_summary_tx(&mut tx, existing_id)
            .await?
            .ok_or(ApiError::Domain(DomainError::NotFound))?;
        tx.commit().await?;
        return Ok((StatusCode::OK, Json(job)));
    }

    let settings = ensure_settings_tx(&mut tx, scope.tenant, req.branch_id).await?;

    // Cálculo server-side de tarifa según zona o configuración por defecto.
    let delivery_fee = price_for_order(&mut tx, &settings, req.order_total, req.zone_id, req.distance_km, req.manual_fee).await?;
    if req.quoted_fee.is_some_and(|v| v != delivery_fee) {
        return Err(validation("La tarifa cambió. Actualiza el pedido antes de guardarlo"));
    }

    // Consecutivo atómico por sede en PostgreSQL.
    let seq: i32 = sqlx::query_scalar(
        "update public.delivery_settings
            set next_job_number = next_job_number + 1, updated_at = now()
          where tenant_id = $1 and branch_id = $2
         returning next_job_number - 1",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .fetch_one(&mut *tx)
    .await?;
    let code = format!("DOM-{seq:04}");

    let source_channel = req.source_channel.unwrap_or_else(|| "MANUAL".to_string());
    if !matches!(
        source_channel.as_str(),
        "POS" | "WHATSAPP" | "PHONE" | "WEB" | "MANUAL"
    ) {
        return Err(validation("source_channel inválido"));
    }
    let delivery_type = req
        .delivery_type
        .unwrap_or_else(|| "IMMEDIATE".to_string());
    if !matches!(delivery_type.as_str(), "IMMEDIATE" | "SCHEDULED" | "PICKUP") {
        return Err(validation("delivery_type inválido"));
    }

    // Generar PIN OTP de 4 dígitos si la sede exige prueba OTP.
    let otp_code = if settings.require_proof == "OTP" {
        let digits = (Uuid::new_v4().as_u128() % 9000 + 1000) as u32;
        Some(format!("{digits:04}"))
    } else {
        None
    };

    let job_id: Uuid = sqlx::query_scalar(
        "insert into public.delivery_jobs
            (tenant_id, branch_id, code, source_order_id, source_channel, status, delivery_type,
             customer_name, customer_phone, address_text, neighborhood, address_reference,
             zone_id, order_total, delivery_fee, cod_expected, otp_code, instructions,
             idempotency_key, created_by, distance_km)
         values ($1, $2, $3, $4, $5, 'WAITING_FOR_ASSIGNMENT', $6,
                 $7, $8, $9, $10, $11,
                 $12, $13, $14, $15, $16, $17,
                 $18, $19, $20)
         returning id",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(&code)
    .bind(req.source_order_id)
    .bind(&source_channel)
    .bind(&delivery_type)
    .bind(customer_name)
    .bind(
        req.customer_phone
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(address_text)
    .bind(
        req.neighborhood
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(
        req.address_reference
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(req.zone_id)
    .bind(req.order_total)
    .bind(delivery_fee)
    .bind(req.cod_expected)
    .bind(otp_code.as_deref())
    .bind(
        req.instructions
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(&idempotency_key)
    .bind(scope.user)
    .bind(req.distance_km)
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "insert into public.delivery_status_events
            (tenant_id, branch_id, delivery_job_id, from_status, to_status, actor_user_id, note)
         values ($1, $2, $3, null, 'WAITING_FOR_ASSIGNMENT', $4, 'Entrega creada')",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(job_id)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    let summary = fetch_job_summary_tx(&mut tx, job_id)
        .await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(summary)))
}

async fn dispatch_recommendations(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<Vec<CourierRecommendation>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    scope.require_permission("delivery:read")?;

    let settings = ensure_settings_tx(&mut tx, scope.tenant, q.branch_id).await?;

    let rows: Vec<(Uuid, String, String, String, i64)> = sqlx::query_as(
        "select c.id, c.display_name, c.vehicle_type, s.status,
                coalesce((
                  select count(*) from public.delivery_jobs j
                   where j.assigned_courier_id = c.id
                     and j.status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED')
                ), 0) as active_jobs
           from public.delivery_couriers c
           join public.delivery_courier_shifts s
             on s.courier_id = c.id and s.branch_id = $1 and s.status = 'ACTIVE'
          where c.active
          order by active_jobs asc, c.display_name asc",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;

    let recs = rows
        .into_iter()
        .map(|(courier_id, display_name, vehicle_type, shift_status, active_jobs)| {
            CourierRecommendation {
                courier_id,
                display_name,
                vehicle_type,
                shift_status,
                active_jobs,
                max_open_deliveries: settings.max_open_deliveries,
                available: active_jobs < i64::from(settings.max_open_deliveries),
            }
        })
        .collect();

    tx.commit().await?;
    Ok(Json(recs))
}

async fn assign_job(
    State(app): State<AppState>,
    user: AuthUser,
    Path(job_id): Path<Uuid>,
    Body(req): Body<AssignJobReq>,
) -> ApiResult<Json<DeliveryJobSummary>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:dispatch")?;

    let settings = ensure_settings_tx(&mut tx, scope.tenant, req.branch_id).await?;

    let current: Option<(String, i32, Option<Uuid>)> = sqlx::query_as(
        "select status, version, assigned_courier_id
           from public.delivery_jobs
          where id = $1 and branch_id = $2
          for update",
    )
    .bind(job_id)
    .bind(req.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status_raw, version, prev_courier)) = current else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    if let Some(expected) = req.expected_version
        && expected != version
    {
        return Err(state(
            "La entrega fue modificada por otro usuario; recargá antes de reintentar",
        ));
    }

    let from_status = JobStatus::from_db(&status_raw)
        .ok_or_else(|| state("Estado actual de entrega inválido"))?;
    // Permitir asignar desde WAITING_FOR_ASSIGNMENT, ON_HOLD, o reasignar desde ASSIGNED/ACCEPTED.
    if !matches!(
        from_status,
        JobStatus::WaitingForAssignment
            | JobStatus::Assigned
            | JobStatus::Accepted
            | JobStatus::OnHold
    ) {
        return Err(state(format!(
            "No se puede asignar un domicilio en estado {status_raw}"
        )));
    }

    // Verificar domiciliario activo y con capacidad disponible.
    let courier_ok: Option<bool> =
        sqlx::query_scalar("select active from public.delivery_couriers where id = $1")
            .bind(req.courier_id)
            .fetch_optional(&mut *tx)
            .await?;
    match courier_ok {
        None => return Err(validation("El domiciliario seleccionado no existe")),
        Some(false) => return Err(state("El domiciliario está inactivo")),
        Some(true) => {}
    }

    let open_count: i64 = sqlx::query_scalar(
        "select count(*) from public.delivery_jobs
          where assigned_courier_id = $1
            and id <> $2
            and status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED')",
    )
    .bind(req.courier_id)
    .bind(job_id)
    .fetch_one(&mut *tx)
    .await?;
    if open_count >= i64::from(settings.max_open_deliveries) {
        return Err(state(format!(
            "El domiciliario ya alcanzó el máximo de {} entregas activas",
            settings.max_open_deliveries
        )));
    }

    // Revocar asignación previa si existía.
    if prev_courier.is_some() {
        sqlx::query(
            "update public.delivery_assignments
                set status = 'REVOKED', ended_at = now()
              where delivery_job_id = $1 and status in ('OFFERED', 'ACCEPTED')",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    }

    let mode = req.mode.unwrap_or_else(|| "MANUAL".to_string());
    if !matches!(mode.as_str(), "MANUAL" | "SUGGESTED" | "AUTOMATIC") {
        return Err(validation("mode inválido"));
    }

    sqlx::query(
        "insert into public.delivery_assignments
            (tenant_id, branch_id, delivery_job_id, courier_id, assigned_by_user_id,
             assignment_mode, status, note)
         values ($1, $2, $3, $4, $5, $6, 'OFFERED', $7)",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(job_id)
    .bind(req.courier_id)
    .bind(scope.user)
    .bind(&mode)
    .bind(req.note.as_deref())
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "update public.delivery_jobs
            set status = 'ASSIGNED',
                assigned_courier_id = $2,
                version = version + 1,
                updated_at = now()
          where id = $1",
    )
    .bind(job_id)
    .bind(req.courier_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "insert into public.delivery_status_events
            (tenant_id, branch_id, delivery_job_id, from_status, to_status, actor_user_id, note)
         values ($1, $2, $3, $4, 'ASSIGNED', $5, $6)",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(job_id)
    .bind(&status_raw)
    .bind(scope.user)
    .bind(req.note.as_deref().unwrap_or("Asignado a domiciliario"))
    .execute(&mut *tx)
    .await?;

    let summary = fetch_job_summary_tx(&mut tx, job_id)
        .await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;
    tx.commit().await?;
    Ok(Json(summary))
}

async fn transition_job(
    State(app): State<AppState>,
    user: AuthUser,
    Path(job_id): Path<Uuid>,
    Body(req): Body<TransitionJobReq>,
) -> ApiResult<Json<DeliveryJobSummary>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;

    if !scope.has_permission("delivery:dispatch") && !scope.has_permission("delivery:courier") {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let current: Option<(String, i32, Option<Uuid>, Option<String>, Decimal)> = sqlx::query_as(
        "select status, version, assigned_courier_id, otp_code, cod_expected
           from public.delivery_jobs
          where id = $1 and branch_id = $2
          for update",
    )
    .bind(job_id)
    .bind(req.branch_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status_raw, version, assigned_courier_id, otp_code, expected_cash)) = current else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    // Autorización: despachador o domiciliario asignado.
    let is_dispatcher = scope.has_permission("delivery:dispatch");
    let is_assigned_courier = if scope.has_permission("delivery:courier") {
        let my_courier: Option<Uuid> = sqlx::query_scalar(
            "select id from public.delivery_couriers where user_id = $1",
        )
        .bind(scope.user)
        .fetch_optional(&mut *tx)
        .await?;
        my_courier.is_some() && my_courier == assigned_courier_id
    } else {
        false
    };
    if !is_dispatcher && !is_assigned_courier {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    if let Some(expected) = req.expected_version
        && expected != version
    {
        return Err(state(
            "La entrega cambió. Actualice la página e inténtelo de nuevo.",
        ));
    }

    let from_status = JobStatus::from_db(&status_raw)
        .ok_or_else(|| state("Estado actual de entrega inválido"))?;
    if !can_transition(from_status, req.to_status) {
        return Err(state(format!(
            "Transición no permitida: {} -> {}",
            status_raw,
            req.to_status.as_db()
        )));
    }

    let settings = ensure_settings_tx(&mut tx, scope.tenant, req.branch_id).await?;

    // Validar evidencia obligatoria al entregar.
    if req.to_status == JobStatus::Delivered {
        let cash = req.cash_collected.unwrap_or_default();
        let change = req.change_given.unwrap_or_default();
        let tip = req.tip_collected.unwrap_or_default();
        if [cash, change, tip].iter().any(|v| *v < Decimal::ZERO || v.round_dp(2) != *v) {
            return Err(validation("Revisa los importes de efectivo, cambio y propina"));
        }
        if cash - change != expected_cash {
            return Err(validation("El efectivo menos el cambio debe coincidir con el saldo. Registra la propina aparte."));
        }
        match settings.require_proof.as_str() {
            "OTP" => {
                let provided = req.otp_code.as_deref().map(str::trim).unwrap_or("");
                if otp_code.as_deref() != Some(provided) || provided.is_empty() {
                    return Err(validation("PIN de entrega incorrecto o faltante"));
                }
                sqlx::query(
                    "insert into public.delivery_proofs
                        (tenant_id, branch_id, delivery_job_id, proof_type, otp_verified, note, captured_by_user_id)
                     values ($1, $2, $3, 'OTP', true, $4, $5)",
                )
                .bind(scope.tenant)
                .bind(req.branch_id)
                .bind(job_id)
                .bind(req.proof_note.as_deref())
                .bind(scope.user)
                .execute(&mut *tx)
                .await?;
            }
            "NOTE" => {
                let note = req
                    .proof_note
                    .as_deref()
                    .or(req.note.as_deref())
                    .map(str::trim)
                    .unwrap_or("");
                if note.is_empty() {
                    return Err(validation(
                        "Debés registrar una nota o nombre de quien recibe para cerrar la entrega",
                    ));
                }
                sqlx::query(
                    "insert into public.delivery_proofs
                        (tenant_id, branch_id, delivery_job_id, proof_type, note, captured_by_user_id)
                     values ($1, $2, $3, 'NOTE', $4, $5)",
                )
                .bind(scope.tenant)
                .bind(req.branch_id)
                .bind(job_id)
                .bind(note)
                .bind(scope.user)
                .execute(&mut *tx)
                .await?;
            }
            _ => {
                if let Some(note) = req.proof_note.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    sqlx::query(
                        "insert into public.delivery_proofs
                            (tenant_id, branch_id, delivery_job_id, proof_type, note, captured_by_user_id)
                         values ($1, $2, $3, 'NOTE', $4, $5)",
                    )
                    .bind(scope.tenant)
                    .bind(req.branch_id)
                    .bind(job_id)
                    .bind(note)
                    .bind(scope.user)
                    .execute(&mut *tx)
                    .await?;
                }
            }
        }
    }

    if matches!(req.to_status, JobStatus::DeliveryFailed | JobStatus::Cancelled) {
        let has_reason = req
            .reason_code
            .as_deref()
            .or(req.note.as_deref())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if !has_reason {
            return Err(validation("Debés indicar el motivo del fallo o cancelación"));
        }
    }

    // Actualizar asignación según transición.
    let clear_courier = matches!(
        (from_status, req.to_status),
        (
            JobStatus::Assigned | JobStatus::Accepted | JobStatus::DeliveryFailed,
            JobStatus::WaitingForAssignment
        )
    );
    if req.to_status == JobStatus::Accepted {
        sqlx::query(
            "update public.delivery_assignments
                set status = 'ACCEPTED', responded_at = now()
              where delivery_job_id = $1 and status = 'OFFERED'",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    } else if clear_courier {
        sqlx::query(
            "update public.delivery_assignments
                set status = 'REJECTED', responded_at = now(), ended_at = now()
              where delivery_job_id = $1 and status in ('OFFERED', 'ACCEPTED')",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    } else if req.to_status == JobStatus::Delivered {
        sqlx::query(
            "update public.delivery_assignments
                set status = 'COMPLETED', ended_at = now()
              where delivery_job_id = $1 and status in ('OFFERED', 'ACCEPTED')",
        )
        .bind(job_id)
        .execute(&mut *tx)
        .await?;
    }

    // Registrar recaudo contraentrega (COD) si fue enviado al entregar.
    if req.to_status == JobStatus::Delivered
        && let Some(courier_id) = assigned_courier_id
    {
        if let Some(collected) = req.cash_collected
            && collected > Decimal::ZERO
        {
            sqlx::query(
                "insert into public.delivery_cash_movements
                    (tenant_id, branch_id, courier_id, delivery_job_id, movement_type,
                     amount, reference, recorded_by_user_id)
                 values ($1, $2, $3, $4, 'COLLECTED_FROM_CUSTOMER', $5, 'Cobro contraentrega', $6)",
            )
            .bind(scope.tenant)
            .bind(req.branch_id)
            .bind(courier_id)
            .bind(job_id)
            .bind(collected)
            .bind(scope.user)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(change) = req.change_given
            && change > Decimal::ZERO
        {
            sqlx::query(
                "insert into public.delivery_cash_movements
                    (tenant_id, branch_id, courier_id, delivery_job_id, movement_type,
                     amount, reference, recorded_by_user_id)
                 values ($1, $2, $3, $4, 'CHANGE_GIVEN', $5, 'Vueltos entregados', $6)",
            )
            .bind(scope.tenant)
            .bind(req.branch_id)
            .bind(courier_id)
            .bind(job_id)
            .bind(change)
            .bind(scope.user)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(tip) = req.tip_collected
            && tip > Decimal::ZERO
        {
            sqlx::query(
                "insert into public.delivery_cash_movements
                    (tenant_id, branch_id, courier_id, delivery_job_id, movement_type,
                     amount, reference, recorded_by_user_id)
                 values ($1, $2, $3, $4, 'TIP_COLLECTED', $5, 'Propina recibida', $6)",
            )
            .bind(scope.tenant)
            .bind(req.branch_id)
            .bind(courier_id)
            .bind(job_id)
            .bind(tip)
            .bind(scope.user)
            .execute(&mut *tx)
            .await?;
        }
    }

    let next_status = req.to_status.as_db();
    sqlx::query(
        "update public.delivery_jobs
            set status = $2,
                assigned_courier_id = case when $3 then null else assigned_courier_id end,
                delivered_at = case when $2 = 'DELIVERED' then now() else delivered_at end,
                version = version + 1,
                updated_at = now()
          where id = $1",
    )
    .bind(job_id)
    .bind(next_status)
    .bind(clear_courier)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "insert into public.delivery_status_events
            (tenant_id, branch_id, delivery_job_id, from_status, to_status,
             actor_user_id, reason_code, note)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(job_id)
    .bind(&status_raw)
    .bind(next_status)
    .bind(scope.user)
    .bind(req.reason_code.as_deref())
    .bind(req.note.as_deref())
    .execute(&mut *tx)
    .await?;

    let summary = fetch_job_summary_tx(&mut tx, job_id)
        .await?
        .ok_or(ApiError::Domain(DomainError::NotFound))?;
    tx.commit().await?;
    notify_delivery_status(req.to_status, &summary);
    Ok(Json(summary))
}

fn notify_delivery_status(status: JobStatus, job: &DeliveryJobSummary) {
    let status = match status {
        JobStatus::InTransit => "EN_CAMINO",
        JobStatus::Delivered => "ENTREGADO",
        _ => return,
    };
    let (Ok(url), Ok(secret)) = (
        std::env::var("N8N_DELIVERY_WEBHOOK_URL"),
        std::env::var("N8N_WEBHOOK_SECRET"),
    ) else {
        return;
    };
    if url.trim().is_empty() || secret.trim().is_empty() {
        return;
    }
    let payload = serde_json::json!({
        "status": status,
        "order_number": job.receipt_number.as_ref().unwrap_or(&job.code),
        "customer_name": job.customer_name,
        "customer_phone": job.customer_phone,
        "courier_name": job.assigned_courier_name,
        "eta_minutes": if status == "ENTREGADO" { Some(0) } else { job.eta_minutes },
    });
    tokio::spawn(async move {
        let Ok(client) = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(std::time::Duration::from_secs(3))
            .build()
        else {
            tracing::warn!("No se pudo iniciar el cliente de avisos de domicilio");
            return;
        };
        let result = client
            .post(url.trim())
            .header("X-Webhook-Secret", secret)
            .json(&payload)
            .send()
            .await;
        if !result.is_ok_and(|response| response.status().is_success()) {
            tracing::warn!("Falló el aviso de cambio de estado del domicilio");
        }
    });
}

async fn courier_my_jobs(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<CourierMyJobsResp>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    if !scope.has_permission("delivery:courier") && !scope.has_permission("delivery:read") {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    let courier = sqlx::query_as::<_, DeliveryCourier>(
        "select c.id, c.courier_kind, c.document_type, c.document_last4, c.user_id, c.display_name, c.phone, c.vehicle_type, c.vehicle_plate,
                c.commission_pct, c.commission_fixed, c.active, c.allowed_branch_ids,
                s.id as shift_id, s.status as shift_status, s.started_at as shift_started_at,
                coalesce((
                  select count(*) from public.delivery_jobs j
                   where j.assigned_courier_id = c.id
                     and j.status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED')
                ), 0) as active_jobs
           from public.delivery_couriers c
           left join public.delivery_courier_shifts s
             on s.courier_id = c.id and s.status in ('ACTIVE', 'PAUSED')
          where c.user_id = $1 and c.active and (cardinality(c.allowed_branch_ids)=0 or $2=any(c.allowed_branch_ids))
          limit 1",
    )
    .bind(scope.user)
    .bind(q.branch_id)
    .fetch_optional(&mut *tx)
    .await?;

    let jobs = if let Some(ref c) = courier {
        sqlx::query_as::<_, DeliveryJobSummary>(
            "select j.id, j.branch_id, j.code, j.source_order_id, j.source_channel,
                    j.status, j.delivery_type, j.customer_name, j.customer_phone,
                    j.address_text, j.neighborhood, j.address_reference,
                    j.zone_id, z.name as zone_name,
                    j.order_total, j.delivery_fee, j.cod_expected,
                    j.assigned_courier_id, c.display_name as assigned_courier_name,
                    j.instructions, j.version, j.created_at, j.updated_at, j.delivered_at
               from public.delivery_jobs j
               left join public.delivery_zones z on z.id = j.zone_id
               left join public.delivery_couriers c on c.id = j.assigned_courier_id
              where j.assigned_courier_id = $1
                and j.status in ('ASSIGNED', 'ACCEPTED', 'PICKED_UP', 'IN_TRANSIT', 'ARRIVED', 'RETURNING')
              order by j.created_at asc",
        )
        .bind(c.id)
        .fetch_all(&mut *tx)
        .await?
    } else {
        vec![]
    };

    tx.commit().await?;
    Ok(Json(CourierMyJobsResp { courier, jobs }))
}

// ------------------------------------------------------------------ Recaudo COD y Liquidaciones

async fn record_cash_movement(
    State(app): State<AppState>,
    user: AuthUser,
    Path(job_id): Path<Uuid>,
    Body(req): Body<RecordCashReq>,
) -> ApiResult<(StatusCode, Json<DeliveryCashMovement>)> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:cash")?;

    if !matches!(
        req.movement_type.as_str(),
        "COLLECTED_FROM_CUSTOMER"
            | "CHANGE_GIVEN"
            | "TIP_COLLECTED"
            | "CASH_HANDED_TO_REGISTER"
            | "ADJUSTMENT"
    ) {
        return Err(validation("movement_type inválido"));
    }

    let row = sqlx::query_as::<_, DeliveryCashMovement>(
        "insert into public.delivery_cash_movements
            (tenant_id, branch_id, courier_id, delivery_job_id, movement_type,
             amount, reference, recorded_by_user_id)
         values ($1, $2, $3, $4, $5, $6, $7, $8)
         returning id, courier_id, delivery_job_id, movement_type, amount, reference,
                   settlement_id, occurred_at",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(req.courier_id)
    .bind(job_id)
    .bind(&req.movement_type)
    .bind(req.amount)
    .bind(req.reference.as_deref())
    .bind(scope.user)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn compute_settlement_preview_tx(
    tx: &mut Tx<'_>,
    branch_id: Uuid,
    courier_id: Uuid,
) -> Result<SettlementPreview, ApiError> {
    let courier: Option<(String, Decimal, Decimal)> = sqlx::query_as(
        "select display_name, commission_pct, commission_fixed
           from public.delivery_couriers
          where id = $1",
    )
    .bind(courier_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((courier_name, comm_pct, comm_fixed)) = courier else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    let movements = sqlx::query_as::<_, DeliveryCashMovement>(
        "select id, courier_id, delivery_job_id, movement_type, amount, reference,
                settlement_id, occurred_at
           from public.delivery_cash_movements
          where branch_id = $1 and courier_id = $2 and settlement_id is null
          order by occurred_at asc",
    )
    .bind(branch_id)
    .bind(courier_id)
    .fetch_all(&mut **tx)
    .await?;

    let mut expected_cash = Decimal::ZERO;
    let mut tips_total = Decimal::ZERO;
    for m in &movements {
        match m.movement_type.as_str() {
            "COLLECTED_FROM_CUSTOMER" => expected_cash += m.amount,
            "CHANGE_GIVEN" | "CASH_HANDED_TO_REGISTER" => expected_cash -= m.amount,
            "ADJUSTMENT" => expected_cash += m.amount,
            "TIP_COLLECTED" => tips_total += m.amount,
            _ => {}
        }
    }

    // Entregas completadas sin liquidar (desde el último cierre del domiciliario).
    let last_closed: Option<DateTime<Utc>> = sqlx::query_scalar(
        "select max(closed_at) from public.delivery_settlements
          where branch_id = $1 and courier_id = $2",
    )
    .bind(branch_id)
    .bind(courier_id)
    .fetch_one(&mut **tx)
    .await?;

    let (jobs_delivered, fees_sum, legacy_count, captured): (i64, Decimal, i64, Decimal) = sqlx::query_as(
        "select count(*), coalesce(sum(delivery_fee) filter (where courier_earnings is null),0),
            count(*) filter (where courier_earnings is null), coalesce(sum(courier_earnings),0)
           from public.delivery_jobs
          where branch_id = $1
            and assigned_courier_id = $2
            and status = 'DELIVERED'
            and ($3::timestamptz is null or delivered_at > $3)",
    )
    .bind(branch_id)
    .bind(courier_id)
    .bind(last_closed)
    .fetch_one(&mut **tx)
    .await?;

    let commission_total = captured + if comm_pct == Decimal::ZERO && comm_fixed == Decimal::ZERO {
        fees_sum
    } else {
        (fees_sum * comm_pct / Decimal::from(100)).round_dp(2) + comm_fixed * Decimal::from(legacy_count)
    };

    Ok(SettlementPreview {
        courier_id,
        courier_name,
        jobs_delivered,
        expected_cash,
        tips_total,
        commission_total,
        unsettled_movements: movements,
    })
}

async fn settlement_preview(
    State(app): State<AppState>,
    user: AuthUser,
    Path(courier_id): Path<Uuid>,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<SettlementPreview>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    scope.require_permission("delivery:cash")?;

    let preview = compute_settlement_preview_tx(&mut tx, q.branch_id, courier_id).await?;
    tx.commit().await?;
    Ok(Json(preview))
}

async fn create_settlement(
    State(app): State<AppState>,
    user: AuthUser,
    Body(req): Body<CreateSettlementReq>,
) -> ApiResult<(StatusCode, Json<DeliverySettlement>)> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, req.branch_id).await?;
    scope.require_permission("delivery:cash")?;

    let preview = compute_settlement_preview_tx(&mut tx, req.branch_id, req.courier_id).await?;
    let difference = req.counted_cash - preview.expected_cash;

    let open_shift_id: Option<Uuid> = sqlx::query_scalar(
        "select id from public.delivery_courier_shifts
          where courier_id = $1 and status in ('ACTIVE', 'PAUSED')
          limit 1",
    )
    .bind(req.courier_id)
    .fetch_optional(&mut *tx)
    .await?;

    let settlement_id: Uuid = sqlx::query_scalar(
        "insert into public.delivery_settlements
            (tenant_id, branch_id, courier_id, shift_id, status, jobs_delivered,
             expected_cash, counted_cash, commission_total, tips_total, difference,
             closed_by_user_id, note)
         values ($1, $2, $3, $4, 'CLOSED', $5, $6, $7, $8, $9, $10, $11, $12)
         returning id",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(req.courier_id)
    .bind(open_shift_id)
    .bind(preview.jobs_delivered as i32)
    .bind(preview.expected_cash)
    .bind(req.counted_cash)
    .bind(preview.commission_total)
    .bind(preview.tips_total)
    .bind(difference)
    .bind(scope.user)
    .bind(req.note.as_deref())
    .fetch_one(&mut *tx)
    .await?;

    sqlx::query(
        "update public.delivery_cash_movements
            set settlement_id = $3
          where branch_id = $1 and courier_id = $2 and settlement_id is null",
    )
    .bind(req.branch_id)
    .bind(req.courier_id)
    .bind(settlement_id)
    .execute(&mut *tx)
    .await?;

    if req.close_shift
        && let Some(shift_id) = open_shift_id
    {
        sqlx::query(
            "update public.delivery_courier_shifts
                set status = 'CLOSED', ended_at = now(), close_reason = 'Cierre con liquidación'
              where id = $1",
        )
        .bind(shift_id)
        .execute(&mut *tx)
        .await?;
    }

    let row = sqlx::query_as::<_, DeliverySettlement>(
        "select s.id, s.branch_id, s.courier_id, c.display_name as courier_name,
                s.status, s.jobs_delivered, s.expected_cash, s.counted_cash,
                s.commission_total, s.tips_total, s.difference, s.note, s.closed_at
           from public.delivery_settlements s
           join public.delivery_couriers c on c.id = s.courier_id
          where s.id = $1",
    )
    .bind(settlement_id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(row)))
}

async fn list_settlements(
    State(app): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<Vec<DeliverySettlement>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&app.pool, &user.claims, q.branch_id).await?;
    scope.require_permission("delivery:cash")?;

    let rows = sqlx::query_as::<_, DeliverySettlement>(
        "select s.id, s.branch_id, s.courier_id, c.display_name as courier_name,
                s.status, s.jobs_delivered, s.expected_cash, s.counted_cash,
                s.commission_total, s.tips_total, s.difference, s.note, s.closed_at
           from public.delivery_settlements s
           join public.delivery_couriers c on c.id = s.courier_id
          where s.branch_id = $1
          order by s.closed_at desc
          limit 100",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(Json(rows))
}

pub(crate) fn calculate_fee(mode: &str, base: Decimal, rate: Decimal, km: Option<Decimal>, manual: Option<Decimal>) -> ApiResult<Decimal> {
    match mode {
        "FIXED" | "ZONE" => Ok(base),
        "DISTANCE" => {
            let km = km.filter(|v| *v > Decimal::ZERO && *v <= Decimal::from(9999) && v.scale() <= 2)
                .ok_or_else(|| validation("Ingresa la distancia en km con hasta dos decimales"))?;
            Ok((base + rate * km).round_dp_with_strategy(0, rust_decimal::RoundingStrategy::MidpointAwayFromZero))
        }
        "MANUAL" => manual.filter(|v| *v >= Decimal::ZERO && v.scale() <= 2)
            .ok_or_else(|| validation("Ingresa un valor de domicilio válido")),
        _ => Err(validation("Modalidad de tarifa inválida")),
    }
}

#[test]
fn delivery_pricing_modes() {
    let quote = |mode, km, fee| calculate_fee(mode, 2000.into(), 1500.into(), km, fee);
    assert_eq!(quote("FIXED", None, None).unwrap(), Decimal::from(2000));
    assert_eq!(quote("DISTANCE", Some(Decimal::new(25, 1)), None).unwrap(), Decimal::from(5750));
    assert!(quote("DISTANCE", None, None).is_err());
    assert!(quote("MANUAL", None, Some(Decimal::from(-1))).is_err());
    assert_eq!(quote("MANUAL", None, Some(Decimal::ZERO)).unwrap(), Decimal::ZERO);
}

pub(crate) async fn price_for_order(
    tx: &mut Tx<'_>, settings: &DeliverySettings, subtotal: Decimal, zone_id: Option<Uuid>,
    km: Option<Decimal>, manual: Option<Decimal>,
) -> ApiResult<Decimal> {
    if settings.fee_mode != "ZONE" && zone_id.is_some() {
        return Err(validation("Actualiza la tarifa de la sede"));
    }
    let delivery_fee = if let Some(zone_id) = zone_id {
        let zone = sqlx::query_as::<_, (Decimal, Decimal, Option<Decimal>, bool)>(
            "select fee, min_order, free_from, active
               from public.delivery_zones
              where id = $1 and branch_id = $2",
        )
        .bind(zone_id)
        .bind(settings.branch_id)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or_else(|| validation("La zona seleccionada no existe en esta sede"))?;
        if !zone.3 {
            return Err(state("La zona seleccionada está inactiva"));
        }
        if subtotal < zone.1 {
            return Err(state(format!(
                "El pedido mínimo para esta zona es {}",
                zone.1
            )));
        }
        if let Some(free_from) = zone.2
            && subtotal >= free_from
        {
            Decimal::ZERO
        } else {
            zone.0
        }
    } else if let Some(free_from) = settings.free_delivery_from
        && subtotal >= free_from
    {
        Decimal::ZERO
    } else {
        calculate_fee(&settings.fee_mode, settings.default_fee, settings.fee_per_km,
            km, manual)?
    };
    Ok(delivery_fee)
}
