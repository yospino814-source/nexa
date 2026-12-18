//! Endpoints administrativos de configuración DIAN (`fiscal_issuers`, `fiscal_resolutions`,
//! `fiscal_certificates`) y pipeline real de transmisión SOAP desde `snapshot_json`.

use std::path::PathBuf;

use axum::extract::{Path, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::IntoResponse;
use axum::Json;
use base64::{Engine, engine::general_purpose::STANDARD as B64};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::db;
use crate::error::{self, ApiError, DomainError};
use crate::fiscal::ApiResult;
use crate::tenancy::Action;
use crate::fiscal::cufe::Environment;
use crate::fiscal::dian_client::{
    DianHttpClient, SOAP_ACTION_GET_STATUS_ZIP, SOAP_ACTION_SEND_BILL_SYNC,
    SOAP_ACTION_SEND_TEST_SET, body_get_status_zip, body_send_bill_sync, body_send_test_set_async,
    build_soap_envelope, endpoint_for, pack_dian_zip,
};
use crate::fiscal::representation::{
    GraphicDocument, GraphicLine, GraphicTaxBreakdown, render_graphic_html, render_graphic_pdf,
    save_artifact_local,
};
use crate::fiscal::signer::{
    OpensslPkcs12Signer, build_wsse_security_header, decrypt_vault_secret, encrypt_vault_secret,
    sha256_hex, sign_ubl_xades_epes,
};
use crate::fiscal::ubl::{
    UblBillingRef, UblCustomer, UblIssuer, UblLine, UblPayment, UblResolution,
    build_attached_document_xml, build_credit_note_xml, build_invoice_xml,
    round_half_even_div_100, tax_scheme_name,
};
use crate::AppState;
use crate::routes::{Body, Query};
use crate::tenancy;

fn vault_master_key() -> ApiResult<Vec<u8>> {
    let key = std::env::var("FISCAL_VAULT_KEY").unwrap_or_default();
    if key.len() < 16 {
        return Err(error::state(
            "FISCAL_VAULT_KEY no está configurada en el servidor (mínimo 16 caracteres)",
        ));
    }
    Ok(key.into_bytes())
}

pub(super) fn artifacts_base_dir() -> PathBuf {
    std::env::var("FISCAL_ARTIFACTS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("/var/lib/nexa/fiscal"))
}

// 1. GET / PUT /v1/fiscal/issuer (admin-only, RLS, nunca expone software_pin)

#[derive(Debug, Serialize)]
pub struct FiscalIssuerView {
    pub software_id: Option<String>,
    pub has_software_pin: bool,
    pub test_set_id: Option<String>,
    pub emission_mode: String,
    pub fiscal_responsibilities: Vec<String>,
    pub municipality_code: Option<String>,
    pub department_code: Option<String>,
    pub commercial_registry: Option<String>,
    pub address: Option<String>,
    pub email: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct FiscalIssuerInput {
    pub software_id: Option<String>,
    pub software_pin: Option<String>,
    pub test_set_id: Option<String>,
    pub emission_mode: String,
    pub fiscal_responsibilities: Vec<String>,
    pub municipality_code: Option<String>,
    pub department_code: Option<String>,
    pub commercial_registry: Option<String>,
    pub address: Option<String>,
    pub email: Option<String>,
}

pub(super) async fn get_issuer(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<FiscalIssuerView>> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let row: Option<(
        Option<String>,
        bool,
        Option<String>,
        String,
        Vec<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "select software_id, (software_pin_enc is not null), test_set_id, emission_mode,
                fiscal_responsibilities, municipality_code, department_code,
                commercial_registry, address, email
           from fiscal_issuers where tenant_id = $1",
    )
    .bind(scope.tenant)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let view = match row {
        Some((
            software_id,
            has_software_pin,
            test_set_id,
            emission_mode,
            fiscal_responsibilities,
            municipality_code,
            department_code,
            commercial_registry,
            address,
            email,
        )) => FiscalIssuerView {
            software_id,
            has_software_pin,
            test_set_id,
            emission_mode,
            fiscal_responsibilities,
            municipality_code,
            department_code,
            commercial_registry,
            address,
            email,
        },
        None => FiscalIssuerView {
            software_id: None,
            has_software_pin: false,
            test_set_id: None,
            emission_mode: "DISABLED".into(),
            fiscal_responsibilities: vec!["R-99-PN".into()],
            municipality_code: None,
            department_code: None,
            commercial_registry: None,
            address: None,
            email: None,
        },
    };
    Ok(Json(view))
}

pub(super) async fn put_issuer(
    State(state): State<AppState>,
    user: AuthUser,
    Body(input): Body<FiscalIssuerInput>,
) -> ApiResult<Json<FiscalIssuerView>> {
    if !matches!(
        input.emission_mode.as_str(),
        "DISABLED" | "HABILITACION" | "PRODUCCION"
    ) {
        return Err(error::validation(
            "emission_mode debe ser DISABLED, HABILITACION o PRODUCCION",
        ));
    }
    let (pin_ct, pin_nonce) = match input.software_pin.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(pin) => {
            let key = vault_master_key()?;
            let (ct, nonce) = encrypt_vault_secret(&key, pin.as_bytes()).map_err(error::state)?;
            (Some(ct), Some(nonce))
        }
        None => (None, None),
    };
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let resps = if input.fiscal_responsibilities.is_empty() {
        vec!["R-99-PN".to_string()]
    } else {
        input.fiscal_responsibilities
    };
    sqlx::query(
        "insert into fiscal_issuers
           (tenant_id, software_id, software_pin_enc, software_pin_nonce, test_set_id,
            emission_mode, fiscal_responsibilities, municipality_code, department_code,
            commercial_registry, address, email)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
         on conflict (tenant_id) do update set
            software_id = excluded.software_id,
            software_pin_enc = coalesce(excluded.software_pin_enc, fiscal_issuers.software_pin_enc),
            software_pin_nonce = coalesce(excluded.software_pin_nonce, fiscal_issuers.software_pin_nonce),
            test_set_id = excluded.test_set_id,
            emission_mode = excluded.emission_mode,
            fiscal_responsibilities = excluded.fiscal_responsibilities,
            municipality_code = excluded.municipality_code,
            department_code = excluded.department_code,
            commercial_registry = excluded.commercial_registry,
            address = excluded.address,
            email = excluded.email,
            updated_at = now()",
    )
    .bind(scope.tenant)
    .bind(input.software_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&pin_ct)
    .bind(&pin_nonce)
    .bind(input.test_set_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&input.emission_mode)
    .bind(&resps)
    .bind(input.municipality_code.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.department_code.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.commercial_registry.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.address.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(input.email.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    get_issuer(State(state), user).await
}

// 2. GET / POST /v1/fiscal/resolutions (admin-only, RLS por sede)

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FiscalResolutionView {
    pub id: Uuid,
    pub branch_id: Uuid,
    pub doc_type: String,
    pub resolution_number: String,
    pub prefix: String,
    pub range_from: i64,
    pub range_to: i64,
    pub valid_from: NaiveDate,
    pub valid_until: NaiveDate,
    pub has_technical_key: bool,
    pub active: bool,
}

#[derive(Debug, Deserialize)]
pub struct FiscalResolutionInput {
    pub branch_id: Uuid,
    pub doc_type: String,
    pub resolution_number: String,
    pub prefix: String,
    pub range_from: i64,
    pub range_to: i64,
    pub valid_from: NaiveDate,
    pub valid_until: NaiveDate,
    pub technical_key: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct BranchQuery {
    pub branch_id: Uuid,
}

pub(super) async fn list_resolutions(
    State(state): State<AppState>,
    user: AuthUser,
    Query(q): Query<BranchQuery>,
) -> ApiResult<Json<Vec<FiscalResolutionView>>> {
    let (scope, mut tx) = tenancy::begin_in_branch(&state.pool, &user.claims, q.branch_id).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let rows = sqlx::query_as::<_, FiscalResolutionView>(
        "select id, branch_id, doc_type, resolution_number, prefix, range_from, range_to,
                valid_from, valid_until, (technical_key is not null) as has_technical_key, active
           from fiscal_resolutions where branch_id = $1 order by created_at desc",
    )
    .bind(q.branch_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

pub(super) async fn create_resolution(
    State(state): State<AppState>,
    user: AuthUser,
    Body(input): Body<FiscalResolutionInput>,
) -> ApiResult<Json<FiscalResolutionView>> {
    if !matches!(input.doc_type.as_str(), "FEV_01" | "DEE_POS_20" | "CONTINGENCIA_03" | "CONTINGENCIA_04") {
        return Err(error::validation("doc_type de resolución inválido"));
    }
    if input.range_from < 1 || input.range_to < input.range_from {
        return Err(error::validation("Rango de numeración inválido"));
    }
    if input.valid_until < input.valid_from {
        return Err(error::validation("La fecha final de vigencia no puede ser anterior a la inicial"));
    }
    let res_number = input.resolution_number.trim();
    if res_number.is_empty() {
        return Err(error::validation("Número de resolución obligatorio"));
    }
    let prefix = input.prefix.trim().to_uppercase();
    if prefix.is_empty() || prefix.len() > 10 || !prefix.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(error::validation("Prefijo de resolución inválido (1 a 10 caracteres alfanuméricos)"));
    }
    if input.doc_type == "FEV_01"
        && input.technical_key.as_deref().map(str::trim).unwrap_or("").is_empty()
    {
        return Err(error::validation("FEV_01 requiere clave técnica (technical_key)"));
    }
    let (scope, mut tx) =
        tenancy::begin_in_branch(&state.pool, &user.claims, input.branch_id).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    sqlx::query(
        "update fiscal_resolutions set active = false, updated_at = now()
          where branch_id = $1 and doc_type = $2 and active",
    )
    .bind(input.branch_id)
    .bind(&input.doc_type)
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, FiscalResolutionView>(
        "insert into fiscal_resolutions
           (tenant_id, branch_id, doc_type, resolution_number, prefix, range_from, range_to,
            valid_from, valid_until, technical_key, active)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, true)
         returning id, branch_id, doc_type, resolution_number, prefix, range_from, range_to,
                   valid_from, valid_until, (technical_key is not null) as has_technical_key, active",
    )
    .bind(scope.tenant)
    .bind(input.branch_id)
    .bind(&input.doc_type)
    .bind(res_number)
    .bind(&prefix)
    .bind(input.range_from)
    .bind(input.range_to)
    .bind(input.valid_from)
    .bind(input.valid_until)
    .bind(input.technical_key.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .fetch_one(&mut *tx)
    .await?;
    crate::sequences::sync_from_resolution_tx(
        &mut tx,
        &scope,
        input.branch_id,
        &input.doc_type,
        &prefix,
        res_number,
        input.range_from,
        input.range_to,
        input.valid_from,
        input.valid_until,
    )
    .await?;
    tx.commit().await?;
    Ok(Json(row))
}

// 3. GET / POST /v1/fiscal/certificates (bóveda .p12 validada con OpenSSL)

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FiscalCertificateView {
    pub id: Uuid,
    pub environment: String,
    pub thumbprint_sha256: String,
    pub subject_cn: String,
    pub issuer_cn: Option<String>,
    pub valid_from: DateTime<Utc>,
    pub valid_until: DateTime<Utc>,
    pub active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UploadCertificateInput {
    pub environment: String,
    pub p12_base64: String,
    pub passphrase: String,
}

pub(super) async fn list_certificates(
    State(state): State<AppState>,
    user: AuthUser,
) -> ApiResult<Json<Vec<FiscalCertificateView>>> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let rows = sqlx::query_as::<_, FiscalCertificateView>(
        "select id, environment, thumbprint_sha256, subject_cn, issuer_cn, valid_from, valid_until, active
           from fiscal_certificates where tenant_id = $1 order by created_at desc",
    )
    .bind(scope.tenant)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

pub(super) async fn upload_certificate(
    State(state): State<AppState>,
    user: AuthUser,
    Body(input): Body<UploadCertificateInput>,
) -> ApiResult<Json<FiscalCertificateView>> {
    if !matches!(input.environment.as_str(), "HABILITACION" | "PRODUCCION") {
        return Err(error::validation("environment debe ser HABILITACION o PRODUCCION"));
    }
    let p12_bytes = B64
        .decode(input.p12_base64.trim().as_bytes())
        .map_err(|_| error::validation("p12_base64 no es Base64 válido"))?;
    let parsed = OpensslPkcs12Signer::from_pkcs12_bytes(&p12_bytes, &input.passphrase)
        .map_err(error::validation)?;
    if parsed.metadata.valid_until <= Utc::now() {
        return Err(error::validation("El certificado digital ya está vencido"));
    }
    let master_key = vault_master_key()?;
    let (p12_ct, p12_nonce) = encrypt_vault_secret(&master_key, &p12_bytes).map_err(error::state)?;
    let (pass_ct, pass_nonce) =
        encrypt_vault_secret(&master_key, input.passphrase.as_bytes()).map_err(error::state)?;
    // Empaquetar [pass_nonce (16B) || pass_ct] para que cada secreto tenga su propio nonce
    let mut packed_pass = Vec::with_capacity(16 + pass_ct.len());
    packed_pass.extend_from_slice(&pass_nonce);
    packed_pass.extend_from_slice(&pass_ct);

    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    sqlx::query(
        "update fiscal_certificates set active = false, updated_at = now()
          where tenant_id = $1 and environment = $2 and active",
    )
    .bind(scope.tenant)
    .bind(&input.environment)
    .execute(&mut *tx)
    .await?;
    let row = sqlx::query_as::<_, FiscalCertificateView>(
        "insert into fiscal_certificates
           (tenant_id, environment, p12_ciphertext, passphrase_enc, nonce,
            thumbprint_sha256, subject_cn, issuer_cn, valid_from, valid_until, active)
         values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, true)
         returning id, environment, thumbprint_sha256, subject_cn, issuer_cn, valid_from, valid_until, active",
    )
    .bind(scope.tenant)
    .bind(&input.environment)
    .bind(&p12_ct)
    .bind(&packed_pass)
    .bind(&p12_nonce)
    .bind(&parsed.metadata.thumbprint_sha256)
    .bind(&parsed.metadata.subject_cn)
    .bind(&parsed.metadata.issuer_dn)
    .bind(parsed.metadata.valid_from)
    .bind(parsed.metadata.valid_until)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(row))
}

// 4. Transmisión real DIAN desde snapshot_json (llamada desde process_due)

fn parse_cents(val: Option<&str>) -> u64 {
    val.and_then(|s| s.parse::<Decimal>().ok())
        .and_then(|d| (d * Decimal::from(100)).round().to_u64())
        .unwrap_or(0)
}

fn dane_names(muni_code: &str, dept_code: &str) -> (&'static str, &'static str) {
    let dept = match dept_code {
        "05" => "Antioquia",
        "08" => "Atlántico",
        "11" => "Bogotá",
        "13" => "Bolívar",
        "15" => "Boyacá",
        "17" => "Caldas",
        "19" => "Cauca",
        "20" => "Cesar",
        "23" => "Córdoba",
        "25" => "Cundinamarca",
        "41" => "Huila",
        "47" => "Magdalena",
        "50" => "Meta",
        "52" => "Nariño",
        "54" => "Norte de Santander",
        "63" => "Quindío",
        "66" => "Risaralda",
        "68" => "Santander",
        "73" => "Tolima",
        "76" => "Valle del Cauca",
        _ => "Bogotá",
    };
    let city = match muni_code {
        "05001" => "Medellín",
        "08001" => "Barranquilla",
        "11001" => "Bogotá, D.C.",
        "13001" => "Cartagena de Indias",
        "15001" => "Tunja",
        "17001" => "Manizales",
        "19001" => "Popayán",
        "20001" => "Valledupar",
        "23001" => "Montería",
        "25754" => "Soacha",
        "41001" => "Neiva",
        "47001" => "Santa Marta",
        "50001" => "Villavicencio",
        "52001" => "Pasto",
        "54001" => "Cúcuta",
        "63001" => "Armenia",
        "66001" => "Pereira",
        "68001" => "Bucaramanga",
        "73001" => "Ibagué",
        "76001" => "Cali",
        _ => dept,
    };
    (city, dept)
}

fn dian_payment_means_code(method: &str) -> &'static str {
    match method.trim().to_uppercase().as_str() {
        "EFECTIVO" => "10",
        "TARJETA" | "TARJETA_CREDITO" => "48",
        "TARJETA_DEBITO" | "DEBITO" => "49",
        "TRANSFERENCIA" | "NEQUI" | "DAVIPLATA" | "PSE" | "BANCOLOMBIA" | "QR" => "42",
        "CHEQUE" => "20",
        "CREDITO" | "FIADO" => "42",
        _ => "10",
    }
}

fn payment_from_snapshot(snap: &serde_json::Value, doc_code: &str, issue_date: &str) -> UblPayment {
    let primary_method = snap
        .get("payments")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|p| p.get("method"))
        .and_then(|m| m.as_str())
        .or_else(|| snap.get("method").and_then(|m| m.as_str()))
        .unwrap_or("EFECTIVO");
    let has_credit = snap
        .get("payments")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter().any(|p| {
                matches!(
                    p.get("method").and_then(|m| m.as_str()),
                    Some("CREDITO" | "FIADO")
                )
            })
        })
        .unwrap_or(false);
    let is_credit = doc_code == "01" && has_credit;
    let due_date = if is_credit {
        let base = NaiveDate::parse_from_str(issue_date, "%Y-%m-%d")
            .unwrap_or_else(|_| Utc::now().date_naive());
        Some((base + chrono::Duration::days(30)).format("%Y-%m-%d").to_string())
    } else {
        None
    };
    UblPayment {
        payment_id: if is_credit { "2".into() } else { "1".into() },
        means_code: dian_payment_means_code(primary_method).into(),
        due_date,
    }
}

fn payment_display_label(snap: &serde_json::Value, payment: &UblPayment) -> String {
    let raw = snap
        .get("payments")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|p| p.get("method"))
        .and_then(|m| m.as_str())
        .or_else(|| snap.get("method").and_then(|m| m.as_str()))
        .unwrap_or("EFECTIVO");
    let raw_upper = raw.trim().to_uppercase();
    let method = match raw_upper.as_str() {
        "EFECTIVO" => "Efectivo",
        "TRANSFERENCIA" => "Transferencia",
        "NEQUI" => "Nequi",
        "DAVIPLATA" => "Daviplata",
        "PSE" => "PSE",
        "BANCOLOMBIA" | "QR" => "QR / Transferencia",
        "DATAFONO" | "TARJETA" | "TARJETA_CREDITO" => "Tarjeta crédito",
        "TARJETA_DEBITO" | "DEBITO" => "Tarjeta débito",
        "CREDITO" | "FIADO" => "Crédito",
        other => other,
    };
    if payment.payment_id == "2" {
        match &payment.due_date {
            Some(d) => format!("Crédito (vence {d}) · {method}"),
            None => format!("Crédito · {method}"),
        }
    } else {
        format!("Contado · {method}")
    }
}

fn build_graphic_details(
    lines: &[UblLine],
) -> (Vec<GraphicLine>, Vec<GraphicTaxBreakdown>) {
    let mut g_lines = Vec::with_capacity(lines.len());
    let mut groups: std::collections::BTreeMap<(String, u8), (u64, u64)> = Default::default();
    for l in lines {
        let net = l.gross_cents.saturating_sub(l.discount_cents);
        let code = l.tax_code.trim();
        let is_excluded = code.eq_ignore_ascii_case("ZZ");
        let tax_cents = if is_excluded {
            0
        } else {
            round_half_even_div_100(u128::from(net) * u128::from(l.tax_rate_pct))
        };
        if !is_excluded {
            let entry = groups.entry((code.to_string(), l.tax_rate_pct)).or_default();
            entry.0 += net;
            entry.1 += tax_cents;
        }
        let tax_label = if is_excluded {
            "Excluido".into()
        } else if l.tax_rate_pct == 0 {
            format!("{} 0%", tax_scheme_name(code))
        } else {
            format!("{} {}%", tax_scheme_name(code), l.tax_rate_pct)
        };
        g_lines.push(GraphicLine {
            code: l.code.clone(),
            description: l.description.clone(),
            quantity: l.quantity.clone(),
            unit_price: crate::fiscal::cufe::amount(l.unit_price_cents),
            discount: crate::fiscal::cufe::amount(l.discount_cents),
            tax_label,
            line_total: crate::fiscal::cufe::amount(net + tax_cents),
        });
    }
    let g_taxes = groups
        .into_iter()
        .map(|((code, rate), (base, amt))| GraphicTaxBreakdown {
            label: if rate > 0 {
                format!("{} {}%", tax_scheme_name(&code), rate)
            } else {
                format!("{} 0%", tax_scheme_name(&code))
            },
            base: crate::fiscal::cufe::amount(base),
            amount: crate::fiscal::cufe::amount(amt),
        })
        .collect();
    (g_lines, g_taxes)
}

pub(super) async fn transmit_real_dian_document(
    pool: &PgPool,
    tenant: Uuid,
    branch: Uuid,
    doc_id: Uuid,
    emission_mode: &str,
) -> Result<String, sqlx::Error> {
    let env = if emission_mode == "PRODUCCION" {
        Environment::Production
    } else {
        Environment::Test
    };
    let endpoint = endpoint_for(env);

    let mut tx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    let (order_id, prefix, number, dian_doc_code, existing_track_id, snapshot_opt, attempts): (
        Uuid,
        String,
        i64,
        Option<String>,
        Option<String>,
        Option<serde_json::Value>,
        i32,
    ) = sqlx::query_as(
        "select order_id, prefix, number, dian_doc_code, track_id, snapshot_json, attempts
           from fiscal_documents where id = $1 for update",
    )
    .bind(doc_id)
    .fetch_one(&mut *tx)
    .await?;

    let issuer_row: Option<(
        Option<String>,
        Option<Vec<u8>>,
        Option<Vec<u8>>,
        Option<String>,
        Vec<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = sqlx::query_as(
        "select software_id, software_pin_enc, software_pin_nonce, test_set_id,
                fiscal_responsibilities, municipality_code, department_code,
                commercial_registry, address, email
           from fiscal_issuers where tenant_id = $1",
    )
    .bind(tenant)
    .fetch_optional(&mut *tx)
    .await?;

    let cert_row: Option<(Vec<u8>, Vec<u8>, Vec<u8>)> = sqlx::query_as(
        "select p12_ciphertext, passphrase_enc, nonce
           from fiscal_certificates
          where tenant_id = $1 and environment = $2 and active
          limit 1",
    )
    .bind(tenant)
    .bind(emission_mode)
    .fetch_optional(&mut *tx)
    .await?;

    let doc_code = dian_doc_code.unwrap_or_else(|| "20".into());
    let res_type = match doc_code.as_str() {
        "01" => Some("FEV_01"),
        "20" => Some("DEE_POS_20"),
        "03" => Some("CONTINGENCIA_03"),
        "04" => Some("CONTINGENCIA_04"),
        _ => None, // Notas crédito (91) / débito (92) no requieren resolución DIAN (T-12)
    };
    let res_row: Option<(String, String, i64, i64, NaiveDate, NaiveDate, Option<String>)> =
        if let Some(rt) = res_type {
            sqlx::query_as(
                "select resolution_number, prefix, range_from, range_to, valid_from, valid_until, technical_key
                   from fiscal_resolutions where branch_id = $1 and doc_type = $2 and active limit 1",
            )
            .bind(branch)
            .bind(rt)
            .fetch_optional(&mut *tx)
            .await?
        } else {
            None
        };
    // Si es Nota Crédito (91), precargar datos actuales del documento POS referenciado
    // por si su CUFE/CUDE se asignó después de congelar el snapshot de la devolución.
    let orig_pos_row: Option<(String, i64, Option<String>, Option<String>, Option<String>)> =
        if doc_code == "91" {
            sqlx::query_as(
                "select prefix, number, dian_doc_code, cude,
                        coalesce(snapshot_json->>'issue_date', to_char(created_at at time zone 'America/Bogota', 'YYYY-MM-DD'))
                   from fiscal_documents
                  where order_id = $1 and doc_type = 'POS' and refund_id is null
                  limit 1",
            )
            .bind(order_id)
            .fetch_optional(&mut *tx)
            .await?
        } else {
            None
        };
    tx.commit().await?;

    let fail_retry = |msg: String| async move {
        let delay_secs = crate::fiscal::backoff(attempts + 1).num_seconds();
        let mut wtx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
        sqlx::query(
            "update fiscal_documents
                set attempts = attempts + 1, last_error = $2,
                    next_attempt_at = now() + ($3 * interval '1 second'),
                    lease_expires_at = null,
                    updated_at = now()
              where id = $1",
        )
        .bind(doc_id)
        .bind(&msg)
        .bind(delay_secs)
        .execute(&mut *wtx)
        .await?;
        wtx.commit().await?;
        Ok::<String, sqlx::Error>("PENDIENTE".to_string())
    };

    let master_key = match vault_master_key() {
        Ok(k) => k,
        Err(_) => return fail_retry("FISCAL_VAULT_KEY no configurada en el servidor".into()).await,
    };
    let Some((
        Some(software_id),
        Some(pin_enc),
        Some(pin_nonce),
        test_set_id,
        resps,
        muni,
        dept,
        reg,
        addr,
        email,
    )) = issuer_row
    else {
        return fail_retry("Faltan datos de software DIAN en fiscal_issuers".into()).await;
    };
    let Some((p12_ct, packed_pass, cert_nonce)) = cert_row else {
        return fail_retry(format!("Falta certificado .p12 activo para {emission_mode}")).await;
    };
    if packed_pass.len() < 48 {
        return fail_retry("Passphrase cifrada de certificado inválida".into()).await;
    }
    let software_pin = match decrypt_vault_secret(&master_key, &pin_enc, &pin_nonce)
        .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
    {
        Ok(p) => p,
        Err(e) => return fail_retry(format!("Error descifrando software_pin: {e}")).await,
    };
    let p12_bytes = match decrypt_vault_secret(&master_key, &p12_ct, &cert_nonce) {
        Ok(b) => b,
        Err(e) => return fail_retry(format!("Error descifrando .p12: {e}")).await,
    };
    let (pass_nonce, pass_ct) = packed_pass.split_at(16);
    let passphrase = match decrypt_vault_secret(&master_key, pass_ct, pass_nonce)
        .and_then(|b| String::from_utf8(b).map_err(|e| e.to_string()))
    {
        Ok(p) => p,
        Err(e) => return fail_retry(format!("Error descifrando passphrase del .p12: {e}")).await,
    };
    let signer = match OpensslPkcs12Signer::from_pkcs12_bytes(&p12_bytes, &passphrase) {
        Ok(s) => s,
        Err(e) => return fail_retry(e).await,
    };
    let client = match DianHttpClient::new() {
        Ok(c) => c,
        Err(e) => return fail_retry(e).await,
    };

    let now_utc = Utc::now();
    let created_iso = now_utc.format("%Y-%m-%dT%H:%M:%SZ").to_string();
    let expires_iso = (now_utc + chrono::Duration::minutes(5))
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string();
    let (wsse_inner, to_id) =
        match build_wsse_security_header(endpoint, &created_iso, &expires_iso, &signer) {
            Ok(v) => v,
            Err(e) => return fail_retry(e).await,
        };

    // Recuperación idempotente por TrackId antes de reenviar
    if let Some(tid) = existing_track_id {
        let env_xml = build_soap_envelope(
            SOAP_ACTION_GET_STATUS_ZIP,
            endpoint,
            Some(&to_id),
            &wsse_inner,
            &body_get_status_zip(&tid),
        );
        let (http_status, raw_body, parsed) = match client
            .post_soap(endpoint, SOAP_ACTION_GET_STATUS_ZIP, env_xml)
            .await
        {
            Ok(r) => r,
            Err(e) => return fail_retry(e).await,
        };
        let is_transient = parsed.soap_fault.is_some() || http_status >= 500;
        let new_status = if parsed.is_valid {
            "ACEPTADO"
        } else if is_transient {
            "EN_PROCESO"
        } else if !parsed.errors.is_empty() {
            "RECHAZADO"
        } else {
            "EN_PROCESO"
        };

        // Guardar APPLICATION_RESPONSE y construir ATTACHED_DOCUMENT al recibir respuesta en GetStatusZip (modo Habilitación/asíncrono)
        let mut status_artifacts = Vec::new();
        if let Some(app_resp) = &parsed.application_response_xml {
            let base_dir = artifacts_base_dir();
            match save_artifact_local(&base_dir, tenant, doc_id, "APPLICATION_RESPONSE", "xml", app_resp.as_bytes()) {
                Ok(a) => status_artifacts.push(("APPLICATION_RESPONSE", a)),
                Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar APPLICATION_RESPONSE en GetStatusZip"),
            }
            if let Some(snap) = snapshot_opt.as_ref() {
                let signed_key: Option<String> = {
                    let mut rtx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
                    let k = sqlx::query_scalar(
                        "select storage_key from fiscal_artifacts where fiscal_document_id = $1 and kind = 'SIGNED_XML'",
                    )
                    .bind(doc_id)
                    .fetch_optional(&mut *rtx)
                    .await?;
                    rtx.commit().await?;
                    k
                };
                if let Some(rel_key) = signed_key
                    && !rel_key.contains("..")
                    && let Ok(signed_xml_saved) = std::fs::read_to_string(base_dir.join(&rel_key))
                {
                    let issuer_snap = &snap["issuer"];
                    let nit_s = issuer_snap["nit"].as_str().unwrap_or("").to_string();
                    let dv_s = issuer_snap["dv"].as_str().unwrap_or("").to_string();
                    let reg_s = issuer_snap["business_name"]
                        .as_str()
                        .or_else(|| issuer_snap["name"].as_str())
                        .unwrap_or("")
                        .to_string();
                    let muni_code = muni.clone().unwrap_or_else(|| "11001".into());
                    let dept_code = dept.clone().unwrap_or_else(|| "11".into());
                    let (city_name, department_name) = dane_names(&muni_code, &dept_code);
                    let att_issuer = UblIssuer {
                        nit: nit_s,
                        dv: dv_s,
                        registration_name: reg_s.clone(),
                        commercial_name: reg_s,
                        person_type_code: "1".into(),
                        fiscal_responsibilities: resps.join(";"),
                        iva_responsible: issuer_snap["iva_responsible"].as_bool().unwrap_or(false),
                        municipality_code: muni_code,
                        city_name: city_name.into(),
                        department_code: dept_code,
                        department_name: department_name.into(),
                        address_line: addr.clone().unwrap_or_else(|| "Dirección comercial".into()),
                        email: email.clone().unwrap_or_else(|| "facturacion@nexa.local".into()),
                        commercial_registry: reg.clone().unwrap_or_default(),
                        software_id: software_id.clone(),
                        software_pin: software_pin.clone(),
                    };
                    let att_customer = if let Some(c) = snap.get("customer").and_then(|v| v.as_object()) {
                        let is_nit = c.get("doc_type").and_then(|v| v.as_str()) == Some("NIT");
                        let id_num = c.get("doc_number").and_then(|v| v.as_str()).unwrap_or("222222222222").to_string();
                        let c_dv = if is_nit && id_num.bytes().all(|b| b.is_ascii_digit()) && !id_num.is_empty() {
                            Some(crate::procurement::nit_dv(&id_num).to_string())
                        } else {
                            None
                        };
                        UblCustomer {
                            person_type_code: if is_nit { "1".into() } else { "2".into() },
                            id_scheme: if is_nit { "31".into() } else { "13".into() },
                            id_number: id_num,
                            dv: c_dv,
                            name: c.get("name").and_then(|v| v.as_str()).unwrap_or("Consumidor Final").into(),
                            email: c.get("email").and_then(|v| v.as_str()).map(str::to_string),
                            fiscal_responsibilities: "R-99-PN".into(),
                        }
                    } else {
                        UblCustomer::final_consumer()
                    };
                    let full_num = format!("{prefix}{number}");
                    let i_date = snap["issue_date"].as_str().unwrap_or("2026-12-16");
                    let i_time = snap["issue_time"].as_str().unwrap_or("10:00:00-05:00");
                    if let Ok(att) = build_attached_document_xml(
                        env,
                        &full_num,
                        i_date,
                        i_time,
                        &att_issuer,
                        &att_customer,
                        &signed_xml_saved,
                        app_resp,
                    ) {
                        match save_artifact_local(&base_dir, tenant, doc_id, "ATTACHED_DOCUMENT", "xml", att.as_bytes()) {
                            Ok(a) => status_artifacts.push(("ATTACHED_DOCUMENT", a)),
                            Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar ATTACHED_DOCUMENT en GetStatusZip"),
                        }
                    }
                }
            }
        }

        let delay_secs = crate::fiscal::backoff(attempts + 1).num_seconds();
        let mut wtx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
        sqlx::query(
            "insert into fiscal_transmission_attempts
               (tenant_id, fiscal_document_id, soap_action, track_id, http_status,
                dian_status_code, dian_status_message, response_xml_sha256)
             values ($1, $2, 'GetStatusZip', $3, $4, $5, $6, $7)",
        )
        .bind(tenant)
        .bind(doc_id)
        .bind(&tid)
        .bind(http_status as i32)
        .bind(&parsed.status_code)
        .bind(&parsed.status_description)
        .bind(sha256_hex(raw_body.as_bytes()))
        .execute(&mut *wtx)
        .await?;
        for (kind, art) in status_artifacts {
            sqlx::query(
                "insert into fiscal_artifacts (tenant_id, fiscal_document_id, kind, storage_key, sha256, byte_size)
                 values ($1, $2, $3, $4, $5, $6)
                 on conflict (fiscal_document_id, kind) do update set
                    storage_key = excluded.storage_key, sha256 = excluded.sha256, byte_size = excluded.byte_size",
            )
            .bind(tenant)
            .bind(doc_id)
            .bind(kind)
            .bind(&art.relative_key)
            .bind(&art.sha256)
            .bind(art.byte_size)
            .execute(&mut *wtx)
            .await?;
        }
        sqlx::query(
            "update fiscal_documents
                set status_id = public.tipo_id('DOCF', $2), attempts = $3,
                    dian_status_code = $4, dian_status_message = $5, last_error = $6,
                    accepted_at = case when $2 = 'ACEPTADO' then now() else accepted_at end,
                    next_attempt_at = now() + ($7 * interval '1 second'),
                    lease_expires_at = null,
                    updated_at = now()
              where id = $1",
        )
        .bind(doc_id)
        .bind(new_status)
        .bind(attempts + 1)
        .bind(&parsed.status_code)
        .bind(&parsed.status_description)
        .bind(if parsed.errors.is_empty() { None } else { Some(parsed.errors.join("; ")) })
        .bind(delay_secs)
        .execute(&mut *wtx)
        .await?;
        if new_status == "ACEPTADO"
            && let Some(snap) = snapshot_opt.as_ref()
        {
            crate::fiscal::delivery::enqueue_delivery_tx(&mut wtx, tenant, doc_id, snap).await?;
        }
        wtx.commit().await?;
        if new_status == "ACEPTADO" {
            crate::fiscal::delivery::kick_deliveries(pool);
        }
        return Ok(new_status.to_string());
    }

    // Generación UBL 2.1 exclusivamente desde snapshot_json
    let Some(snap) = snapshot_opt else {
        return fail_retry("El documento no tiene snapshot_json congelado".into()).await;
    };
    let issuer_snap = &snap["issuer"];
    let nit = issuer_snap["nit"].as_str().unwrap_or("").to_string();
    let dv = issuer_snap["dv"].as_str().unwrap_or("").to_string();
    let reg_name = issuer_snap["business_name"]
        .as_str()
        .or_else(|| issuer_snap["name"].as_str())
        .unwrap_or("")
        .to_string();
    let muni_code = muni.unwrap_or_else(|| "11001".into());
    let dept_code = dept.unwrap_or_else(|| "11".into());
    let (city_name, department_name) = dane_names(&muni_code, &dept_code);
    let ubl_issuer = UblIssuer {
        nit: nit.clone(),
        dv,
        registration_name: reg_name.clone(),
        commercial_name: reg_name,
        person_type_code: "1".into(),
        fiscal_responsibilities: resps.join(";"),
        iva_responsible: issuer_snap["iva_responsible"].as_bool().unwrap_or(false),
        municipality_code: muni_code,
        city_name: city_name.into(),
        department_code: dept_code,
        department_name: department_name.into(),
        address_line: addr.unwrap_or_else(|| "Dirección comercial".into()),
        email: email.unwrap_or_else(|| "facturacion@nexa.local".into()),
        commercial_registry: reg.unwrap_or_default(),
        software_id,
        software_pin,
    };
    let ubl_customer = if let Some(c) = snap.get("customer").and_then(|v| v.as_object()) {
        let is_nit = c.get("doc_type").and_then(|v| v.as_str()) == Some("NIT");
        let id_number = c
            .get("doc_number")
            .and_then(|v| v.as_str())
            .unwrap_or("222222222222")
            .to_string();
        let customer_dv = if is_nit && id_number.bytes().all(|b| b.is_ascii_digit()) && !id_number.is_empty() {
            Some(crate::procurement::nit_dv(&id_number).to_string())
        } else {
            None
        };
        UblCustomer {
            person_type_code: if is_nit { "1".into() } else { "2".into() },
            id_scheme: if is_nit { "31".into() } else { "13".into() },
            id_number,
            dv: customer_dv,
            name: c.get("name").and_then(|v| v.as_str()).unwrap_or("Consumidor Final").into(),
            email: c.get("email").and_then(|v| v.as_str()).map(str::to_string),
            fiscal_responsibilities: "R-99-PN".into(),
        }
    } else {
        UblCustomer::final_consumer()
    };
    let lines: Vec<UblLine> = snap["lines"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|l| {
            let line_total_cents = parse_cents(l["line_total"].as_str());
            let rate_pct = l["tax_rate"]
                .as_str()
                .and_then(|s| s.parse::<Decimal>().ok())
                .and_then(|d| (d * Decimal::from(100)).round().to_u8())
                .unwrap_or(0);
            UblLine {
                code: l["code"].as_str().unwrap_or("ITEM").into(),
                description: l["description"].as_str().unwrap_or("Producto").into(),
                quantity: l["qty"].as_str().unwrap_or("1").into(),
                unit_code: "94".into(),
                unit_price_cents: parse_cents(l["unit_price"].as_str()),
                gross_cents: line_total_cents,
                discount_cents: 0,
                tax_code: l["tax_code"].as_str().unwrap_or("01").into(),
                tax_rate_pct: rate_pct,
            }
        })
        .collect();
    let full_number = format!("{prefix}{number}");
    let issue_date = snap["issue_date"].as_str().unwrap_or("2026-12-16");
    let issue_time = snap["issue_time"].as_str().unwrap_or("10:00:00-05:00");
    let payment = payment_from_snapshot(&snap, &doc_code, issue_date);

    let (ubl, resolution_legend_str) = if doc_code == "91" {
        let bref_snap = &snap["billing_reference"];
        let orig_num = bref_snap["invoice_number"]
            .as_str()
            .map(str::to_string)
            .or_else(|| orig_pos_row.as_ref().map(|(op, on, _, _, _)| format!("{op}{on}")))
            .unwrap_or_default();
        let orig_uuid = bref_snap["invoice_uuid"]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .or_else(|| orig_pos_row.as_ref().and_then(|(_, _, _, c, _)| c.clone()));
        let Some(orig_uuid) = orig_uuid else {
            return fail_retry("La factura original aún no tiene CUFE/CUDE para emitir Nota Crédito".into()).await;
        };
        let orig_code = bref_snap["invoice_dian_doc_code"]
            .as_str()
            .map(str::to_string)
            .or_else(|| orig_pos_row.as_ref().and_then(|(_, _, dc, _, _)| dc.clone()))
            .unwrap_or_else(|| "20".into());
        let orig_date = bref_snap["invoice_issue_date"]
            .as_str()
            .map(str::to_string)
            .or_else(|| orig_pos_row.as_ref().and_then(|(_, _, _, _, d)| d.clone()))
            .unwrap_or_else(|| issue_date.to_string());
        let billing_ref = UblBillingRef {
            invoice_number: orig_num,
            invoice_uuid: orig_uuid,
            invoice_uuid_scheme: if orig_code == "01" {
                "CUFE-SHA384".into()
            } else {
                "CUDE-SHA384".into()
            },
            invoice_issue_date: orig_date,
            discrepancy_code: bref_snap["discrepancy_code"]
                .as_str()
                .unwrap_or("1")
                .into(),
            discrepancy_description: snap["reason"]
                .as_str()
                .unwrap_or("Devolución")
                .into(),
        };
        let built = match build_credit_note_xml(
            env,
            &prefix,
            &full_number,
            issue_date,
            issue_time,
            &ubl_issuer,
            &ubl_customer,
            &billing_ref,
            &payment,
            &lines,
        ) {
            Ok(u) => u,
            Err(e) => return fail_retry(format!("Error generando Nota Crédito UBL 2.1: {e}")).await,
        };
        (built, None)
    } else {
        let Some((res_num, res_prefix, r_from, r_to, v_from, v_until, cl_tec)) = res_row else {
            let rt = res_type.unwrap_or("DEE_POS_20");
            return fail_retry(format!("Falta resolución activa {rt} para la sede")).await;
        };
        let ubl_res = UblResolution {
            number: res_num.clone(),
            prefix: res_prefix.clone(),
            range_from: r_from,
            range_to: r_to,
            valid_from: v_from.to_string(),
            valid_until: v_until.to_string(),
            technical_key: cl_tec,
        };
        let built = match build_invoice_xml(
            env,
            &doc_code,
            &full_number,
            issue_date,
            issue_time,
            &ubl_issuer,
            &ubl_customer,
            &ubl_res,
            &payment,
            &lines,
        ) {
            Ok(u) => u,
            Err(e) => return fail_retry(format!("Error generando UBL 2.1: {e}")).await,
        };
        (
            built,
            Some(format!("Res. DIAN {res_num} ({res_prefix} {r_from}–{r_to})")),
        )
    };

    let signing_time = format!("{issue_date}T{issue_time}");
    let signed_xml = match sign_ubl_xades_epes(&ubl.xml, &signing_time, &doc_id.simple().to_string(), &signer) {
        Ok(x) => x,
        Err(e) => return fail_retry(format!("Error firmando XAdES-EPES: {e}")).await,
    };
    let year_2 = issue_date.get(2..4).unwrap_or("26");
    let xml_pref = match doc_code.as_str() {
        "20" => "ep",
        "91" => "nc",
        "92" => "nd",
        _ => "fv",
    };
    let (zip_name, zip_bytes) =
        match pack_dian_zip(xml_pref, &nit, "000", year_2, number as u64, signed_xml.as_bytes()) {
            Ok(z) => z,
            Err(e) => return fail_retry(e).await,
        };

    let (soap_action, body_xml) = if matches!(env, Environment::Test) {
        let Some(ts_id) = test_set_id.filter(|s| !s.trim().is_empty()) else {
            return fail_retry("Falta test_set_id en fiscal_issuers para HABILITACION".into()).await;
        };
        (SOAP_ACTION_SEND_TEST_SET, body_send_test_set_async(&zip_name, &zip_bytes, &ts_id))
    } else {
        (SOAP_ACTION_SEND_BILL_SYNC, body_send_bill_sync(&zip_name, &zip_bytes))
    };
    let envelope = build_soap_envelope(soap_action, endpoint, Some(&to_id), &wsse_inner, &body_xml);
    let (http_status, raw_body, parsed) = match client.post_soap(endpoint, soap_action, envelope).await {
        Ok(r) => r,
        Err(e) => return fail_retry(e).await,
    };

    let is_transient = parsed.soap_fault.is_some() || http_status >= 500;
    let new_status = if parsed.is_valid {
        "ACEPTADO"
    } else if parsed.track_id.is_some() && parsed.errors.is_empty() {
        "EN_PROCESO"
    } else if is_transient {
        "PENDIENTE"
    } else if !parsed.errors.is_empty() {
        "RECHAZADO"
    } else {
        "PENDIENTE"
    };

    // Conservación documental local/VPS con SHA-256
    let base_dir = artifacts_base_dir();
    let mut stored = Vec::new();
    match save_artifact_local(&base_dir, tenant, doc_id, "SIGNED_XML", "xml", signed_xml.as_bytes()) {
        Ok(a) => stored.push(("SIGNED_XML", a)),
        Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar SIGNED_XML"),
    }
    if let Some(app_resp) = &parsed.application_response_xml {
        match save_artifact_local(&base_dir, tenant, doc_id, "APPLICATION_RESPONSE", "xml", app_resp.as_bytes()) {
            Ok(a) => stored.push(("APPLICATION_RESPONSE", a)),
            Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar APPLICATION_RESPONSE"),
        }
        if let Ok(att) = build_attached_document_xml(env, &full_number, issue_date, issue_time, &ubl_issuer, &ubl_customer, &signed_xml, app_resp) {
            match save_artifact_local(&base_dir, tenant, doc_id, "ATTACHED_DOCUMENT", "xml", att.as_bytes()) {
                Ok(a) => stored.push(("ATTACHED_DOCUMENT", a)),
                Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar ATTACHED_DOCUMENT"),
            }
        }
    }
    let (g_lines, g_taxes) = build_graphic_details(&lines);
    let payment_label = payment_display_label(&snap, &payment);
    let doc_title = match doc_code.as_str() {
        "20" => "Documento Equivalente POS",
        "91" => "Nota Crédito Electrónica",
        "92" => "Nota Débito Electrónica",
        _ => "Factura Electrónica de Venta",
    };
    let issuer_nit_full = format!("{}-{}", ubl_issuer.nit, ubl_issuer.dv);
    let subtotal_str = crate::fiscal::cufe::amount(ubl.base_cents);
    let tax_total_str = crate::fiscal::cufe::amount(ubl.iva_cents + ubl.inc_cents);
    let total_str = crate::fiscal::cufe::amount(ubl.total_cents);
    let graphic_doc = GraphicDocument {
        title: doc_title,
        number: &full_number,
        issue_date,
        issue_time,
        issuer_name: &ubl_issuer.registration_name,
        issuer_nit: &issuer_nit_full,
        issuer_address: &ubl_issuer.address_line,
        issuer_responsibilities: &ubl_issuer.fiscal_responsibilities,
        issuer_email: &ubl_issuer.email,
        resolution_legend: resolution_legend_str.as_deref(),
        customer_name: &ubl_customer.name,
        customer_id: &ubl_customer.id_number,
        customer_email: ubl_customer.email.as_deref(),
        payment_label: &payment_label,
        cufe_or_cude_label: if doc_code == "01" { "CUFE" } else { "CUDE" },
        cufe_or_cude: &ubl.uuid,
        qr_url: &ubl.qr_url,
        lines: &g_lines,
        taxes: &g_taxes,
        subtotal: &subtotal_str,
        tax_total: &tax_total_str,
        total: &total_str,
    };
    if let Ok(html) = render_graphic_html(&graphic_doc) {
        match save_artifact_local(&base_dir, tenant, doc_id, "HTML_TICKET", "html", html.as_bytes()) {
            Ok(a) => stored.push(("HTML_TICKET", a)),
            Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar HTML_TICKET"),
        }
    }
    let mut pdf_url_val: Option<String> = None;
    match render_graphic_pdf(&graphic_doc) {
        Ok(pdf_bytes) => {
            match save_artifact_local(&base_dir, tenant, doc_id, "PDF", "pdf", &pdf_bytes) {
                Ok(a) => {
                    stored.push(("PDF", a));
                    pdf_url_val = Some(format!("/v1/fiscal/documents/{doc_id}/artifacts/PDF"));
                }
                Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo guardar PDF"),
            }
        }
        Err(e) => tracing::warn!(%doc_id, error = %e, "no se pudo generar PDF gráfico"),
    }

    let mut wtx = db::begin_system_tx(pool, tenant, Some(branch)).await?;
    sqlx::query(
        "insert into fiscal_transmission_attempts
           (tenant_id, fiscal_document_id, soap_action, track_id, http_status,
            dian_status_code, dian_status_message, response_xml_sha256)
         values ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(tenant)
    .bind(doc_id)
    .bind(soap_action)
    .bind(&parsed.track_id)
    .bind(http_status as i32)
    .bind(&parsed.status_code)
    .bind(&parsed.status_description)
    .bind(sha256_hex(raw_body.as_bytes()))
    .execute(&mut *wtx)
    .await?;

    for (kind, art) in stored {
        sqlx::query(
            "insert into fiscal_artifacts (tenant_id, fiscal_document_id, kind, storage_key, sha256, byte_size)
             values ($1, $2, $3, $4, $5, $6)
             on conflict (fiscal_document_id, kind) do update set
                storage_key = excluded.storage_key, sha256 = excluded.sha256, byte_size = excluded.byte_size",
        )
        .bind(tenant)
        .bind(doc_id)
        .bind(kind)
        .bind(&art.relative_key)
        .bind(&art.sha256)
        .bind(art.byte_size)
        .execute(&mut *wtx)
        .await?;
    }

    let delay_secs = crate::fiscal::backoff(attempts + 1).num_seconds();
    sqlx::query(
        "update fiscal_documents
            set status_id = public.tipo_id('DOCF', $2), attempts = $3,
                cude = $4, qr_url = $5, pdf_url = coalesce($11, pdf_url), track_id = coalesce($6, track_id),
                dian_status_code = $7, dian_status_message = $8, last_error = $9, provider = 'NEXA',
                sent_at = coalesce(sent_at, now()),
                accepted_at = case when $2 = 'ACEPTADO' then now() else accepted_at end,
                next_attempt_at = now() + ($10 * interval '1 second'),
                lease_expires_at = null,
                updated_at = now()
          where id = $1",
    )
    .bind(doc_id)
    .bind(new_status)
    .bind(attempts + 1)
    .bind(&ubl.uuid)
    .bind(&ubl.qr_url)
    .bind(&parsed.track_id)
    .bind(&parsed.status_code)
    .bind(&parsed.status_description)
    .bind(if parsed.errors.is_empty() { None } else { Some(parsed.errors.join("; ")) })
    .bind(delay_secs)
    .bind(&pdf_url_val)
    .execute(&mut *wtx)
    .await?;
    if new_status == "ACEPTADO" {
        crate::fiscal::delivery::enqueue_delivery_tx(&mut wtx, tenant, doc_id, &snap).await?;
    }
    wtx.commit().await?;
    if new_status == "ACEPTADO" {
        crate::fiscal::delivery::kick_deliveries(pool);
    }
    Ok(new_status.to_string())
}

// 5. Consulta y descarga segura de artefactos fiscales (XML firmado, ApplicationResponse, AttachedDocument, HTML/PDF)

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FiscalArtifactView {
    pub kind: String,
    pub sha256: String,
    pub byte_size: i64,
    pub created_at: DateTime<Utc>,
}

pub(super) async fn list_document_artifacts(
    State(state): State<AppState>,
    user: AuthUser,
    Path(doc_id): Path<Uuid>,
) -> ApiResult<Json<Vec<FiscalArtifactView>>> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require(Action::Read)?;
    let exists: bool = sqlx::query_scalar("select exists(select 1 from fiscal_documents where id = $1)")
        .bind(doc_id)
        .fetch_one(&mut *tx)
        .await?;
    if !exists {
        return Err(ApiError::Domain(DomainError::NotFound));
    }
    let rows = sqlx::query_as::<_, FiscalArtifactView>(
        "select kind, sha256, byte_size, created_at
           from fiscal_artifacts
          where fiscal_document_id = $1
          order by created_at asc",
    )
    .bind(doc_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

pub(super) async fn download_document_artifact(
    State(state): State<AppState>,
    user: AuthUser,
    Path((doc_id, kind_raw)): Path<(Uuid, String)>,
) -> ApiResult<axum::response::Response> {
    let kind = kind_raw.trim().to_uppercase();
    let (content_type, ext) = match kind.as_str() {
        "SIGNED_XML" | "APPLICATION_RESPONSE" | "ATTACHED_DOCUMENT" => {
            ("application/xml; charset=utf-8", "xml")
        }
        "HTML_TICKET" => ("text/html; charset=utf-8", "html"),
        "PDF" => ("application/pdf", "pdf"),
        _ => return Err(error::validation("Tipo de artefacto fiscal inválido")),
    };
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require(Action::Read)?;
    let row: Option<(String, String, i64)> = sqlx::query_as(
        "select a.storage_key, f.prefix, f.number
           from fiscal_artifacts a
           join fiscal_documents f on f.id = a.fiscal_document_id
          where a.fiscal_document_id = $1 and a.kind = $2",
    )
    .bind(doc_id)
    .bind(&kind)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    let Some((rel_key, prefix, number)) = row else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };
    if rel_key.contains("..") || rel_key.starts_with('/') || rel_key.starts_with('\\') {
        return Err(ApiError::Domain(DomainError::NotFound));
    }
    let full_path = artifacts_base_dir().join(&rel_key);
    let bytes = std::fs::read(&full_path).map_err(|_| ApiError::Domain(DomainError::NotFound))?;
    let filename = format!("{prefix}{number}-{}.{ext}", kind.to_lowercase());
    let mut resp = (StatusCode::OK, bytes).into_response();
    resp.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Ok(disp) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
        resp.headers_mut().insert(header::CONTENT_DISPOSITION, disp);
    }
    Ok(resp)
}