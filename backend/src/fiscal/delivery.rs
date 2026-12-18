//! Cola de entrega electrónica al adquirente (`public.fiscal_deliveries`) y envío
//! desacoplado por correo con adjuntos DIAN (PDF + ZIP con AttachedDocument XML) vía Resend.

use std::collections::HashMap;
use std::io::{Cursor, Write};
use std::path::{Path as FsPath, PathBuf};
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, State};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;
use zip::CompressionMethod;
use zip::write::SimpleFileOptions;

use base64::{Engine, engine::general_purpose::STANDARD as B64};

use crate::auth::{AuthUser, Claims};
use crate::error::{self, ApiError, DomainError};
use crate::fiscal::dian_worker::artifacts_base_dir;
use crate::fiscal::{ApiResult, backoff, worker_enabled};
use crate::tenancy::{self, Action};
use crate::{AppState, db};

pub(crate) const MAX_DELIVERY_ATTEMPTS: i32 = 6;

#[derive(Clone, Debug)]
pub(crate) struct DeliveryMailConfig {
    pub(crate) resend_api_key: Option<String>,
    pub(crate) mail_from: String,
    pub(crate) api_url: String,
    pub(crate) artifacts_dir: PathBuf,
}

impl DeliveryMailConfig {
    pub(crate) fn from_env() -> Self {
        let resend_api_key = std::env::var("RESEND_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let mail_from = std::env::var("MAIL_FROM")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Nexa POS <noreply@nexa.local>".into());
        let api_url = std::env::var("RESEND_API_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "https://api.resend.com/emails".into());
        Self {
            resend_api_key,
            mail_from,
            api_url,
            artifacts_dir: artifacts_base_dir(),
        }
    }
}

/// Valida formato básico de correo electrónico de destinatario.
pub(crate) fn valid_recipient_email(email: Option<&str>) -> Option<String> {
    let s = email?.trim();
    if s.is_empty() || s.len() > 254 || s.chars().any(char::is_whitespace) {
        return None;
    }
    let (local, domain) = s.split_once('@')?;
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
        || domain.contains("..")
    {
        return None;
    }
    Some(s.to_string())
}

/// Encola de forma idempotente el envío por correo cuando un documento fiscal es `ACEPTADO`
/// y el adquirente en `snapshot_json` tiene correo electrónico válido.
pub(crate) async fn enqueue_delivery_tx(
    tx: &mut Transaction<'_, Postgres>,
    tenant: Uuid,
    doc_id: Uuid,
    snapshot: &serde_json::Value,
) -> Result<bool, sqlx::Error> {
    let Some(email) = valid_recipient_email(snapshot["customer"]["email"].as_str()) else {
        return Ok(false);
    };
    let rows = sqlx::query(
        "insert into fiscal_deliveries (tenant_id, fiscal_document_id, recipient_email, status)
         values ($1, $2, $3, 'PENDIENTE')
         on conflict (fiscal_document_id) do nothing",
    )
    .bind(tenant)
    .bind(doc_id)
    .bind(&email)
    .execute(&mut **tx)
    .await?
    .rows_affected();
    Ok(rows > 0)
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn doc_title_for_code(code: Option<&str>) -> &'static str {
    match code.unwrap_or("20") {
        "01" => "Factura Electrónica de Venta",
        "20" => "Documento Equivalente POS",
        "91" => "Nota Crédito Electrónica",
        "92" => "Nota Débito Electrónica",
        _ => "Documento Electrónico",
    }
}

fn build_delivery_zip(
    full_num: &str,
    xml_bytes: Option<&[u8]>,
    pdf_bytes: Option<&[u8]>,
) -> Result<Vec<u8>, String> {
    if xml_bytes.is_none() && pdf_bytes.is_none() {
        return Ok(Vec::new());
    }
    let mut cursor = Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut cursor);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        if let Some(xml) = xml_bytes {
            zip.start_file(format!("{full_num}.xml"), opts)
                .map_err(|e| format!("zip start xml: {e}"))?;
            zip.write_all(xml).map_err(|e| format!("zip write xml: {e}"))?;
        }
        if let Some(pdf) = pdf_bytes {
            zip.start_file(format!("{full_num}.pdf"), opts)
                .map_err(|e| format!("zip start pdf: {e}"))?;
            zip.write_all(pdf).map_err(|e| format!("zip write pdf: {e}"))?;
        }
        zip.finish().map_err(|e| format!("zip finish: {e}"))?;
    }
    Ok(cursor.into_inner())
}

fn read_safe_artifact(base_dir: &FsPath, rel_key: &str) -> Option<Vec<u8>> {
    if rel_key.contains("..") || rel_key.starts_with('/') || rel_key.starts_with('\\') {
        return None;
    }
    std::fs::read(base_dir.join(rel_key)).ok()
}

fn render_delivery_email_html(
    doc_title: &str,
    full_num: &str,
    issuer_name: &str,
    customer_name: &str,
    issue_date: &str,
    total: &str,
    cufe_or_cude: Option<&str>,
    qr_url: Option<&str>,
) -> String {
    let cufe_row = cufe_or_cude
        .filter(|s| !s.trim().is_empty())
        .map(|c| {
            format!(
                "<p style=\"font-size:12px;color:#52525b;word-break:break-all\"><strong>CUFE/CUDE:</strong> {}</p>",
                esc_html(c)
            )
        })
        .unwrap_or_default();
    let qr_btn = qr_url
        .filter(|s| s.starts_with("http"))
        .map(|u| {
            format!(
                "<p style=\"margin-top:16px\"><a href=\"{}\" style=\"display:inline-block;background:#111827;color:#ffffff;padding:10px 16px;border-radius:6px;text-decoration:none;font-size:13px\">Verificar en catálogo DIAN</a></p>",
                esc_html(u)
            )
        })
        .unwrap_or_default();
    format!(
        r#"<!doctype html><html lang="es"><body style="font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;color:#18181b;max-width:600px;margin:0 auto;padding:20px">
<h2 style="margin:0 0 8px;font-size:18px">{title} {num}</h2>
<p style="margin:0 0 12px;font-size:14px">Hola <strong>{cust}</strong>,</p>
<p style="margin:0 0 12px;font-size:14px"><strong>{issuer}</strong> te envía tu comprobante electrónico validado ante la DIAN. En los archivos adjuntos encontrarás la representación gráfica en PDF y el contenedor XML oficial.</p>
<div style="border:1px solid #e4e4e7;border-radius:8px;padding:12px 14px;background:#fafafa;font-size:13px">
  <div><strong>Documento:</strong> {title} {num}</div>
  <div><strong>Fecha de emisión:</strong> {date}</div>
  <div><strong>Total:</strong> COP $ {tot}</div>
</div>
{cufe_row}
{qr_btn}
<p style="margin-top:20px;font-size:11px;color:#71717a">Enviado automáticamente por NEXA POS.</p>
</body></html>"#,
        title = esc_html(doc_title),
        num = esc_html(full_num),
        cust = esc_html(customer_name),
        issuer = esc_html(issuer_name),
        date = esc_html(issue_date),
        tot = esc_html(total),
    )
}

async fn mark_delivery_outcome(
    pool: &PgPool,
    tenant: Uuid,
    delivery_id: Uuid,
    attempts: i32,
    sent: bool,
    permanent_fail: bool,
    error_msg: Option<&str>,
) -> Result<(), sqlx::Error> {
    let next_attempts = attempts + 1;
    let new_status = if sent {
        "ENVIADO"
    } else if permanent_fail || next_attempts >= MAX_DELIVERY_ATTEMPTS {
        "FALLIDO"
    } else {
        "PENDIENTE"
    };
    let delay_secs = backoff(next_attempts).num_seconds();
    let mut tx = db::begin_system_tx(pool, tenant, None).await?;
    sqlx::query(
        "update fiscal_deliveries
            set status = $2,
                attempts = $3,
                last_error = $4,
                sent_at = case when $2 = 'ENVIADO' then now() else sent_at end,
                next_attempt_at = now() + ($5 * interval '1 second'),
                updated_at = now()
          where id = $1",
    )
    .bind(delivery_id)
    .bind(new_status)
    .bind(next_attempts)
    .bind(error_msg.map(|m| m.chars().take(500).collect::<String>()))
    .bind(delay_secs)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Procesa las entregas pendientes de correo electrónico usando la configuración suministrada.
pub(crate) async fn process_due_deliveries_with_config(
    pool: &PgPool,
    limit: i32,
    cfg: &DeliveryMailConfig,
) -> anyhow::Result<usize> {
    let due: Vec<(Uuid, Uuid, Uuid, String, i32)> = sqlx::query_as(
        "select id, tenant_id, fiscal_document_id, recipient_email, attempts
           from private.fiscal_claim_deliveries($1)",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    if due.is_empty() {
        return Ok(0);
    }

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()?;

    let mut processed = 0usize;
    for (delivery_id, tenant, doc_id, recipient_email, attempts) in due {
        processed += 1;
        let Some(api_key) = cfg.resend_api_key.as_deref() else {
            mark_delivery_outcome(
                pool,
                tenant,
                delivery_id,
                attempts,
                false,
                false,
                Some("RESEND_API_KEY no configurada en el servidor"),
            )
            .await?;
            continue;
        };

        let mut tx = db::begin_system_tx(pool, tenant, None).await?;
        let doc_row: Option<(
            String,
            i64,
            Option<String>,
            Option<String>,
            Option<String>,
            Option<serde_json::Value>,
        )> = sqlx::query_as(
            "select prefix, number, dian_doc_code, cude, qr_url, snapshot_json
               from fiscal_documents where id = $1",
        )
        .bind(doc_id)
        .fetch_optional(&mut *tx)
        .await?;

        let artifact_rows: Vec<(String, String)> = sqlx::query_as(
            "select kind, storage_key
               from fiscal_artifacts
              where fiscal_document_id = $1
                and kind in ('ATTACHED_DOCUMENT', 'SIGNED_XML', 'PDF')",
        )
        .bind(doc_id)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;

        let Some((prefix, number, dian_doc_code, cude, qr_url, snapshot_opt)) = doc_row else {
            mark_delivery_outcome(
                pool,
                tenant,
                delivery_id,
                attempts,
                false,
                true,
                Some("Documento fiscal asociado no encontrado"),
            )
            .await?;
            continue;
        };

        let files: HashMap<String, Vec<u8>> = artifact_rows
            .into_iter()
            .filter_map(|(kind, key)| {
                read_safe_artifact(&cfg.artifacts_dir, &key).map(|bytes| (kind, bytes))
            })
            .collect();

        let full_num = format!("{prefix}{number}");
        let xml_bytes = files
            .get("ATTACHED_DOCUMENT")
            .or_else(|| files.get("SIGNED_XML"))
            .map(Vec::as_slice);
        let pdf_bytes = files.get("PDF").map(Vec::as_slice);

        let zip_bytes = match build_delivery_zip(&full_num, xml_bytes, pdf_bytes) {
            Ok(z) => z,
            Err(e) => {
                mark_delivery_outcome(
                    pool,
                    tenant,
                    delivery_id,
                    attempts,
                    false,
                    false,
                    Some(&e),
                )
                .await?;
                continue;
            }
        };

        let mut attachments = Vec::new();
        if let Some(pdf) = pdf_bytes {
            attachments.push(serde_json::json!({
                "filename": format!("{full_num}.pdf"),
                "content": B64.encode(pdf),
                "content_type": "application/pdf",
            }));
        }
        if !zip_bytes.is_empty() {
            attachments.push(serde_json::json!({
                "filename": format!("{full_num}.zip"),
                "content": B64.encode(&zip_bytes),
                "content_type": "application/zip",
            }));
        }

        let snap = snapshot_opt.unwrap_or_default();
        let doc_title = doc_title_for_code(dian_doc_code.as_deref());
        let issuer_name = snap["issuer"]["business_name"]
            .as_str()
            .or_else(|| snap["issuer"]["name"].as_str())
            .unwrap_or("Emisor electrónico");
        let customer_name = snap["customer"]["name"]
            .as_str()
            .unwrap_or("Cliente");
        let issue_date = snap["issue_date"].as_str().unwrap_or("");
        let total = snap["totals"]["fiscal_payable_amount"]
            .as_str()
            .or_else(|| snap["totals"]["total"].as_str())
            .unwrap_or("0.00");
        let subject = format!("{doc_title} {full_num} — {issuer_name}");
        let html = render_delivery_email_html(
            doc_title,
            &full_num,
            issuer_name,
            customer_name,
            issue_date,
            total,
            cude.as_deref(),
            qr_url.as_deref(),
        );

        let mut payload = serde_json::json!({
            "from": cfg.mail_from,
            "to": [recipient_email],
            "subject": subject,
            "html": html,
        });
        if !attachments.is_empty() {
            payload["attachments"] = serde_json::Value::Array(attachments);
        }

        let resp = http
            .post(&cfg.api_url)
            .bearer_auth(api_key)
            .json(&payload)
            .send()
            .await;

        match resp {
            Ok(res) if res.status().is_success() => {
                mark_delivery_outcome(pool, tenant, delivery_id, attempts, true, false, None)
                    .await?;
            }
            Ok(res) => {
                let code = res.status().as_u16();
                let body_txt = res.text().await.unwrap_or_default();
                let permanent = (400..500).contains(&code) && code != 429;
                let msg = format!("Resend HTTP {code}: {body_txt}");
                mark_delivery_outcome(
                    pool,
                    tenant,
                    delivery_id,
                    attempts,
                    false,
                    permanent,
                    Some(&msg),
                )
                .await?;
            }
            Err(err) => {
                let msg = format!("Error de red enviando correo: {err}");
                mark_delivery_outcome(
                    pool,
                    tenant,
                    delivery_id,
                    attempts,
                    false,
                    false,
                    Some(&msg),
                )
                .await?;
            }
        }
    }

    Ok(processed)
}

/// Procesa entregas pendientes usando variables de entorno (`RESEND_API_KEY`, `MAIL_FROM`).
pub async fn process_due_deliveries(pool: &PgPool, limit: i32) -> anyhow::Result<usize> {
    let cfg = DeliveryMailConfig::from_env();
    process_due_deliveries_with_config(pool, limit, &cfg).await
}

/// Lanza un despacho inmediato en segundo plano para entregar comprobantes por correo sin esperar al ciclo.
pub(crate) fn kick_deliveries(pool: &PgPool) {
    if !worker_enabled() {
        return;
    }
    let pool = pool.clone();
    tokio::spawn(async move {
        if let Err(e) = process_due_deliveries(&pool, 20).await {
            tracing::error!(error = %e, "falló el envío inmediato de correos fiscales");
        }
    });
}

// ------------------------------------------------------------------ API HTTP

#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct FiscalDeliveryView {
    pub id: Uuid,
    pub recipient_email: String,
    pub status: String,
    pub attempts: i32,
    pub last_error: Option<String>,
    pub sent_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize, Default)]
pub struct ResendDeliveryRequest {
    pub email: Option<String>,
}

pub(crate) async fn list_document_deliveries(
    State(state): State<AppState>,
    user: AuthUser,
    Path(doc_id): Path<Uuid>,
) -> ApiResult<Json<Vec<FiscalDeliveryView>>> {
    let (scope, mut tx) = tenancy::begin(&state.pool, &user.claims).await?;
    scope.require(Action::Read)?;
    let exists: bool =
        sqlx::query_scalar("select exists(select 1 from fiscal_documents where id = $1)")
            .bind(doc_id)
            .fetch_one(&mut *tx)
            .await?;
    if !exists {
        return Err(ApiError::Domain(DomainError::NotFound));
    }
    let rows = sqlx::query_as::<_, FiscalDeliveryView>(
        "select id, recipient_email, status, attempts, last_error, sent_at, created_at, updated_at
           from fiscal_deliveries
          where fiscal_document_id = $1
          order by created_at desc",
    )
    .bind(doc_id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(Json(rows))
}

pub(crate) async fn resend_delivery_core(
    pool: &PgPool,
    claims: &Claims,
    doc_id: Uuid,
    email_override: Option<String>,
) -> ApiResult<FiscalDeliveryView> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    if !scope.is_admin() {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }
    let doc_row: Option<(String, Option<serde_json::Value>)> = sqlx::query_as(
        "select t.tima_codigo, f.snapshot_json
           from fiscal_documents f
           join tbl_tipos_maestra t on t.tima_id = f.status_id
          where f.id = $1",
    )
    .bind(doc_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((status, snap_opt)) = doc_row else {
        return Err(ApiError::Domain(DomainError::NotFound));
    };
    if status != "ACEPTADO" {
        return Err(error::state(
            "Solo se pueden enviar por correo documentos aceptados por la DIAN",
        ));
    }

    let snap_email = snap_opt
        .as_ref()
        .and_then(|s| s["customer"]["email"].as_str())
        .map(str::to_string);
    let candidate = email_override.as_deref().or(snap_email.as_deref());
    let Some(recipient_email) = valid_recipient_email(candidate) else {
        return Err(error::validation(
            "El documento no tiene un correo electrónico de destino válido",
        ));
    };

    let view = sqlx::query_as::<_, FiscalDeliveryView>(
        "insert into fiscal_deliveries (tenant_id, fiscal_document_id, recipient_email, status, attempts, last_error, next_attempt_at)
         values ($1, $2, $3, 'PENDIENTE', 0, null, now())
         on conflict (fiscal_document_id) do update set
            recipient_email = excluded.recipient_email,
            status = 'PENDIENTE',
            attempts = 0,
            last_error = null,
            next_attempt_at = now(),
            updated_at = now()
         returning id, recipient_email, status, attempts, last_error, sent_at, created_at, updated_at",
    )
    .bind(scope.tenant)
    .bind(doc_id)
    .bind(&recipient_email)
    .fetch_one(&mut *tx)
    .await?;
    tx.commit().await?;
    kick_deliveries(pool);
    Ok(view)
}

pub(crate) async fn resend_document_delivery(
    State(state): State<AppState>,
    user: AuthUser,
    Path(doc_id): Path<Uuid>,
    body: Option<Json<ResendDeliveryRequest>>,
) -> ApiResult<Json<FiscalDeliveryView>> {
    let email = body.and_then(|Json(b)| b.email);
    Ok(Json(
        resend_delivery_core(&state.pool, &user.claims, doc_id, email).await?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_recipient_emails() {
        assert_eq!(
            valid_recipient_email(Some("  cliente@ejemplo.co ")).as_deref(),
            Some("cliente@ejemplo.co")
        );
        assert!(valid_recipient_email(None).is_none());
        assert!(valid_recipient_email(Some("")).is_none());
        assert!(valid_recipient_email(Some("sin-arroba.co")).is_none());
        assert!(valid_recipient_email(Some("a@b")).is_none());
        assert!(valid_recipient_email(Some("a@b..co")).is_none());
        assert!(valid_recipient_email(Some("con espacio@ejemplo.co")).is_none());
    }

    #[test]
    fn builds_zip_with_xml_and_pdf() {
        let zip = build_delivery_zip("FE10", Some(b"<AttachedDocument/>"), Some(b"%PDF-1.4"))
            .unwrap();
        let mut archive = zip::ZipArchive::new(Cursor::new(zip)).unwrap();
        assert_eq!(archive.len(), 2);
        assert!(archive.by_name("FE10.xml").is_ok());
        assert!(archive.by_name("FE10.pdf").is_ok());
    }
}
