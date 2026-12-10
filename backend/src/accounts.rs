//! Gestión de cuentas abiertas por mesa o nombre de cliente (M23).

use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::{self, ApiError, DomainError};
use crate::tenancy::{self, Scope};

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableInfo {
    pub id: Uuid,
    pub code: String,
    pub status: String,
    pub account_id: Option<Uuid>,
    pub zone: String,
    pub seats: i32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateTableRequest {
    pub branch_id: Uuid,
    pub code: String,
    #[serde(default)]
    pub zone: Option<String>,
    #[serde(default)]
    pub seats: Option<i32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateTableRequest {
    #[serde(default)]
    pub seats: Option<i32>,
    #[serde(default)]
    pub zone: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateZoneRequest {
    pub branch_id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountLine {
    pub id: Uuid,
    pub product_id: Uuid,
    pub product_name: String,
    pub qty: Decimal,
    pub notes: Option<String>,
    pub added_by: Uuid,
    pub added_by_name: String,
    pub added_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountResponse {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub table_id: Option<Uuid>,
    pub table_code: Option<String>,
    pub account_name: Option<String>,
    pub status: String,
    pub opened_by: Uuid,
    pub opened_by_name: String,
    pub opened_at: DateTime<Utc>,
    pub collected_by_name: Option<String>,
    pub reported_by_name: Option<String>,
    pub unpaid_reason: Option<String>,
    pub total: String,
    pub lines: Vec<AccountLine>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OpenAccountRequest {
    pub id: Uuid,
    pub branch_id: Uuid,
    #[serde(default)]
    pub table_id: Option<Uuid>,
    #[serde(default)]
    pub account_name: Option<String>,
    #[serde(default)]
    pub customer_id: Option<Uuid>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AddLineRequest {
    pub id: Uuid,
    pub product_id: Uuid,
    pub qty: Decimal,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PayAccountRequest {
    pub payments: Vec<crate::sales::SalePayment>,
    #[serde(default)]
    pub tip_amount: Option<Decimal>,
    #[serde(default)]
    pub coupon_code: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ReportUnpaidRequest {
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ResolveAccountRequest {
    pub decision: String,
    pub note: String,
}

// -----------------------------------------------------------------------------
// Mesas
// -----------------------------------------------------------------------------

/// GET /v1/tables?branch_id=
pub async fn list_tables(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
) -> Result<Vec<TableInfo>, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require_permission("pos:order")?;

    #[derive(sqlx::FromRow)]
    struct Row {
        id: Uuid,
        code: String,
        status: String,
        account_id: Option<Uuid>,
        zone: String,
        seats: i32,
    }

    let rows = sqlx::query_as::<_, Row>(
        "select t.id, t.code,
                case when t.status_id = public.tipo_id('MESA', 'LIBRE') then 'LIBRE' else 'OCUPADA' end as status,
                oa.id as account_id,
                t.zone, t.seats
           from restaurant_tables t
           left join open_accounts oa
             on oa.tenant_id = t.tenant_id
            and oa.table_id = t.id
            and oa.status in ('ABIERTA', 'NO_PAGO')
          where t.tenant_id = $1 and t.branch_id = $2 and t.active
          order by t.code asc",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(rows
        .into_iter()
        .map(|r| TableInfo {
            id: r.id,
            code: r.code,
            status: r.status,
            account_id: r.account_id,
            zone: r.zone,
            seats: r.seats,
        })
        .collect())
}

/// POST /v1/tables
pub async fn create_table(
    pool: &PgPool,
    claims: &Claims,
    req: CreateTableRequest,
) -> Result<TableInfo, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, req.branch_id).await?;
    scope.require_permission("settings:write")?;

    let code = req.code.trim();
    if code.is_empty() || code.chars().count() > 20 {
        return Err(error::validation(
            "El código de mesa debe tener entre 1 y 20 caracteres.",
        ));
    }

    let zone = req
        .zone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Salón");
    if zone.chars().count() > 40 {
        return Err(error::validation(
            "El nombre de la zona no puede superar 40 caracteres.",
        ));
    }
    let seats = req.seats.unwrap_or(4);
    if !(1..=30).contains(&seats) {
        return Err(error::validation("Los puestos deben estar entre 1 y 30."));
    }

    let exists: bool = sqlx::query_scalar(
        "select exists (
            select 1 from restaurant_tables
             where tenant_id = $1 and branch_id = $2 and code = $3 and active
         )",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(code)
    .fetch_one(&mut *tx)
    .await?;

    if exists {
        return Err(error::state("Esa mesa ya existe."));
    }

    sqlx::query(
        "insert into salon_zones (tenant_id, branch_id, name)
         values ($1, $2, $3)
         on conflict (branch_id, name) do nothing",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(zone)
    .execute(&mut *tx)
    .await?;

    let id: Uuid = sqlx::query_scalar(
        "insert into restaurant_tables (id, tenant_id, branch_id, code, status_id, zone, seats, active)
         values (gen_random_uuid(), $1, $2, $3, public.tipo_id('MESA', 'LIBRE'), $4, $5, true)
         returning id",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(code)
    .bind(zone)
    .bind(seats)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(TableInfo {
        id,
        code: code.to_string(),
        status: "LIBRE".to_string(),
        account_id: None,
        zone: zone.to_string(),
        seats,
    })
}

/// PATCH /v1/tables/{id}
pub async fn update_table(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
    req: UpdateTableRequest,
) -> Result<TableInfo, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("settings:write")?;

    let current: Option<(Uuid, String, String, i32)> = sqlx::query_as(
        "select branch_id, code, zone, seats
           from restaurant_tables
          where id = $1 and tenant_id = $2 and active",
    )
    .bind(id)
    .bind(scope.tenant)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((branch_id, code, cur_zone, cur_seats)) = current else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    let seats = req.seats.unwrap_or(cur_seats);
    if !(1..=30).contains(&seats) {
        return Err(error::validation("Los puestos deben estar entre 1 y 30."));
    }
    let zone = req
        .zone
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or(cur_zone);
    if zone.chars().count() > 40 {
        return Err(error::validation(
            "El nombre de la zona no puede superar 40 caracteres.",
        ));
    }

    sqlx::query(
        "insert into salon_zones (tenant_id, branch_id, name)
         values ($1, $2, $3)
         on conflict (branch_id, name) do nothing",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(&zone)
    .execute(&mut *tx)
    .await?;

    sqlx::query("update restaurant_tables set seats = $2, zone = $3 where id = $1")
        .bind(id)
        .bind(seats)
        .bind(&zone)
        .execute(&mut *tx)
        .await?;

    let (status, account_id): (String, Option<Uuid>) = sqlx::query_as(
        "select case when t.status_id = public.tipo_id('MESA', 'LIBRE') then 'LIBRE' else 'OCUPADA' end,
                oa.id
           from restaurant_tables t
           left join open_accounts oa
             on oa.tenant_id = t.tenant_id and oa.table_id = t.id and oa.status in ('ABIERTA', 'NO_PAGO')
          where t.id = $1",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(TableInfo {
        id,
        code,
        status,
        account_id,
        zone,
        seats,
    })
}

/// DELETE /v1/tables/{id}
pub async fn delete_table(pool: &PgPool, claims: &Claims, id: Uuid) -> Result<(), ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission("settings:write")?;

    let row: Option<(bool,)> = sqlx::query_as(
        "select (status_id <> public.tipo_id('MESA', 'LIBRE'))
           from restaurant_tables
          where id = $1 and tenant_id = $2 and active
          for update",
    )
    .bind(id)
    .bind(scope.tenant)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((occupied,)) = row else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };

    let has_open_account: bool = sqlx::query_scalar(
        "select exists (
            select 1 from open_accounts
             where tenant_id = $1 and table_id = $2 and status in ('ABIERTA', 'NO_PAGO')
         )",
    )
    .bind(scope.tenant)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    if occupied || has_open_account {
        return Err(error::state(
            "Una mesa con cuenta abierta no se puede quitar hasta que se cobre o se transfiera.",
        ));
    }

    let has_history: bool = sqlx::query_scalar(
        "select exists (select 1 from orders where table_id = $1)
             or exists (select 1 from open_accounts where table_id = $1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;

    if has_history {
        sqlx::query("update restaurant_tables set active = false where id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    } else {
        sqlx::query("delete from restaurant_tables where id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;
    Ok(())
}

/// GET /v1/salon/zones?branch_id=
pub async fn list_zones(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
) -> Result<Vec<String>, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require_permission("pos:order")?;

    let mut zones: Vec<String> = sqlx::query_scalar(
        "select name from salon_zones
          where tenant_id = $1 and branch_id = $2
          order by created_at asc, name asc",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut *tx)
    .await?;

    if zones.is_empty() {
        zones.push("Salón".to_string());
    }

    tx.commit().await?;
    Ok(zones)
}

/// POST /v1/salon/zones
pub async fn create_zone(
    pool: &PgPool,
    claims: &Claims,
    req: CreateZoneRequest,
) -> Result<Vec<String>, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, req.branch_id).await?;
    scope.require_permission("settings:write")?;

    let name = req.name.trim();
    if name.is_empty() || name.chars().count() > 40 {
        return Err(error::validation(
            "El nombre de la zona debe tener entre 1 y 40 caracteres.",
        ));
    }

    // Asegurar que la zona por defecto exista si aún no hay ninguna registrada.
    sqlx::query(
        "insert into salon_zones (tenant_id, branch_id, name)
         values ($1, $2, 'Salón')
         on conflict (branch_id, name) do nothing",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .execute(&mut *tx)
    .await?;

    sqlx::query(
        "insert into salon_zones (tenant_id, branch_id, name)
         values ($1, $2, $3)
         on conflict (branch_id, name) do nothing",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(name)
    .execute(&mut *tx)
    .await?;

    let zones: Vec<String> = sqlx::query_scalar(
        "select name from salon_zones
          where tenant_id = $1 and branch_id = $2
          order by created_at asc, name asc",
    )
    .bind(scope.tenant)
    .bind(req.branch_id)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(zones)
}

/// DELETE /v1/salon/zones?branch_id=&name=
pub async fn delete_zone(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
    name: &str,
) -> Result<Vec<String>, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require_permission("settings:write")?;

    let trimmed = name.trim();
    let has_tables: bool = sqlx::query_scalar(
        "select exists (
            select 1 from restaurant_tables
             where tenant_id = $1 and branch_id = $2 and zone = $3 and active
         )",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(trimmed)
    .fetch_one(&mut *tx)
    .await?;

    if has_tables {
        return Err(error::state(
            "La zona todavía tiene mesas. Quitalas antes de eliminarla.",
        ));
    }

    sqlx::query(
        "delete from salon_zones
          where tenant_id = $1 and branch_id = $2 and name = $3",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(trimmed)
    .execute(&mut *tx)
    .await?;

    let mut zones: Vec<String> = sqlx::query_scalar(
        "select name from salon_zones
          where tenant_id = $1 and branch_id = $2
          order by created_at asc, name asc",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut *tx)
    .await?;

    if zones.is_empty() {
        zones.push("Salón".to_string());
    }

    tx.commit().await?;
    Ok(zones)
}

// -----------------------------------------------------------------------------
// Helper para cargar una cuenta con sus líneas y total cotizado
// -----------------------------------------------------------------------------

#[derive(sqlx::FromRow)]
struct AccountDbRow {
    id: Uuid,
    branch_id: Uuid,
    table_id: Option<Uuid>,
    table_code: Option<String>,
    account_name: Option<String>,
    status: String,
    opened_by: Uuid,
    opened_by_name: String,
    opened_at: DateTime<Utc>,
    collected_by_name: Option<String>,
    reported_by_name: Option<String>,
    unpaid_reason: Option<String>,
    loss_amount: Option<Decimal>,
}

#[derive(sqlx::FromRow)]
struct LineDbRow {
    id: Uuid,
    product_id: Uuid,
    product_name: String,
    qty: Decimal,
    notes: Option<String>,
    added_by: Uuid,
    added_by_name: String,
    added_at: DateTime<Utc>,
}

async fn load_account_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    account_id: Uuid,
) -> Result<AccountResponse, ApiError> {
    let row: Option<AccountDbRow> = sqlx::query_as(
        "select oa.id, oa.branch_id, oa.table_id, rt.code as table_code, oa.account_name,
                oa.status, oa.opened_by, coalesce(u_opened.full_name, '') as opened_by_name, oa.opened_at,
                u_col.full_name as collected_by_name,
                u_rep.full_name as reported_by_name,
                oa.unpaid_reason, oa.loss_amount
           from open_accounts oa
           left join restaurant_tables rt on rt.id = oa.table_id
           left join users u_opened on u_opened.id = oa.opened_by
           left join users u_col on u_col.id = oa.collected_by
           left join users u_rep on u_rep.id = oa.reported_by
          where oa.tenant_id = $1 and oa.id = $2",
    )
    .bind(scope.tenant)
    .bind(account_id)
    .fetch_optional(&mut **tx)
    .await?;

    let row = row.ok_or(DomainError::NotFound)?;

    let lines_db = sqlx::query_as::<_, LineDbRow>(
        "select oal.id, oal.product_id, p.name as product_name, oal.qty, oal.notes,
                oal.added_by, coalesce(u_add.full_name, '') as added_by_name, oal.added_at
           from open_account_lines oal
           join products p on p.id = oal.product_id
           left join users u_add on u_add.id = oal.added_by
          where oal.account_id = $1 and oal.removed_at is null
          order by oal.added_at asc",
    )
    .bind(account_id)
    .fetch_all(&mut **tx)
    .await?;

    let lines: Vec<AccountLine> = lines_db
        .into_iter()
        .map(|l| AccountLine {
            id: l.id,
            product_id: l.product_id,
            product_name: l.product_name,
            qty: l.qty,
            notes: l.notes,
            added_by: l.added_by,
            added_by_name: l.added_by_name,
            added_at: l.added_at,
        })
        .collect();

    let total = if let Some(loss) = row.loss_amount {
        loss.to_string()
    } else if row.status == "COBRADA" {
        let order_total: Option<Decimal> =
            sqlx::query_scalar("select total_amount from orders where id = $1")
                .bind(account_id)
                .fetch_optional(&mut **tx)
                .await?;
        order_total.unwrap_or(Decimal::ZERO).to_string()
    } else if lines.is_empty() {
        "0".to_string()
    } else {
        let quote_items: Vec<crate::sales::SaleItem> = lines
            .iter()
            .map(|l| crate::sales::SaleItem {
                product_id: Some(l.product_id),
                custom_name: None,
                qty: l.qty,
                unit_price_override: None,
                discount_pct: None,
                tier_id: None,
                price_override_reason: None,
                custom_tax: None,
                option_ids: Vec::new(),
                note: None,
            })
            .collect();
        let qreq = crate::sales::QuoteRequest {
            branch_id: row.branch_id,
            items: quote_items,
            tip_amount: None,
            tip_waiter_id: None,
            customer_id: None,
            customer_alias: None,
            coupon_code: None,
            ..Default::default()
        };
        let quote = crate::sales::quote_tx(tx, scope, row.branch_id, qreq).await?;
        quote.total.to_string()
    };

    Ok(AccountResponse {
        id: row.id,
        branch_id: row.branch_id,
        table_id: row.table_id,
        table_code: row.table_code,
        account_name: row.account_name,
        status: row.status,
        opened_by: row.opened_by,
        opened_by_name: row.opened_by_name,
        opened_at: row.opened_at,
        collected_by_name: row.collected_by_name,
        reported_by_name: row.reported_by_name,
        unpaid_reason: row.unpaid_reason,
        total,
        lines,
    })
}

// -----------------------------------------------------------------------------
// Cuentas: Listar y Obtener
// -----------------------------------------------------------------------------

/// GET /v1/accounts?branch_id=&status=
pub async fn list_accounts(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
    status: Option<String>,
) -> Result<Vec<AccountResponse>, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require_permission("pos:order")?;

    let ids: Vec<Uuid> = if let Some(ref s) = status {
        sqlx::query_scalar(
            "select id from open_accounts
              where tenant_id = $1 and branch_id = $2 and status = $3
              order by opened_at desc",
        )
        .bind(scope.tenant)
        .bind(branch_id)
        .bind(s)
        .fetch_all(&mut *tx)
        .await?
    } else {
        sqlx::query_scalar(
            "select id from open_accounts
              where tenant_id = $1 and branch_id = $2 and status in ('ABIERTA', 'NO_PAGO')
              order by opened_at desc",
        )
        .bind(scope.tenant)
        .bind(branch_id)
        .fetch_all(&mut *tx)
        .await?
    };

    let mut res = Vec::with_capacity(ids.len());
    for id in ids {
        res.push(load_account_tx(&mut tx, &scope, id).await?);
    }

    tx.commit().await?;
    Ok(res)
}

/// GET /v1/accounts/{id}
pub async fn get_account(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    let branch_id: Option<Uuid> =
        sqlx::query_scalar("select branch_id from open_accounts where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;

    let branch_id = branch_id.ok_or(DomainError::NotFound)?;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch_id).await?;
    scope.branch = Some(branch_id);
    scope.require_permission("pos:order")?;

    let res = load_account_tx(&mut tx, &scope, id).await?;
    tx.commit().await?;
    Ok(res)
}

// -----------------------------------------------------------------------------
// Abrir cuenta
// -----------------------------------------------------------------------------

type ExistingAccount = (Uuid, Option<Uuid>, Option<String>, Option<Uuid>);

/// POST /v1/accounts
pub async fn open_account(
    pool: &PgPool,
    claims: &Claims,
    req: OpenAccountRequest,
) -> Result<AccountResponse, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, req.branch_id).await?;

    // 1. pos:order
    scope.require_permission("pos:order")?;

    // 2. Sin table_id y sin account_name: 422 ACCOUNT_NEEDS_TARGET
    let account_name = req
        .account_name
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    if req.table_id.is_none() && account_name.is_none() {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_NEEDS_TARGET",
            "Poné el número de mesa o un nombre para la cuenta.",
            None,
        ));
    }

    // 3. table_id con settings.features.uses_tables = false: 422 TABLES_DISABLED
    let settings = crate::settings::load_tx(&mut tx, req.branch_id).await?;
    if req.table_id.is_some() && !settings.features.uses_tables {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "TABLES_DISABLED",
            "Esta sucursal no usa mesas.",
            None,
        ));
    }

    // 4. account_name ya recortado de más de 60 caracteres: 422 ACCOUNT_NAME_INVALID
    if let Some(name) = account_name
        && name.chars().count() > 60
    {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_NAME_INVALID",
            "El nombre tiene hasta 60 letras.",
            None,
        ));
    }

    // 5. Candado y reintentos idempotentes con el mismo id
    sqlx::query("select pg_advisory_xact_lock(hashtextextended($1::text, 0))")
        .bind(req.id)
        .execute(&mut *tx)
        .await?;

    let existing: Option<ExistingAccount> = sqlx::query_as(
        "select branch_id, table_id, account_name, customer_id from open_accounts where id = $1",
    )
    .bind(req.id)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((ex_branch, ex_table, ex_name, ex_cust)) = existing {
        if ex_branch == req.branch_id
            && ex_table == req.table_id
            && ex_name.as_deref() == account_name
            && ex_cust == req.customer_id
        {
            let res = load_account_tx(&mut tx, &scope, req.id).await?;
            tx.commit().await?;
            return Ok(res);
        } else {
            return Err(error::coded(
                StatusCode::CONFLICT,
                "ACCOUNT_ID_REUSED",
                "Ese id ya se usó con otros datos.",
                None,
            ));
        }
    }

    // 6. La mesa debe existir en la sucursal (404) y estar LIBRE: si no, 409 TABLE_BUSY. Se marca OCUPADA.
    if let Some(table_id) = req.table_id {
        let table_row: Option<bool> = sqlx::query_scalar(
            "select (status_id = public.tipo_id('MESA', 'LIBRE'))
               from restaurant_tables
              where id = $1 and branch_id = $2 and tenant_id = $3",
        )
        .bind(table_id)
        .bind(req.branch_id)
        .bind(scope.tenant)
        .fetch_optional(&mut *tx)
        .await?;

        match table_row {
            None => return Err(ApiError::Domain(DomainError::NotFound)),
            Some(false) => {
                return Err(error::coded(
                    StatusCode::CONFLICT,
                    "TABLE_BUSY",
                    "Esa mesa ya tiene una cuenta abierta.",
                    None,
                ));
            }
            Some(true) => {
                sqlx::query(
                    "update restaurant_tables set status_id = public.tipo_id('MESA', 'OCUPADA') where id = $1",
                )
                .bind(table_id)
                .execute(&mut *tx)
                .await?;
            }
        }
    }

    // 7. Inserta con opened_by = scope.user
    sqlx::query(
        "insert into open_accounts (id, tenant_id, branch_id, table_id, account_name, customer_id, status, opened_by, opened_at)
         values ($1, $2, $3, $4, $5, $6, 'ABIERTA', $7, now())",
    )
    .bind(req.id)
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(req.table_id)
    .bind(account_name)
    .bind(req.customer_id)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    let res = load_account_tx(&mut tx, &scope, req.id).await?;
    let audit_after = serde_json::to_value(&res).ok();
    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_OPENED",
        "open_accounts",
        req.id,
        None,
        audit_after,
        None,
    )
    .await?;

    tx.commit().await?;
    Ok(res)
}

// -----------------------------------------------------------------------------
// Agregar y quitar productos
// -----------------------------------------------------------------------------

/// POST /v1/accounts/{id}/lines
pub async fn add_line(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
    req: AddLineRequest,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    let acc: Option<(Uuid, String)> =
        sqlx::query_as("select branch_id, status from open_accounts where id = $1 for update")
            .bind(account_id)
            .fetch_optional(&mut *tx)
            .await?;

    let (branch_id, status) = acc.ok_or(DomainError::NotFound)?;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch_id).await?;
    scope.branch = Some(branch_id);

    scope.require_permission("pos:order")?;

    if status != "ABIERTA" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_OPEN",
            "Esta cuenta ya no está abierta.",
            None,
        ));
    }

    if req.qty <= Decimal::ZERO {
        return Err(error::validation("qty must be > 0"));
    }

    crate::orders::sellable_price(&mut tx, branch_id, req.product_id).await?;

    let existing: Option<(Uuid, Uuid, Decimal)> =
        sqlx::query_as("select account_id, product_id, qty from open_account_lines where id = $1")
            .bind(req.id)
            .fetch_optional(&mut *tx)
            .await?;

    if let Some((ex_acc, ex_prod, ex_qty)) = existing {
        if ex_acc == account_id && ex_prod == req.product_id && ex_qty == req.qty {
            let res = load_account_tx(&mut tx, &scope, account_id).await?;
            tx.commit().await?;
            return Ok(res);
        } else {
            return Err(error::coded(
                StatusCode::CONFLICT,
                "ACCOUNT_LINE_ID_REUSED",
                "Ese id de línea ya se usó con otros datos.",
                None,
            ));
        }
    }

    let notes = req
        .notes
        .as_deref()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty());

    sqlx::query(
        "insert into open_account_lines (id, tenant_id, branch_id, account_id, product_id, qty, notes, added_by, added_at)
         values ($1, $2, $3, $4, $5, $6, $7, $8, now())",
    )
    .bind(req.id)
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(account_id)
    .bind(req.product_id)
    .bind(req.qty)
    .bind(notes)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    let audit_after = serde_json::json!({
        "line_id": req.id,
        "product_id": req.product_id,
        "qty": req.qty,
        "added_by": scope.user,
    });
    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_LINE_ADDED",
        "open_account_lines",
        req.id,
        None,
        Some(audit_after),
        None,
    )
    .await?;

    let res = load_account_tx(&mut tx, &scope, account_id).await?;
    tx.commit().await?;
    Ok(res)
}

/// DELETE /v1/accounts/{id}/lines/{line_id}
pub async fn remove_line(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
    line_id: Uuid,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    let acc: Option<(Uuid, String)> =
        sqlx::query_as("select branch_id, status from open_accounts where id = $1 for update")
            .bind(account_id)
            .fetch_optional(&mut *tx)
            .await?;

    let (branch_id, status) = acc.ok_or(DomainError::NotFound)?;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch_id).await?;
    scope.branch = Some(branch_id);

    scope.require_permission("pos:order")?;

    if status != "ABIERTA" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_OPEN",
            "Esta cuenta ya no está abierta.",
            None,
        ));
    }

    #[derive(sqlx::FromRow)]
    struct ActiveLine {
        id: Uuid,
        product_id: Uuid,
        qty: Decimal,
        notes: Option<String>,
        added_by: Uuid,
        added_at: DateTime<Utc>,
    }

    let line: Option<ActiveLine> = sqlx::query_as(
        "select id, product_id, qty, notes, added_by, added_at
           from open_account_lines
          where id = $1 and account_id = $2 and removed_at is null
          for update",
    )
    .bind(line_id)
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;

    let line = line.ok_or(DomainError::NotFound)?;

    sqlx::query(
        "update open_account_lines
            set removed_by = $1, removed_at = now()
          where id = $2",
    )
    .bind(scope.user)
    .bind(line_id)
    .execute(&mut *tx)
    .await?;

    let audit_before = serde_json::json!({
        "line_id": line.id,
        "product_id": line.product_id,
        "qty": line.qty,
        "notes": line.notes,
        "added_by": line.added_by,
        "added_at": line.added_at,
    });
    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_LINE_REMOVED",
        "open_account_lines",
        line_id,
        Some(audit_before),
        None,
        None,
    )
    .await?;

    let res = load_account_tx(&mut tx, &scope, account_id).await?;
    tx.commit().await?;
    Ok(res)
}

// -----------------------------------------------------------------------------
// Cobrar cuenta
// -----------------------------------------------------------------------------

/// POST /v1/accounts/{id}/pay
pub async fn pay_account(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
    req: PayAccountRequest,
) -> Result<crate::sales::SaleResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    // 1. pos:collect_open
    scope.require_permission("pos:collect_open")?;

    // 2. Bloqueá la cuenta con for update
    #[derive(sqlx::FromRow)]
    struct AccountLock {
        branch_id: Uuid,
        table_id: Option<Uuid>,
        customer_id: Option<Uuid>,
        status: String,
        opened_by: Uuid,
    }

    let acc: Option<AccountLock> = sqlx::query_as(
        "select branch_id, table_id, customer_id, status, opened_by
           from open_accounts
          where id = $1
            for update",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;

    let acc = acc.ok_or(DomainError::NotFound)?;
    let branch = acc.branch_id;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch).await?;
    scope.branch = Some(branch);

    // 3. Si ya está COBRADA: devolvé 200 con sales::load_response(tx, id)
    if acc.status == "COBRADA" {
        let sale = crate::sales::load_response(&mut tx, account_id).await?;
        tx.commit().await?;
        return Ok(sale);
    }

    // 4. Si no está ABIERTA: 409 ACCOUNT_NOT_OPEN
    if acc.status != "ABIERTA" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_OPEN",
            "Esta cuenta ya no está abierta.",
            None,
        ));
    }

    // 5. Sin líneas activas: 422 ACCOUNT_EMPTY
    #[derive(sqlx::FromRow)]
    struct ActiveItem {
        product_id: Uuid,
        qty: Decimal,
    }

    let active_lines = sqlx::query_as::<_, ActiveItem>(
        "select product_id, qty
           from open_account_lines
          where account_id = $1 and removed_at is null
          order by added_at asc",
    )
    .bind(account_id)
    .fetch_all(&mut *tx)
    .await?;

    if active_lines.is_empty() {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_EMPTY",
            "La cuenta no tiene productos.",
            None,
        ));
    }

    // 6. Turno de caja:
    //    1. el turno abierto de quien cobra, con cash::open_session_tx;
    //    2. si no tiene, y hay exactamente un turno abierto en la sucursal, ese;
    //    3. si no: 409 ACCOUNT_NEEDS_CASH_SESSION.
    let turno: Uuid = if let Some(s) = crate::cash::open_session_tx(&mut tx, &scope, branch).await?
    {
        s
    } else {
        let open_sessions: Vec<Uuid> = sqlx::query_scalar(
            "select id from cash_sessions where branch_id = $1 and closed_at is null for share",
        )
        .bind(branch)
        .fetch_all(&mut *tx)
        .await?;

        if open_sessions.len() == 1 {
            open_sessions[0]
        } else {
            return Err(error::coded(
                StatusCode::CONFLICT,
                "ACCOUNT_NEEDS_CASH_SESSION",
                "Para cobrar tiene que haber una caja abierta. Pedile al cajero que abra su turno.",
                None,
            ));
        }
    };

    // 7. Cotizá con sales::quote_tx y armá un SaleRequest
    let sale_items: Vec<crate::sales::SaleItem> = active_lines
        .iter()
        .map(|l| crate::sales::SaleItem {
            product_id: Some(l.product_id),
            custom_name: None,
            qty: l.qty,
            unit_price_override: None,
            discount_pct: None,
            tier_id: None,
            price_override_reason: None,
            custom_tax: None,
            option_ids: Vec::new(),
            note: None,
        })
        .collect();

    let qreq = crate::sales::QuoteRequest {
        branch_id: branch,
        items: sale_items.clone(),
        tip_amount: req.tip_amount,
        tip_waiter_id: None,
        customer_id: acc.customer_id,
        customer_alias: None,
        coupon_code: req.coupon_code.clone(),
        ..Default::default()
    };
    let quote = crate::sales::quote_tx(&mut tx, &scope, branch, qreq).await?;

    let sale_req = crate::sales::SaleRequest {
        id: account_id,
        branch_id: branch,
        items: sale_items,
        payments: req.payments,
        quoted_total: quote.total,
        tip_amount: req.tip_amount,
        tip_waiter_id: None,
        customer_id: acc.customer_id,
        customer_alias: None,
        coupon_code: req.coupon_code,
        credit_plan: None,
        credit_override_reason: None,
        ..Default::default()
    };

    crate::sales::validate(&sale_req)?;

    // 8. Llamá a sales::checkout_with_session_tx
    let checkout =
        crate::sales::checkout_with_session_tx(&mut tx, &scope, &sale_req, Some(turno)).await?;

    let sale_resp = match checkout {
        crate::sales::Checkout::Created(s) | crate::sales::Checkout::Replayed(s) => s,
    };

    // 9. update orders set table_id = <mesa>, waiter_id = <opened_by>, sale_type_id = public.tipo_id('VENTA','MESA')
    if let Some(table_id) = acc.table_id {
        sqlx::query(
            "update orders
                set table_id = $1,
                    waiter_id = $2,
                    sale_type_id = public.tipo_id('VENTA', 'MESA')
              where id = $3",
        )
        .bind(table_id)
        .bind(acc.opened_by)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "update orders
                set waiter_id = $1
              where id = $2",
        )
        .bind(acc.opened_by)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
    }

    // 10. Marcá la cuenta COBRADA con collected_by = scope.user, collected_at y closed_at. Liberá la mesa.
    sqlx::query(
        "update open_accounts
            set status = 'COBRADA',
                collected_by = $1,
                collected_at = now(),
                closed_at = now()
          where id = $2",
    )
    .bind(scope.user)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    if let Some(table_id) = acc.table_id {
        sqlx::query(
            "update restaurant_tables
                set status_id = public.tipo_id('MESA', 'LIBRE')
              where id = $1",
        )
        .bind(table_id)
        .execute(&mut *tx)
        .await?;
    }

    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_PAID",
        "open_accounts",
        account_id,
        Some(serde_json::json!({ "status": "ABIERTA" })),
        Some(serde_json::json!({ "status": "COBRADA", "collected_by": scope.user })),
        None,
    )
    .await?;

    tx.commit().await?;
    Ok(sale_resp)
}

// -----------------------------------------------------------------------------
// Reportar que no pagó
// -----------------------------------------------------------------------------

/// POST /v1/accounts/{id}/report-unpaid
pub async fn report_unpaid(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
    req: ReportUnpaidRequest,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    // 1. pos:order
    scope.require_permission("pos:order")?;

    let acc: Option<(Uuid, String)> =
        sqlx::query_as("select branch_id, status from open_accounts where id = $1 for update")
            .bind(account_id)
            .fetch_optional(&mut *tx)
            .await?;

    let (branch_id, status) = acc.ok_or(DomainError::NotFound)?;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch_id).await?;
    scope.branch = Some(branch_id);

    // 2. Cuenta ABIERTA
    if status != "ABIERTA" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_OPEN",
            "Esta cuenta ya no está abierta.",
            None,
        ));
    }

    // 3. reason de 3 a 200 caracteres: 422 ACCOUNT_REASON_REQUIRED
    let reason = req.reason.trim();
    let len = reason.chars().count();
    if !(3..=200).contains(&len) {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_REASON_REQUIRED",
            "Escribí qué pasó (mínimo 3 letras).",
            None,
        ));
    }

    // 4. Pasa a NO_PAGO con reported_by, reported_at y unpaid_reason. La mesa sigue OCUPADA.
    sqlx::query(
        "update open_accounts
            set status = 'NO_PAGO',
                reported_by = $1,
                reported_at = now(),
                unpaid_reason = $2
          where id = $3",
    )
    .bind(scope.user)
    .bind(reason)
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_REPORTED_UNPAID",
        "open_accounts",
        account_id,
        Some(serde_json::json!({ "status": "ABIERTA" })),
        Some(
            serde_json::json!({ "status": "NO_PAGO", "reported_by": scope.user, "reason": reason }),
        ),
        None,
    )
    .await?;

    let res = load_account_tx(&mut tx, &scope, account_id).await?;
    tx.commit().await?;
    Ok(res)
}

// -----------------------------------------------------------------------------
// Decidir sobre cuenta no pagada
// -----------------------------------------------------------------------------

/// POST /v1/accounts/{id}/resolve
pub async fn resolve_account(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
    req: ResolveAccountRequest,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    // 1. pos:resolve_unpaid
    scope.require_permission("pos:resolve_unpaid")?;

    #[derive(sqlx::FromRow)]
    struct UnpaidAccount {
        branch_id: Uuid,
        table_id: Option<Uuid>,
        status: String,
        reported_by: Option<Uuid>,
    }

    let acc: Option<UnpaidAccount> = sqlx::query_as(
        "select branch_id, table_id, status, reported_by
           from open_accounts
          where id = $1
            for update",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;

    let acc = acc.ok_or(DomainError::NotFound)?;
    let branch = acc.branch_id;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch).await?;
    scope.branch = Some(branch);

    // 2. Cuenta NO_PAGO, si no: 409 ACCOUNT_NOT_REPORTED
    if acc.status != "NO_PAGO" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_REPORTED",
            "Esta cuenta no está reportada como no pagada.",
            None,
        ));
    }

    // 3. decision inválida: 422 ACCOUNT_DECISION_INVALID
    let decision = req.decision.trim();
    if !matches!(decision, "REABRIR" | "CORTESIA" | "PERDIDA") {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_DECISION_INVALID",
            "Decisión inválida.",
            None,
        ));
    }

    // 4. note de 3 a 200 caracteres: 422 ACCOUNT_NOTE_REQUIRED
    let note = req.note.trim();
    let len = note.chars().count();
    if !(3..=200).contains(&len) {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "ACCOUNT_NOTE_REQUIRED",
            "Escribí el motivo de tu decisión.",
            None,
        ));
    }

    // 5. Si reported_by == scope.user y el rol no es DUENO: 403 ACCOUNT_SELF_RESOLVE
    if acc.reported_by == Some(scope.user) && scope.role != "DUENO" {
        return Err(error::coded(
            StatusCode::FORBIDDEN,
            "ACCOUNT_SELF_RESOLVE",
            "Quien reportó la cuenta no puede decidir sobre ella.",
            None,
        ));
    }

    if decision == "REABRIR" {
        // 6. REABRIR: vuelve a ABIERTA (la mesa sigue OCUPADA)
        sqlx::query(
            "update open_accounts
                set status = 'ABIERTA',
                    resolved_by = $1,
                    resolved_at = now(),
                    resolution_note = $2
              where id = $3",
        )
        .bind(scope.user)
        .bind(note)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
    } else {
        // 7. CORTESIA o PERDIDA: cotizá la cuenta y guardá loss_amount. Descontá stock.
        #[derive(sqlx::FromRow)]
        struct LineItem {
            product_id: Uuid,
            qty: Decimal,
        }

        let lines = sqlx::query_as::<_, LineItem>(
            "select product_id, qty
               from open_account_lines
              where account_id = $1 and removed_at is null
              order by added_at asc",
        )
        .bind(account_id)
        .fetch_all(&mut *tx)
        .await?;

        let quote_items: Vec<crate::sales::SaleItem> = lines
            .iter()
            .map(|l| crate::sales::SaleItem {
                product_id: Some(l.product_id),
                custom_name: None,
                qty: l.qty,
                unit_price_override: None,
                discount_pct: None,
                tier_id: None,
                price_override_reason: None,
                custom_tax: None,
                option_ids: Vec::new(),
                note: None,
            })
            .collect();

        let qreq = crate::sales::QuoteRequest {
            branch_id: branch,
            items: quote_items,
            tip_amount: None,
            tip_waiter_id: None,
            customer_id: None,
            customer_alias: None,
            coupon_code: None,
            ..Default::default()
        };
        let quote = crate::sales::quote_tx(&mut tx, &scope, branch, qreq).await?;
        let loss_amount = quote.total;

        let mut product_totals: std::collections::HashMap<Uuid, Decimal> =
            std::collections::HashMap::new();
        for line in &lines {
            *product_totals
                .entry(line.product_id)
                .or_insert(Decimal::ZERO) += line.qty;
        }

        let location_id = crate::locations::default_location_id_tx(&mut tx, branch).await?;
        for (product_id, total_qty) in product_totals {
            crate::inventory::apply_delta_tx(
                &mut tx,
                &scope,
                crate::inventory::StockDelta {
                    branch_id: branch,
                    location_id,
                    product_id,
                    delta: -total_qty,
                    movement: "AJUSTE_SALIDA",
                    unit_cost: None,
                    lot_id: None,
                    ref_type: "CUENTA_ABIERTA",
                    ref_id: account_id,
                    cause: Some(note.to_string()),
                },
            )
            .await?;
        }

        sqlx::query(
            "update open_accounts
                set status = $1,
                    loss_amount = $2,
                    resolved_by = $3,
                    resolved_at = now(),
                    resolution_note = $4,
                    closed_at = now()
              where id = $5",
        )
        .bind(decision)
        .bind(loss_amount)
        .bind(scope.user)
        .bind(note)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;

        if let Some(table_id) = acc.table_id {
            sqlx::query(
                "update restaurant_tables
                    set status_id = public.tipo_id('MESA', 'LIBRE')
                  where id = $1",
            )
            .bind(table_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_RESOLVED",
        "open_accounts",
        account_id,
        Some(serde_json::json!({ "status": "NO_PAGO" })),
        Some(serde_json::json!({ "status": decision, "resolved_by": scope.user, "note": note })),
        None,
    )
    .await?;

    let res = load_account_tx(&mut tx, &scope, account_id).await?;
    tx.commit().await?;
    Ok(res)
}

// -----------------------------------------------------------------------------
// Anular cuenta
// -----------------------------------------------------------------------------

/// POST /v1/accounts/{id}/cancel
pub async fn cancel_account(
    pool: &PgPool,
    claims: &Claims,
    account_id: Uuid,
) -> Result<AccountResponse, ApiError> {
    let (mut scope, mut tx) = tenancy::begin(pool, claims).await?;

    // 1. pos:order. Cuenta ABIERTA
    scope.require_permission("pos:order")?;

    #[derive(sqlx::FromRow)]
    struct AccountToCancel {
        branch_id: Uuid,
        table_id: Option<Uuid>,
        status: String,
    }

    let acc: Option<AccountToCancel> = sqlx::query_as(
        "select branch_id, table_id, status
           from open_accounts
          where id = $1
            for update",
    )
    .bind(account_id)
    .fetch_optional(&mut *tx)
    .await?;

    let acc = acc.ok_or(DomainError::NotFound)?;
    let branch = acc.branch_id;
    tenancy::ensure_branch_tx(&mut tx, &scope, branch).await?;
    scope.branch = Some(branch);

    if acc.status != "ABIERTA" {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "ACCOUNT_NOT_OPEN",
            "Esta cuenta ya no está abierta.",
            None,
        ));
    }

    // 2. Si tiene líneas activas, además pos:refund, si no: 403
    let active_lines_count: i64 = sqlx::query_scalar(
        "select count(*) from open_account_lines where account_id = $1 and removed_at is null",
    )
    .bind(account_id)
    .fetch_one(&mut *tx)
    .await?;

    if active_lines_count > 0 {
        scope.require_permission("pos:refund")?;
    }

    // 3. Pasa a ANULADA, con closed_at. Libera la mesa.
    sqlx::query(
        "update open_accounts
            set status = 'ANULADA',
                closed_at = now()
          where id = $1",
    )
    .bind(account_id)
    .execute(&mut *tx)
    .await?;

    if let Some(table_id) = acc.table_id {
        sqlx::query(
            "update restaurant_tables
                set status_id = public.tipo_id('MESA', 'LIBRE')
              where id = $1",
        )
        .bind(table_id)
        .execute(&mut *tx)
        .await?;
    }

    crate::audit::record_tx(
        &mut tx,
        &scope,
        "ACCOUNT_CANCELLED",
        "open_accounts",
        account_id,
        Some(serde_json::json!({ "status": "ABIERTA" })),
        Some(serde_json::json!({ "status": "ANULADA" })),
        None,
    )
    .await?;

    let res = load_account_tx(&mut tx, &scope, account_id).await?;
    tx.commit().await?;
    Ok(res)
}
