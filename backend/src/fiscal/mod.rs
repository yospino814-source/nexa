//! Facturación electrónica: documento equivalente POS electrónico y notas
//! crédito POS.
//!
//! La venta (y la devolución aprobada) deja su documento en `fiscal_documents`
//! como PENDIENTE, en la misma transacción.
//!
//! NEXA conserva la cola sin emitir. El simulador se limita a pruebas.

#[cfg(test)]
mod db_tests;

pub(crate) mod c14n;
mod cufe;
pub(crate) mod delivery;
#[allow(dead_code)]
pub(crate) mod dian_client;
pub(crate) mod dian_worker;
#[allow(dead_code)]
pub(crate) mod representation;
#[allow(dead_code)]
pub(crate) mod signer;
#[allow(dead_code)]
pub(crate) mod ubl;

use std::time::Duration;

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha384};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::{self, ApiError, DomainError};
use crate::routes::{Body, Path, Query};
use crate::tenancy::{self, Action};
use crate::{AppState, db};

type Tx<'a> = Transaction<'a, Postgres>;
type ApiResult<T> = Result<T, ApiError>;
type CustomerRow = (String, Option<String>, Option<String>, Option<String>);
type OriginalRow = (String, i64, DateTime<Utc>, Option<String>, String);
type NumberingRow = (
    String,
    Option<String>,
    i64,
    Option<i64>,
    Option<NaiveDate>,
    Option<NaiveDate>,
);

/// Intentos antes de dejar un documento quieto para revisión manual.
const MAX_ATTEMPTS: i32 = 12;

// ------------------------------------------------------------------ modelo

#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    pub code: String,
    pub description: String,
    pub qty: Decimal,
    /// Base después de descuentos, sin impuesto.
    pub line_total: Decimal,
    pub tax_rate: Decimal,
    pub tax_amount: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Payment {
    /// Código del medio en Nexa: EFECTIVO, DATAFONO, QR, TRANSFERENCIA, CREDITO, SALDO.
    pub method: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Customer {
    pub name: String,
    pub doc_type: Option<String>,
    pub doc_number: String,
    pub email: Option<String>,
}

#[derive(Debug, Clone)]
pub struct PosDoc {
    pub id: Uuid,
    pub resolution_number: String,
    pub prefix: String,
    pub number: i64,
    pub cashier: String,
    pub terminal: String,
    pub address: String,
    pub notes: Option<String>,
    pub customer: Option<Customer>,
    pub lines: Vec<Line>,
    pub payments: Vec<Payment>,
}

#[derive(Debug, Clone)]
pub struct CreditNote {
    pub id: Uuid,
    pub resolution_number: String,
    pub prefix: String,
    pub number: i64,
    pub reason: String,
    pub ref_prefix: String,
    pub ref_number: i64,
    pub ref_date: NaiveDate,
    pub ref_cude: String,
    /// Devuelve toda la venta (anulación) o una parte.
    pub full: bool,
    pub customer: Option<Customer>,
    pub lines: Vec<Line>,
    pub payments: Vec<Payment>,
}

/// Resultado de un envío o consulta al proveedor.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Accepted {
        cude: String,
        provider_uuid: Option<String>,
        qr_url: Option<String>,
        pdf_url: Option<String>,
    },
    /// La DIAN lo está procesando: se consulta de nuevo.
    InProcess { cude: Option<String> },
    /// Rechazado por la DIAN o por el proveedor (datos): no se reintenta solo.
    Rejected { reason: String },
    /// Puede que ya se haya enviado: consultar antes de reenviar.
    CheckStatus { error: String },
    /// Falla temporal (red, proveedor caído, credenciales): se reintenta.
    Retry { error: String },
}

/// CUDE de mentira para el modo SIMULADO (SHA-384, mismo largo que el real).
fn simulated_cude(tenant: Uuid, prefix: &str, number: i64, total: Decimal) -> String {
    let digest = Sha384::digest(format!("SIMULADO|{tenant}|{prefix}{number}|{total}").as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

// ------------------------------------------------------------------ datos

#[derive(sqlx::FromRow)]
struct DocRow {
    tenant_id: Uuid,
    branch_id: Uuid,
    order_id: Uuid,
    refund_id: Option<Uuid>,
    doc_type: String,
    prefix: String,
    number: i64,
    status: String,
    attempts: i32,
}

#[derive(sqlx::FromRow)]
struct SettingsRow {
    provider: String,
    pos_address: Option<String>,
}

async fn load_lines_for_order(tx: &mut Tx<'_>, order: Uuid) -> Result<Vec<Line>, sqlx::Error> {
    let rows: Vec<(String, String, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select coalesce(p.sku, left(coalesce(oi.product_id::text, 'LIBRE'), 8)),
                coalesce(oi.custom_name, p.name),
                oi.qty, oi.line_total, oi.tax_rate, oi.tax_amount
           from order_items oi
           left join products p on p.id = oi.product_id
          where oi.order_id = $1 and oi.line_total >= 0
          order by oi.created_at, oi.id",
    )
    .bind(order)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(code, description, qty, line_total, tax_rate, tax_amount)| Line {
                code,
                description,
                qty,
                line_total,
                tax_rate,
                tax_amount,
            },
        )
        .collect())
}

async fn load_customer(tx: &mut Tx<'_>, order: Uuid) -> Result<Option<Customer>, sqlx::Error> {
    let row: Option<CustomerRow> = sqlx::query_as(
        "select c.name, c.doc_type, c.doc_number, c.email
           from orders o join customers c on c.id = o.customer_id
          where o.id = $1",
    )
    .bind(order)
    .fetch_optional(&mut **tx)
    .await?;
    // Sin documento de identidad es consumidor final.
    Ok(row.and_then(|(name, doc_type, doc_number, email)| {
        doc_number.map(|n| Customer {
            name,
            doc_type,
            doc_number: n,
            email,
        })
    }))
}

async fn resolution(
    tx: &mut Tx<'_>,
    branch: Uuid,
    doc_type: &str,
) -> Result<Option<String>, sqlx::Error> {
    sqlx::query_scalar(
        "select resolution_number from document_sequences where branch_id = $1 and doc_type = $2",
    )
    .bind(branch)
    .bind(doc_type)
    .fetch_optional(&mut **tx)
    .await
    .map(Option::flatten)
}

enum Built {
    Pos(PosDoc),
    Note(CreditNote),
}

/// Arma el documento a partir de la venta o la devolución. `Err(texto)` =
/// falta algo para poder enviarlo (se reintenta más tarde).
async fn build(
    tx: &mut Tx<'_>,
    id: Uuid,
    d: &DocRow,
    s: &SettingsRow,
) -> Result<Result<Built, String>, sqlx::Error> {
    let (cashier, terminal): (Option<String>, Option<String>) = sqlx::query_as(
        "select u.full_name, r.code
           from orders o
           left join cash_sessions cs on cs.id = o.cash_session_id
           left join users u on u.id = cs.opened_by
           left join cash_registers r on r.id = cs.register_id
          where o.id = $1",
    )
    .bind(d.order_id)
    .fetch_optional(&mut **tx)
    .await?
    .unwrap_or((None, None));
    let branch_name: String = sqlx::query_scalar("select name from branches where id = $1")
        .bind(d.branch_id)
        .fetch_one(&mut **tx)
        .await?;
    let customer = load_customer(tx, d.order_id).await?;
    let payments: Vec<Payment> = sqlx::query_as::<_, (String, Decimal)>(
        "select t.tima_codigo, p.amount from payments p join tbl_tipos_maestra t on t.tima_id = p.method_id
          where p.order_id = $1 order by p.created_at",
    )
    .bind(d.order_id)
    .fetch_all(&mut **tx)
    .await?
    .into_iter()
    .map(|(method, amount)| Payment { method, amount })
    .collect();
    let needs_resolution = s.provider != "SIMULADO";

    if d.doc_type == "POS" {
        let res = resolution(tx, d.branch_id, "POS").await?;
        if needs_resolution && res.is_none() {
            return Ok(Err(
                "falta cargar la resolución de numeración POS de la DIAN".into(),
            ));
        }
        let lines = load_lines_for_order(tx, d.order_id).await?;
        if lines.is_empty() {
            return Ok(Err("la venta no tiene líneas con valor".into()));
        }
        return Ok(Ok(Built::Pos(PosDoc {
            id,
            resolution_number: res.unwrap_or_default(),
            prefix: d.prefix.clone(),
            number: d.number,
            cashier: cashier.unwrap_or_else(|| "Caja".into()),
            terminal: terminal.unwrap_or_else(|| "CAJA-1".into()),
            address: s
                .pos_address
                .clone()
                .filter(|a| !a.is_empty())
                .unwrap_or(branch_name),
            notes: None,
            customer,
            lines,
            payments,
        })));
    }

    // Nota crédito de una devolución.
    let Some(refund) = d.refund_id else {
        return Ok(Err("nota crédito sin devolución".into()));
    };
    // T-12: la DIAN no exige resolución de numeración para Notas Crédito (Res. 000165/2023 Art. 42).
    let res = resolution(tx, d.branch_id, "DEVOLUCION").await?;
    let original: Option<OriginalRow> = sqlx::query_as(
        "select f.prefix, f.number, f.created_at, f.cude, t.tima_codigo
           from fiscal_documents f join tbl_tipos_maestra t on t.tima_id = f.status_id
          where f.order_id = $1 and f.doc_type = 'POS' and f.refund_id is null",
    )
    .bind(d.order_id)
    .fetch_optional(&mut **tx)
    .await?;
    let Some((ref_prefix, ref_number, ref_at, Some(ref_cude), status)) = original else {
        return Ok(Err(
            "esperando que la DIAN acepte el documento POS original".into(),
        ));
    };
    if status != "ACEPTADO" {
        return Ok(Err(
            "esperando que la DIAN acepte el documento POS original".into(),
        ));
    }
    let rows: Vec<(String, String, Decimal, Decimal, Decimal, Decimal)> = sqlx::query_as(
        "select coalesce(p.sku, left(coalesce(oi.product_id::text, 'LIBRE'), 8)), coalesce(oi.custom_name, p.name),
                ri.qty, ri.line_total, oi.tax_rate, ri.tax_amount
           from refund_items ri
           join order_items oi on oi.id = ri.order_item_id
           left join products p on p.id = oi.product_id
          where ri.refund_id = $1 and ri.line_total > 0",
    )
    .bind(refund)
    .fetch_all(&mut **tx)
    .await?;
    let lines: Vec<Line> = rows
        .into_iter()
        .map(
            |(code, description, qty, line_total, tax_rate, tax_amount)| Line {
                code,
                description,
                qty,
                line_total,
                tax_rate,
                tax_amount,
            },
        )
        .collect();
    let (reason, method, refund_total, order_total): (Option<String>, Option<String>, Decimal, Decimal) = sqlx::query_as(
        "select r.reason, r.method, r.total, o.total_amount from refunds r join orders o on o.id = r.order_id where r.id = $1",
    )
    .bind(refund)
    .fetch_one(&mut **tx)
    .await?;
    Ok(Ok(Built::Note(CreditNote {
        id,
        resolution_number: res.unwrap_or_default(),
        prefix: d.prefix.clone(),
        number: d.number,
        reason: reason.unwrap_or_else(|| "Devolución".into()),
        ref_prefix,
        ref_number,
        ref_date: bogota_date(ref_at),
        ref_cude,
        full: refund_total >= order_total,
        customer,
        lines,
        payments: vec![Payment {
            method: method.unwrap_or_else(|| "EFECTIVO".into()),
            amount: refund_total,
        }],
    })))
}

pub(crate) fn backoff(attempts: i32) -> chrono::Duration {
    // 30 s, 1 min, 2 min… hasta 1 hora.
    let secs = 30i64.saturating_mul(1i64 << attempts.clamp(0, 7));
    chrono::Duration::seconds(secs.min(3600))
}

/// Envía o consulta un documento. Devuelve el estado en que quedó.
pub async fn process_one(
    pool: &PgPool,
    id: Uuid,
    tenant: Uuid,
    branch: Uuid,
) -> anyhow::Result<String> {
    let mut tx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    let d: DocRow = sqlx::query_as(
        "select f.tenant_id, f.branch_id, f.order_id, f.refund_id, f.doc_type, f.prefix, f.number,
                t.tima_codigo as status, f.attempts
           from fiscal_documents f join tbl_tipos_maestra t on t.tima_id = f.status_id
          where f.id = $1 for update of f",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    let s: SettingsRow = sqlx::query_as("select provider, pos_address from fiscal_settings where branch_id = $1")
        .bind(d.branch_id)
        .fetch_one(&mut *tx)
        .await?;
    if !(s.provider == "SIMULADO" && cfg!(test)) {
        // Si el negocio habilitó emisión directa DIAN en fiscal_issuers, despachar por SOAP real
        let mode: Option<String> = sqlx::query_scalar(
            "select emission_mode from fiscal_issuers where tenant_id = $1",
        )
        .bind(tenant)
        .fetch_optional(&mut *tx)
        .await?;
        tx.commit().await?;
        if let Some(m) = mode.filter(|m| m == "HABILITACION" || m == "PRODUCCION") {
            return Ok(dian_worker::transmit_real_dian_document(pool, tenant, branch, id, &m).await?);
        }
        return Ok(d.status);
    }
    let built = build(&mut tx, id, &d, &s).await?;
    tx.commit().await?;
    let outcome = match (&built, s.provider.as_str()) {
        (Err(why), _) => Outcome::Retry { error: why.clone() },
        (Ok(b), "SIMULADO") => {
            let total = match b {
                Built::Pos(p) => p.lines.iter().map(|l| l.line_total + l.tax_amount).sum(),
                Built::Note(n) => n.lines.iter().map(|l| l.line_total + l.tax_amount).sum(),
            };
            Outcome::Accepted {
                cude: simulated_cude(d.tenant_id, &d.prefix, d.number, total),
                provider_uuid: None,
                qr_url: None,
                pdf_url: None,
            }
        }
        _ => return Ok(d.status),
    };

    let mut tx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    let attempts = d.attempts + 1;
    let (status, cude, provider_uuid, qr, pdf, error, next) = match &outcome {
        Outcome::Accepted {
            cude,
            provider_uuid,
            qr_url,
            pdf_url,
        } => (
            "ACEPTADO",
            Some(cude.clone()),
            provider_uuid.clone(),
            qr_url.clone(),
            pdf_url.clone(),
            None,
            Utc::now(),
        ),
        Outcome::InProcess { cude } => (
            "EN_PROCESO",
            cude.clone(),
            None,
            None,
            None,
            Some("la DIAN lo está procesando".to_string()),
            Utc::now() + chrono::Duration::seconds(60),
        ),
        Outcome::Rejected { reason } => (
            "RECHAZADO",
            None,
            None,
            None,
            None,
            Some(reason.clone()),
            Utc::now(),
        ),
        Outcome::Retry { error } | Outcome::CheckStatus { error } => (
            "PENDIENTE",
            None,
            None,
            None,
            None,
            Some(error.clone()),
            Utc::now() + backoff(d.attempts),
        ),
    };
    sqlx::query(
        "update fiscal_documents
            set status_id = public.tipo_id('DOCF', $2), attempts = $3, last_error = $4, next_attempt_at = $5,
                cude = coalesce($6, cude), provider_uuid = coalesce($7, provider_uuid),
                qr_url = coalesce($8, qr_url), pdf_url = coalesce($9, pdf_url), provider = $10,
                sent_at = coalesce(sent_at, case when $2 <> 'PENDIENTE' then now() end),
                accepted_at = case when $2 = 'ACEPTADO' then now() else accepted_at end,
                updated_at = now()
          where id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(attempts)
    .bind(&error)
    .bind(next)
    .bind(&cude)
    .bind(&provider_uuid)
    .bind(&qr)
    .bind(&pdf)
    .bind(&s.provider)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    if attempts >= MAX_ATTEMPTS && status == "PENDIENTE" {
        tracing::warn!(%id, error = ?error, "documento fiscal sin enviar tras varios intentos");
    }
    Ok(status.to_string())
}

/// Procesa los documentos que tocan. Devuelve cuántos tomó.
pub async fn process_due(
    pool: &PgPool,
    limit: i32,
) -> anyhow::Result<usize> {
    let due: Vec<(Uuid, Uuid, Uuid)> =
        sqlx::query_as("select id, tenant_id, branch_id from private.fiscal_claim_due($1)")
            .bind(limit)
            .fetch_all(pool)
            .await?;
    for (id, tenant, branch) in &due {
        if let Err(e) = process_one(pool, *id, *tenant, *branch).await {
            tracing::error!(%id, error = %e, "falló el envío de un documento fiscal");
        }
    }
    Ok(due.len())
}

fn worker_enabled() -> bool {
    !matches!(std::env::var("FISCAL_WORKER").as_deref(), Ok("0" | "false"))
}

/// Envía ya lo pendiente, sin esperar el ciclo: se llama al terminar una
/// venta o una devolución para que el tiquete salga con su CUDE y su QR.
pub fn kick(pool: &PgPool) {
    if !worker_enabled() {
        return;
    }
    let pool = pool.clone();
    tokio::spawn(async move {
        if let Err(e) = process_due(&pool, 20).await {
            tracing::error!(error = %e, "falló el envío inmediato de documentos fiscales");
        }
    });
}

/// Proceso de fondo: cada 10 s envía lo pendiente. Se apaga con `FISCAL_WORKER=0`.
pub fn spawn_worker(pool: PgPool) {
    if !worker_enabled() {
        return;
    }
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(10));
        loop {
            tick.tick().await;
            if let Err(e) = process_due(&pool, 20).await {
                tracing::error!(error = %e, "falló el ciclo de facturación electrónica");
            }
            if let Err(e) = delivery::process_due_deliveries(&pool, 20).await {
                tracing::error!(error = %e, "falló el ciclo de entrega de correos fiscales");
            }
        }
    });
}

// ------------------------------------------------------------------ API

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/v1/fiscal/settings", get(get_settings).put(put_settings))
        .route("/v1/fiscal/documents", get(list_documents))
        .route("/v1/fiscal/documents/{id}/retry", post(retry_document))
        .route(
            "/v1/fiscal/documents/{id}/artifacts",
            get(dian_worker::list_document_artifacts),
        )
        .route(
            "/v1/fiscal/documents/{id}/artifacts/{kind}",
            get(dian_worker::download_document_artifact),
        )
        .route(
            "/v1/fiscal/documents/{id}/deliveries",
            get(delivery::list_document_deliveries),
        )
        .route(
            "/v1/fiscal/documents/{id}/deliveries/resend",
            post(delivery::resend_document_delivery),
        )
        .route("/v1/fiscal/orders/{order_id}", get(order_document))
        .route("/v1/fiscal/preview", post(preview))
        .route("/v1/fiscal/test", post(test_connection))
        .route("/v1/fiscal/issuer", get(dian_worker::get_issuer).put(dian_worker::put_issuer))
        .route("/v1/fiscal/resolutions", get(dian_worker::list_resolutions).post(dian_worker::create_resolution))
        .route("/v1/fiscal/certificates", get(dian_worker::list_certificates).post(dian_worker::upload_certificate))
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct Numbering {
    pub prefix: String,
    pub resolution_number: Option<String>,
    /// Próximo número a usar (solo al cambiar de resolución).
    pub next_number: Option<i64>,
    pub range_to: Option<i64>,
    pub resolution_date: Option<NaiveDate>,
    pub valid_until: Option<NaiveDate>,
}

#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct FiscalSettings {
    pub branch_id: Uuid,
    pub provider: String,
    pub enabled: bool,
    pub pos_address: Option<String>,
    pub pos: Option<Numbering>,
    pub credit_notes: Option<Numbering>,
}

#[derive(Deserialize)]
struct BranchQuery {
    branch_id: Uuid,
}

async fn numbering(
    tx: &mut Tx<'_>,
    branch: Uuid,
    doc_type: &str,
) -> Result<Option<Numbering>, sqlx::Error> {
    let row: Option<NumberingRow> = sqlx::query_as(
        "select prefix, resolution_number, next_number, range_to, resolution_date, valid_until
           from document_sequences where branch_id = $1 and doc_type = $2",
    )
    .bind(branch)
    .bind(doc_type)
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(
        |(prefix, resolution_number, next, range_to, resolution_date, valid_until)| Numbering {
            prefix,
            resolution_number,
            next_number: Some(next),
            range_to,
            resolution_date,
            valid_until,
        },
    ))
}

pub async fn settings(
    pool: &PgPool,
    claims: &crate::auth::Claims,
    branch: Uuid,
) -> ApiResult<FiscalSettings> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch).await?;
    scope.require(Action::Read)?;
    let s: Option<(String, bool, Option<String>)> =
        sqlx::query_as("select provider, enabled, pos_address from fiscal_settings where branch_id = $1")
            .bind(branch)
            .fetch_optional(&mut *tx)
            .await?;
    let pos = numbering(&mut tx, branch, "POS").await?;
    let credit_notes = numbering(&mut tx, branch, "DEVOLUCION").await?;
    tx.commit().await?;
    let (provider, enabled, pos_address) = s.unwrap_or(("NEXA".into(), false, None));
    let simulation = cfg!(test) && provider == "SIMULADO";
    let provider = if simulation { provider } else { "NEXA".into() };
    let enabled = simulation && enabled;
    Ok(FiscalSettings {
        branch_id: branch,
        provider,
        enabled,
        pos_address,
        pos,
        credit_notes,
    })
}

fn validate(s: &FiscalSettings) -> ApiResult<()> {
    if !(cfg!(test) && s.provider == "SIMULADO") && (s.provider != "NEXA" || s.enabled) {
        return Err(error::validation("La emisión electrónica de NEXA aún no está habilitada"));
    }
    for (name, n) in [("pos", &s.pos), ("credit_notes", &s.credit_notes)] {
        let Some(n) = n else { continue };
        let p = n.prefix.trim();
        if p.is_empty() || p.len() > 4 || !p.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err(error::validation(format!(
                "{name}.prefix: de 1 a 4 letras o números"
            )));
        }
        if n.resolution_number
            .as_deref()
            .is_some_and(|r| !r.chars().all(|c| c.is_ascii_digit()) || r.is_empty())
        {
            return Err(error::validation(format!(
                "{name}.resolution_number: solo números"
            )));
        }
        if n.next_number.is_some_and(|x| x < 1) || n.range_to.is_some_and(|x| x < 1) {
            return Err(error::validation(format!("{name}: números positivos")));
        }
        if let (Some(a), Some(b)) = (n.next_number, n.range_to)
            && a > b
        {
            return Err(error::validation(format!(
                "{name}: el próximo número está fuera del rango autorizado"
            )));
        }
    }
    Ok(())
}

async fn upsert_numbering(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    branch: Uuid,
    doc_type: &str,
    n: &Numbering,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into document_sequences (tenant_id, branch_id, doc_type, prefix, next_number, range_to, resolution_number, resolution_date, valid_until)
         values ($1, $2, $3, $4, coalesce($5, 1), $6, $7, $8, $9)
         on conflict (branch_id, doc_type) do update set
            prefix = excluded.prefix, range_to = excluded.range_to, resolution_number = excluded.resolution_number,
            resolution_date = excluded.resolution_date, valid_until = excluded.valid_until,
            next_number = coalesce($5, document_sequences.next_number)",
    )
    .bind(tenant)
    .bind(branch)
    .bind(doc_type)
    .bind(n.prefix.trim().to_uppercase())
    .bind(n.next_number)
    .bind(n.range_to)
    .bind(&n.resolution_number)
    .bind(n.resolution_date)
    .bind(n.valid_until)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub async fn save_settings(
    pool: &PgPool,
    claims: &crate::auth::Claims,
    s: &FiscalSettings,
) -> ApiResult<()> {
    validate(s)?;
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, s.branch_id).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    sqlx::query(
        "insert into fiscal_settings (tenant_id, branch_id, provider, enabled, pos_address)
         values ($1, $2, $3, $4, $5)
         on conflict (branch_id) do update set provider = excluded.provider, enabled = excluded.enabled,
            pos_address = excluded.pos_address, updated_at = now()",
    )
    .bind(scope.tenant)
    .bind(s.branch_id)
    .bind(&s.provider)
    .bind(s.enabled)
    .bind(s.pos_address.as_deref().map(str::trim).filter(|c| !c.is_empty()))
    .execute(&mut *tx)
    .await?;
    if let Some(n) = &s.pos {
        upsert_numbering(&mut tx, scope.tenant, s.branch_id, "POS", n).await?;
    }
    if let Some(n) = &s.credit_notes {
        upsert_numbering(&mut tx, scope.tenant, s.branch_id, "DEVOLUCION", n).await?;
    }
    crate::audit::record_tx(
        &mut tx,
        &scope,
        "UPDATE",
        "fiscal_settings",
        s.branch_id,
        None,
        Some(serde_json::json!({ "provider": s.provider, "enabled": s.enabled })),
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

async fn get_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<FiscalSettings>> {
    Ok(Json(
        settings(&state.pool, &user.claims, q.branch_id).await?,
    ))
}

async fn put_settings(
    State(state): State<AppState>,
    user: AuthUser,
    Body(s): Body<FiscalSettings>,
) -> ApiResult<Json<FiscalSettings>> {
    save_settings(&state.pool, &user.claims, &s).await?;
    Ok(Json(
        settings(&state.pool, &user.claims, s.branch_id).await?,
    ))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FiscalDocument {
    pub id: Uuid,
    pub order_id: Uuid,
    pub refund_id: Option<Uuid>,
    pub doc_type: String,
    pub dian_doc_code: Option<String>,
    pub prefix: String,
    pub number: i64,
    pub status: String,
    pub provider: Option<String>,
    pub cude: Option<String>,
    pub track_id: Option<String>,
    pub dian_status_code: Option<String>,
    pub dian_status_message: Option<String>,
    pub qr_url: Option<String>,
    pub pdf_url: Option<String>,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
    pub accepted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct DocsQuery {
    branch_id: Uuid,
    status: Option<String>,
}

async fn list_documents(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<DocsQuery>,
) -> ApiResult<Json<Vec<FiscalDocument>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&state.pool, &user.claims, q.branch_id).await?;
    scope.require(Action::Read)?;
    let rows = sqlx::query_as::<_, FiscalDocument>(
        "select f.id, f.order_id, f.refund_id, f.doc_type, f.dian_doc_code, f.prefix, f.number,
                t.tima_codigo as status, f.provider, f.cude, f.track_id,
                f.dian_status_code, f.dian_status_message, f.qr_url, f.pdf_url,
                f.attempts, f.last_error, f.created_at, f.accepted_at
           from fiscal_documents f join tbl_tipos_maestra t on t.tima_id = f.status_id
          where f.branch_id = $1 and ($2::text is null or t.tima_codigo = $2)
          order by f.created_at desc limit 200",
    )
    .bind(q.branch_id)
    .bind(&q.status)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

/// Vuelve a poner en cola un documento rechazado o detenido (tras corregir datos).
pub async fn retry(pool: &PgPool, claims: &crate::auth::Claims, id: Uuid) -> ApiResult<()> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    // T-32 (PERM-02): Evaluar existencia bajo RLS (404) antes de responder 409 por emisión desactivada.
    let doc_branch: Option<Uuid> =
        sqlx::query_scalar("select branch_id from fiscal_documents where id = $1")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?;
    let Some(branch_id) = doc_branch else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };
    let dian_active: bool = sqlx::query_scalar(
        "select exists (
           select 1 from fiscal_issuers
            where tenant_id = $1 and emission_mode in ('HABILITACION', 'PRODUCCION')
         )",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;
    let sim_active: bool = if cfg!(test) {
        sqlx::query_scalar(
            "select coalesce((select enabled from fiscal_settings where branch_id = $1), false)",
        )
        .bind(branch_id)
        .fetch_one(&mut *tx)
        .await?
    } else {
        false
    };
    if !dian_active && !sim_active {
        return Err(error::state("Emisión electrónica desactivada"));
    }
    let n = sqlx::query(
        "update fiscal_documents
            set status_id = public.tipo_id('DOCF', 'PENDIENTE'),
                attempts = 0,
                next_attempt_at = now(),
                lease_expires_at = null,
                updated_at = now()
          where id = $1 and status_id in (public.tipo_id('DOCF', 'RECHAZADO'), public.tipo_id('DOCF', 'PENDIENTE'))",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if n == 0 {
        return Err(error::state(
            "solo se reintentan documentos pendientes o rechazados",
        ));
    }
    tx.commit().await?;
    Ok(())
}

async fn retry_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(id): Path<Uuid>,
) -> ApiResult<Json<serde_json::Value>> {
    retry(&state.pool, &user.claims, id).await?;
    kick(&state.pool);
    Ok(Json(serde_json::json!({ "status": "PENDIENTE" })))
}

/// Documento POS de una venta, con el QR listo para imprimir en el tiquete.
#[derive(Debug, Serialize)]
pub struct OrderDocument {
    pub id: Uuid,
    pub status: String,
    pub provider: Option<String>,
    pub number: String,
    pub cude: Option<String>,
    pub qr_url: Option<String>,
    /// QR de `qr_url` en SVG (solo cuando la DIAN ya lo aceptó).
    pub qr_svg: Option<String>,
    pub pdf_url: Option<String>,
    pub last_error: Option<String>,
}

type OrderDocRow = (
    Uuid,
    String,
    Option<String>,
    String,
    i64,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

pub async fn document_of_order(
    pool: &PgPool,
    claims: &crate::auth::Claims,
    order: Uuid,
) -> ApiResult<Option<OrderDocument>> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require(Action::Read)?;
    let row: Option<OrderDocRow> = sqlx::query_as(
        "select f.id, t.tima_codigo, f.provider, f.prefix, f.number, f.cude, f.qr_url, f.pdf_url, f.last_error
           from fiscal_documents f join tbl_tipos_maestra t on t.tima_id = f.status_id
          where f.order_id = $1 and f.doc_type = 'POS' and f.refund_id is null",
    )
    .bind(order)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row.map(
        |(id, status, provider, prefix, number, cude, qr_url, pdf_url, last_error)| OrderDocument {
            id,
            qr_svg: qr_url
                .as_deref()
                .filter(|_| status == "ACEPTADO")
                .and_then(crate::whatsapp::qr_svg),
            number: format!("{prefix}-{number}"),
            status,
            provider,
            cude,
            qr_url,
            pdf_url,
            last_error,
        },
    ))
}

async fn order_document(
    State(state): State<AppState>,
    user: AuthUser,
    Path(order_id): Path<Uuid>,
) -> ApiResult<Json<Option<OrderDocument>>> {
    Ok(Json(
        document_of_order(&state.pool, &user.claims, order_id).await?,
    ))
}

/// T-02 + T-17: Congela un snapshot fiscal inmutable de la venta dentro de la misma transacción SQL
/// que confirma el pago: emisor, adquirente, líneas (con tax_code y free_of_charge), propina voluntaria
/// (excluida del valor fiscal a pagar), pagos y verificación de la tolerancia DIAN por grupo.
pub(crate) async fn snapshot_order_tx(
    tx: &mut Tx<'_>,
    order_id: Uuid,
    prefix: &str,
    number: i64,
    dian_doc_code: &str,
) -> Result<serde_json::Value, sqlx::Error> {
    let issuer: Option<(String, Option<String>, Option<String>, Option<String>, Option<bool>)> =
        sqlx::query_as(
            "select t.name, t.business_name, t.nit, t.dv::text, t.iva_responsible
               from orders o
               join tenants t on t.id = o.tenant_id
              where o.id = $1",
        )
        .bind(order_id)
        .fetch_optional(&mut **tx)
        .await?;

    let order_totals: (Decimal, Decimal, Decimal, Decimal, Decimal) = sqlx::query_as(
        "select o.subtotal,
                coalesce((select sum(oi.discount_manual + oi.discount_promotion + oi.discount_order + oi.discount_coupon)
                            from order_items oi where oi.order_id = o.id), 0),
                coalesce((select sum(oi.tax_amount) from order_items oi where oi.order_id = o.id), 0),
                coalesce(o.tip_amount, 0),
                o.total_amount
           from orders o
          where o.id = $1",
    )
    .bind(order_id)
    .fetch_one(&mut **tx)
    .await?;

    let customer = load_customer(tx, order_id).await?;

    let item_rows: Vec<(String, String, Decimal, Decimal, Decimal, String, Decimal, Decimal)> =
        sqlx::query_as(
            "select coalesce(p.sku, left(coalesce(oi.product_id::text, 'LIBRE'), 8)),
                    coalesce(oi.custom_name, p.name, 'Producto'),
                    oi.qty, oi.unit_price, oi.line_total,
                    coalesce(oi.tax_code, '01'), oi.tax_rate, oi.tax_amount
               from order_items oi
               left join products p on p.id = oi.product_id
              where oi.order_id = $1 and oi.line_total >= 0
              order by oi.created_at, oi.id",
        )
        .bind(order_id)
        .fetch_all(&mut **tx)
        .await?;

    let payment_rows: Vec<(String, Decimal)> = sqlx::query_as(
        "select t.tima_codigo, p.amount
           from payments p
           join tbl_tipos_maestra t on t.tima_id = p.method_id
          where p.order_id = $1
          order by p.created_at",
    )
    .bind(order_id)
    .fetch_all(&mut **tx)
    .await?;

    let (subtotal, discount_amount, tax_amount, tip_amount, total_amount) = order_totals;
    let fiscal_payable = (total_amount - tip_amount).max(Decimal::ZERO);
    let now_bogota = chrono::Utc::now().with_timezone(&bogota_offset());

    // Tolerancia DIAN (FEV 1.9 sec. 13.3) por grupo (tributo, tarifa).
    let mut groups: std::collections::BTreeMap<(String, String), (Decimal, Decimal, Decimal)> =
        Default::default();
    for (_, _, _, _, lt, code, rate, tax) in &item_rows {
        let g = groups.entry((code.clone(), rate.to_string())).or_default();
        g.0 += *lt;
        g.1 += *tax;
        g.2 = *rate;
    }
    let tolerance_ok = groups.values().all(|(base, sum_tax, rate)| {
        crate::money::within_dian_tax_tolerance(*sum_tax, *base, *rate)
    });

    let lines_json: Vec<serde_json::Value> = item_rows
        .into_iter()
        .map(
            |(code, description, qty, unit_price, line_total, tax_code, tax_rate, tax_amount)| {
                serde_json::json!({
                    "code": code,
                    "description": description,
                    "qty": qty.to_string(),
                    "unit_price": unit_price.to_string(),
                    "line_total": line_total.to_string(),
                    "tax_code": tax_code,
                    "tax_rate": tax_rate.to_string(),
                    "tax_amount": tax_amount.to_string(),
                    "free_of_charge": line_total.is_zero(),
                })
            },
        )
        .collect();

    let payments_json: Vec<serde_json::Value> = payment_rows
        .into_iter()
        .map(|(method, amount)| serde_json::json!({ "method": method, "amount": amount.to_string() }))
        .collect();

    let issuer_json = issuer.map(|(name, business_name, nit, dv, iva_responsible)| {
        serde_json::json!({
            "name": name,
            "business_name": business_name,
            "nit": nit,
            "dv": dv,
            "iva_responsible": iva_responsible,
        })
    });

    let customer_json = customer.map(|c| {
        serde_json::json!({
            "name": c.name,
            "doc_type": c.doc_type,
            "doc_number": c.doc_number,
            "email": c.email,
        })
    });

    Ok(serde_json::json!({
        "schema_version": 1,
        "dian_doc_code": dian_doc_code,
        "prefix": prefix,
        "number": number,
        "issue_date": now_bogota.format("%Y-%m-%d").to_string(),
        "issue_time": now_bogota.format("%H:%M:%S%:z").to_string(),
        "issuer": issuer_json,
        "customer": customer_json,
        "lines": lines_json,
        "payments": payments_json,
        "tax_tolerance_ok": tolerance_ok,
        "totals": {
            "subtotal": subtotal.to_string(),
            "discount_amount": discount_amount.to_string(),
            "tax_amount": tax_amount.to_string(),
            "tip_amount": tip_amount.to_string(),
            "fiscal_payable_amount": fiscal_payable.to_string(),
            "order_total_with_tip": total_amount.to_string(),
        }
    }))
}

/// T-02: Congela el snapshot inmutable de una Nota Crédito / Devolución al crearla.
pub(crate) async fn snapshot_refund_tx(
    tx: &mut Tx<'_>,
    refund_id: Uuid,
    order_id: Uuid,
    prefix: &str,
    number: i64,
) -> Result<serde_json::Value, sqlx::Error> {
    let issuer: Option<(String, Option<String>, Option<String>, Option<String>, Option<bool>)> =
        sqlx::query_as(
            "select t.name, t.business_name, t.nit, t.dv::text, t.iva_responsible
               from orders o
               join tenants t on t.id = o.tenant_id
              where o.id = $1",
        )
        .bind(order_id)
        .fetch_optional(&mut **tx)
        .await?;

    let orig_doc: Option<(String, i64, Option<String>, Option<String>, Option<String>)> =
        sqlx::query_as(
            "select prefix, number, dian_doc_code, cude,
                    coalesce(snapshot_json->>'issue_date', to_char(created_at at time zone 'America/Bogota', 'YYYY-MM-DD'))
               from fiscal_documents
              where order_id = $1 and doc_type = 'POS' and refund_id is null
              limit 1",
        )
        .bind(order_id)
        .fetch_optional(&mut **tx)
        .await?;

    let ref_row: (Option<String>, Option<String>, Decimal, Decimal, Decimal) = sqlx::query_as(
        "select reason, method, subtotal, tax_amount, total from refunds where id = $1",
    )
    .bind(refund_id)
    .fetch_one(&mut **tx)
    .await?;

    let customer = load_customer(tx, order_id).await?;
    let rows: Vec<(String, String, Decimal, Decimal, Decimal, String, Decimal, Decimal)> =
        sqlx::query_as(
            "select coalesce(p.sku, left(coalesce(oi.product_id::text, 'LIBRE'), 8)),
                    coalesce(oi.custom_name, p.name, 'Producto'),
                    ri.qty, oi.unit_price, ri.line_total,
                    coalesce(oi.tax_code, '01'), oi.tax_rate, ri.tax_amount
               from refund_items ri
               join order_items oi on oi.id = ri.order_item_id
               left join products p on p.id = oi.product_id
              where ri.refund_id = $1 and ri.line_total >= 0",
        )
        .bind(refund_id)
        .fetch_all(&mut **tx)
        .await?;

    let (reason, method, subtotal, tax_amount, total) = ref_row;
    let now_bogota = chrono::Utc::now().with_timezone(&bogota_offset());

    let lines_json: Vec<serde_json::Value> = rows
        .into_iter()
        .map(
            |(code, description, qty, unit_price, line_total, tax_code, tax_rate, tax_amount)| {
                serde_json::json!({
                    "code": code,
                    "description": description,
                    "qty": qty.to_string(),
                    "unit_price": unit_price.to_string(),
                    "line_total": line_total.to_string(),
                    "tax_code": tax_code,
                    "tax_rate": tax_rate.to_string(),
                    "tax_amount": tax_amount.to_string(),
                    "free_of_charge": line_total.is_zero(),
                })
            },
        )
        .collect();

    let issuer_json = issuer.map(|(name, business_name, nit, dv, iva_responsible)| {
        serde_json::json!({
            "name": name,
            "business_name": business_name,
            "nit": nit,
            "dv": dv,
            "iva_responsible": iva_responsible,
        })
    });

    let billing_ref_json = orig_doc.map(|(op, onum, ocode, ocude, odate)| {
        serde_json::json!({
            "invoice_number": format!("{op}{onum}"),
            "invoice_uuid": ocude,
            "invoice_dian_doc_code": ocode.unwrap_or_else(|| "20".into()),
            "invoice_issue_date": odate.unwrap_or_else(|| now_bogota.format("%Y-%m-%d").to_string()),
            "discrepancy_code": "1",
        })
    });

    Ok(serde_json::json!({
        "schema_version": 1,
        "dian_doc_code": "91",
        "prefix": prefix,
        "number": number,
        "issue_date": now_bogota.format("%Y-%m-%d").to_string(),
        "issue_time": now_bogota.format("%H:%M:%S%:z").to_string(),
        "reason": reason.unwrap_or_else(|| "Devolución".into()),
        "method": method.unwrap_or_else(|| "EFECTIVO".into()),
        "issuer": issuer_json,
        "billing_reference": billing_ref_json,
        "customer": customer.map(|c| serde_json::json!({
            "name": c.name,
            "doc_type": c.doc_type,
            "doc_number": c.doc_number,
            "email": c.email,
        })),
        "lines": lines_json,
        "totals": {
            "subtotal": subtotal.to_string(),
            "tax_amount": tax_amount.to_string(),
            "total": total.to_string(),
        }
    }))
}

/// Zona horaria oficial de Colombia (UTC-5, sin horario de verano).
pub(crate) fn bogota_offset() -> chrono::FixedOffset {
    chrono::FixedOffset::west_opt(5 * 3600).expect("UTC-5 offset is valid")
}

/// Fecha calendario en hora oficial colombiana (America/Bogota).
pub(crate) fn bogota_date(ts: DateTime<Utc>) -> NaiveDate {
    ts.with_timezone(&bogota_offset()).date_naive()
}

/// Diagnóstico real de preparación DIAN para el emisor y la sede: verifica bóveda,
/// modo de emisión, software ID/PIN, TestSetId (en Habilitación), certificado vigente y resoluciones.
async fn test_connection(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<serde_json::Value>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&state.pool, &user.claims, q.branch_id).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let issuer: Option<(String, Option<String>, bool, Option<String>)> = sqlx::query_as(
        "select emission_mode, software_id, (software_pin_enc is not null), test_set_id
           from fiscal_issuers where tenant_id = $1",
    )
    .bind(scope.tenant)
    .fetch_optional(&mut *tx)
    .await?;

    let mode = issuer
        .as_ref()
        .map(|(m, _, _, _)| m.as_str())
        .unwrap_or("DISABLED")
        .to_string();

    let cert_valid: bool = if mode == "HABILITACION" || mode == "PRODUCCION" {
        sqlx::query_scalar(
            "select exists (
               select 1 from fiscal_certificates
                where tenant_id = $1 and environment = $2 and active and valid_until > now()
             )",
        )
        .bind(scope.tenant)
        .bind(&mode)
        .fetch_one(&mut *tx)
        .await?
    } else {
        false
    };

    let active_resolutions: Vec<String> = sqlx::query_scalar(
        "select doc_type from fiscal_resolutions
          where branch_id = $1 and active
            and valid_from <= (now() at time zone 'America/Bogota')::date
            and valid_until >= (now() at time zone 'America/Bogota')::date",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;

    let vault_ok = std::env::var("FISCAL_VAULT_KEY")
        .map(|v| v.trim().len() >= 16)
        .unwrap_or(false);
    let has_software_id = issuer
        .as_ref()
        .and_then(|(_, sid, _, _)| sid.as_deref())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let has_software_pin = issuer.as_ref().map(|(_, _, p, _)| *p).unwrap_or(false);
    let has_test_set_id = issuer
        .as_ref()
        .and_then(|(_, _, _, ts)| ts.as_deref())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);

    let mut missing: Vec<&'static str> = Vec::new();
    if mode == "DISABLED" {
        missing.push("Modo de emisión en DISABLED (activa HABILITACION o PRODUCCION)");
    }
    if !vault_ok {
        missing.push("Variable FISCAL_VAULT_KEY no configurada en el servidor");
    }
    if !has_software_id {
        missing.push("Falta Software ID de la DIAN");
    }
    if !has_software_pin {
        missing.push("Falta Software PIN de la DIAN");
    }
    if mode == "HABILITACION" && !has_test_set_id {
        missing.push("Falta TestSetId para el ambiente de Habilitación");
    }
    if (mode == "HABILITACION" || mode == "PRODUCCION") && !cert_valid {
        missing.push("Falta certificado digital .p12 vigente para este ambiente");
    }
    if active_resolutions.is_empty() {
        missing.push("Falta al menos una resolución DIAN vigente en la sede (FEV_01 o DEE_POS_20)");
    }

    let ok = missing.is_empty();
    let message = if ok {
        format!("Configuración DIAN lista para operar en modo {mode}.")
    } else {
        missing.join(" · ")
    };

    Ok(Json(serde_json::json!({
        "ok": ok,
        "provider": "NEXA",
        "emission_mode": mode,
        "active_resolutions": active_resolutions,
        "missing": missing,
        "message": message,
    })))
}

async fn preview(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
    Body(input): Body<ubl::Preview>,
) -> ApiResult<Json<serde_json::Value>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&state.pool, &user.claims, q.branch_id).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let issuer = sqlx::query_as::<_, crate::settings::BusinessInfo>(
        "select name, business_name, nit, dv::text as dv, iva_responsible from tenants where id = $1"
    ).bind(scope.tenant).fetch_one(&mut *tx).await?;
    tx.commit().await?;
    ubl::preview(&issuer, &input).map(Json).map_err(error::validation)
}
