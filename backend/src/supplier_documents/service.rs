//! Reglas y transacciones de la captura de facturas: subir, listar, ver,
//! confirmar, reintentar y descartar. Todo pasa por `tenancy` (RLS) y el
//! permiso `purchases:receive` se comprueba justo después de abrir la
//! transacción.

use std::collections::HashSet;

use axum::http::StatusCode;
use base64::Engine;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::types::Json as SqlJson;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::extract::{AiConfig, KnownCode};
use super::matching::{self, ProductSuggestion};
use super::parsed::ParsedInvoice;
use super::{
    ConfirmRequest, ConfirmResponse, ConfirmSupplier, ListQuery, SupplierDocumentChecks,
    SupplierDocumentDetail, SupplierDocumentLine, SupplierDocumentSummary, UploadFile,
    UploadRequest, validate, xml_dian,
};
use crate::auth::Claims;
use crate::error::{self, ApiError, DomainError};
use crate::tenancy::{self, Scope};
use crate::{procurement, products};

type Tx<'a> = Transaction<'a, Postgres>;

pub const PERMISSION: &str = "purchases:receive";
pub const STALE_ERROR: &str = "La lectura se demoró demasiado. Probá de nuevo.";
const MAX_FILES: usize = 6;
const MAX_FILE_BYTES: usize = 8 * 1024 * 1024;
const MAX_TOTAL_BYTES: usize = 20 * 1024 * 1024;

fn coded(status: StatusCode, code: &'static str, msg: impl Into<String>) -> ApiError {
    error::coded(status, code, msg, None)
}

fn unprocessable(code: &'static str, msg: impl Into<String>) -> ApiError {
    coded(StatusCode::UNPROCESSABLE_ENTITY, code, msg)
}

fn not_found() -> ApiError {
    ApiError::Domain(DomainError::NotFound)
}

/// Fecha de hoy en Colombia (UTC−5, sin horario de verano).
fn today_co() -> NaiveDate {
    (Utc::now() - chrono::Duration::hours(5)).date_naive()
}

// ------------------------------------------------------------ archivos

#[derive(Debug, Clone)]
pub struct DecodedFile {
    pub name: String,
    pub mime: &'static str,
    pub data: Vec<u8>,
}

/// Tipo real del archivo por sus primeros bytes.
pub fn sniff_kind(data: &[u8]) -> Option<&'static str> {
    if let Some(img) = crate::product_images::sniff(data) {
        return Some(img);
    }
    if data.starts_with(b"PK\x03\x04") {
        return Some("application/zip");
    }
    let head = &data[..data.len().min(1024)];
    if head.windows(5).any(|w| w == b"%PDF-") {
        return Some("application/pdf");
    }
    let text = head.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(head);
    if text.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'<') {
        return Some("application/xml");
    }
    None
}

fn claimed_mime(mime: &str) -> Option<&'static str> {
    Some(match mime.trim().to_lowercase().as_str() {
        "image/jpeg" | "image/jpg" => "image/jpeg",
        "image/png" => "image/png",
        "image/webp" => "image/webp",
        "application/pdf" => "application/pdf",
        "application/xml" | "text/xml" => "application/xml",
        "application/zip" | "application/x-zip-compressed" => "application/zip",
        _ => return None,
    })
}

/// Decodifica y valida los archivos (tipo real, tamaño, cantidad).
pub fn decode_files(files: &[UploadFile]) -> Result<Vec<DecodedFile>, ApiError> {
    if files.is_empty() || files.len() > MAX_FILES {
        return Err(unprocessable(
            "archivo_no_soportado",
            "Subí de 1 a 6 archivos.",
        ));
    }
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut total = 0usize;
    let mut out = Vec::with_capacity(files.len());
    for f in files {
        let claimed = claimed_mime(&f.mime).ok_or_else(|| {
            unprocessable(
                "archivo_no_soportado",
                "Solo se aceptan fotos (JPG, PNG, WebP), PDF, XML o ZIP.",
            )
        })?;
        let raw = f
            .data_base64
            .split_once(";base64,")
            .map(|(_, b)| b)
            .unwrap_or(&f.data_base64)
            .trim();
        if raw.len() > MAX_FILE_BYTES * 4 / 3 + 8 {
            return Err(unprocessable(
                "archivo_muy_grande",
                "Cada archivo puede pesar hasta 8 MB.",
            ));
        }
        let data = b64
            .decode(raw)
            .map_err(|_| unprocessable("archivo_no_soportado", "El archivo no se pudo leer."))?;
        if data.is_empty() {
            return Err(unprocessable(
                "archivo_no_soportado",
                "El archivo está vacío.",
            ));
        }
        if data.len() > MAX_FILE_BYTES {
            return Err(unprocessable(
                "archivo_muy_grande",
                "Cada archivo puede pesar hasta 8 MB.",
            ));
        }
        total += data.len();
        if total > MAX_TOTAL_BYTES {
            return Err(unprocessable(
                "archivo_muy_grande",
                "Entre todos los archivos pueden pesar hasta 20 MB.",
            ));
        }
        let real = sniff_kind(&data).ok_or_else(|| {
            unprocessable(
                "archivo_no_soportado",
                "El archivo no es una foto, un PDF, un XML ni un ZIP.",
            )
        })?;
        let compatible =
            real == claimed || (claimed.starts_with("image/") && real.starts_with("image/"));
        if !compatible {
            return Err(unprocessable(
                "archivo_no_soportado",
                "El contenido del archivo no corresponde a su tipo.",
            ));
        }
        out.push(DecodedFile {
            name: f.name.trim().chars().take(200).collect(),
            mime: real,
            data,
        });
    }
    Ok(out)
}

/// Qué se guarda y cómo se lee.
#[derive(Debug)]
pub struct Plan {
    pub source: &'static str,
    pub xml: Option<Vec<u8>>,
    /// Páginas visibles (fotos y PDF), en orden.
    pub visual: Vec<DecodedFile>,
}

pub fn plan(files: Vec<DecodedFile>) -> Result<Plan, ApiError> {
    let mut xml = None;
    let mut visual = Vec::new();
    for f in files {
        match f.mime {
            "application/xml" => {
                if xml.is_none() {
                    xml = Some(f.data);
                }
            }
            "application/zip" => {
                let z = xml_dian::unzip(&f.data).map_err(|m| unprocessable("xml_invalido", m))?;
                if xml.is_none() {
                    xml = z.xml;
                }
                if let Some(pdf) = z.pdf {
                    visual.push(DecodedFile {
                        name: "factura.pdf".into(),
                        mime: "application/pdf",
                        data: pdf,
                    });
                }
            }
            _ => visual.push(f),
        }
    }
    if xml.is_none() && visual.is_empty() {
        return Err(unprocessable(
            "xml_invalido",
            "El ZIP no trae la factura (XML o PDF).",
        ));
    }
    let source = if xml.is_some() {
        "XML"
    } else if visual.iter().any(|f| f.mime == "application/pdf") {
        "PDF"
    } else {
        "FOTO"
    };
    Ok(Plan {
        source,
        xml,
        visual,
    })
}

// ------------------------------------------------------------ lectura

#[derive(sqlx::FromRow)]
struct DocRow {
    id: Uuid,
    status: String,
    stale: bool,
    source: String,
    supplier_id: Option<Uuid>,
    supplier_name: Option<String>,
    invoice_number: Option<String>,
    issue_date: Option<NaiveDate>,
    total: Option<Decimal>,
    line_count: i64,
    purchase_id: Option<Uuid>,
    error: Option<String>,
    created_at: DateTime<Utc>,
    duplicate_of: Option<Uuid>,
    branch_id: Uuid,
    cufe: Option<String>,
    supplier_nit: Option<String>,
    supplier_dv: Option<String>,
    supplier_name_raw: Option<String>,
    subtotal: Option<Decimal>,
    tax_total: Option<Decimal>,
    warnings: Vec<String>,
    pages: i64,
}

const DOC_SELECT: &str = r#"
select d.id, tm.tima_codigo::text as status,
       coalesce(tm.tima_codigo = 'PROCESANDO'
                and coalesce(d.processing_since, d.created_at) < now() - interval '3 minutes', false) as stale,
       d.source, d.supplier_id, coalesce(s.name, d.supplier_name_raw) as supplier_name,
       d.invoice_number, d.issue_date, d.total,
       (select count(*) from supplier_document_lines l where l.document_id = d.id) as line_count,
       d.purchase_id, d.error, d.created_at, d.duplicate_of, d.branch_id, d.cufe,
       d.supplier_nit, d.supplier_dv, d.supplier_name_raw, d.subtotal, d.tax_total, d.warnings,
       (select count(*) from supplier_document_files f where f.document_id = d.id and f.page >= 1) as pages
  from supplier_documents d
  join tbl_tipos_maestra tm on tm.tima_id = d.status_id
  left join suppliers s on s.id = d.supplier_id
"#;

/// Estado que se muestra: PROCESANDO por más de 3 minutos es FALLIDO.
const EFFECTIVE_STATUS: &str = "case when tm.tima_codigo = 'PROCESANDO'
      and coalesce(d.processing_since, d.created_at) < now() - interval '3 minutes'
      then 'FALLIDO' else tm.tima_codigo::text end";

fn summary_of(row: &DocRow, can_see_costs: bool) -> SupplierDocumentSummary {
    let (status, error) = if row.stale {
        ("FALLIDO".to_string(), Some(STALE_ERROR.to_string()))
    } else {
        (row.status.clone(), row.error.clone())
    };
    SupplierDocumentSummary {
        id: row.id,
        status,
        source: row.source.clone(),
        supplier_id: row.supplier_id,
        supplier_name: row.supplier_name.clone(),
        invoice_number: row.invoice_number.clone(),
        issue_date: row.issue_date,
        total: row.total.filter(|_| can_see_costs),
        line_count: row.line_count,
        purchase_id: row.purchase_id,
        error,
        created_at: row.created_at,
        duplicate_of: row.duplicate_of,
    }
}

async fn doc_row(tx: &mut Tx<'_>, id: Uuid) -> Result<Option<DocRow>, ApiError> {
    let sql = format!("{DOC_SELECT} where d.id = $1");
    Ok(sqlx::query_as::<_, DocRow>(&sql)
        .bind(id)
        .fetch_optional(&mut **tx)
        .await?)
}

async fn summary_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    id: Uuid,
) -> Result<Option<SupplierDocumentSummary>, ApiError> {
    let can = scope.has_permission("costs:read");
    Ok(doc_row(tx, id).await?.map(|r| summary_of(&r, can)))
}

#[derive(sqlx::FromRow)]
struct LineRow {
    id: Uuid,
    line_no: i32,
    raw_code: Option<String>,
    raw_barcode: Option<String>,
    raw_description: String,
    qty: Decimal,
    unit_raw: Option<String>,
    pack_factor: Decimal,
    unit_cost: Option<Decimal>,
    discount: Decimal,
    tax_rate: Option<Decimal>,
    icl_amount: Decimal,
    line_total: Option<Decimal>,
    product_id: Option<Uuid>,
    product_name: Option<String>,
    match_method: Option<String>,
    match_score: Option<Decimal>,
    suggestions: SqlJson<Vec<ProductSuggestion>>,
    low_confidence: Vec<String>,
    avg_cost: Option<Decimal>,
    sale_price: Option<Decimal>,
}

/// Documento completo, con líneas, coincidencias y revisiones. Sin
/// `costs:read` todos los montos salen en `null`.
pub async fn detail_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    id: Uuid,
) -> Result<SupplierDocumentDetail, ApiError> {
    let can = scope.has_permission("costs:read");
    let row = doc_row(tx, id).await?.ok_or_else(not_found)?;
    let lines = sqlx::query_as::<_, LineRow>(
        r#"
        select l.id, l.line_no, l.raw_code, l.raw_barcode, l.raw_description, l.qty, l.unit_raw,
               l.pack_factor, l.unit_cost, l.discount, l.tax_rate, l.icl_amount, l.line_total,
               l.product_id, p.name as product_name, l.match_method, l.match_score,
               l.suggestions, l.low_confidence,
               coalesce(
                 (select case when sum(st.on_hand) > 0
                              then sum(st.on_hand * st.avg_cost) / sum(st.on_hand)
                              else max(st.avg_cost) end
                    from stock st
                   where st.branch_id = l.branch_id and st.product_id = l.product_id),
                 p.cost_price) as avg_cost,
               coalesce(bp.price, p.base_price) as sale_price
          from supplier_document_lines l
          left join products p on p.id = l.product_id
          left join branch_products bp on bp.branch_id = l.branch_id and bp.product_id = l.product_id
         where l.document_id = $1
         order by l.line_no
        "#,
    )
    .bind(id)
    .fetch_all(&mut **tx)
    .await?;

    let sum = validate::lines_sum(
        lines
            .iter()
            .map(|l| (l.qty, l.unit_cost, l.discount, l.tax_rate, l.icl_amount)),
    );
    let duplicate_purchase_id: Option<Uuid> = match (row.supplier_id, row.invoice_number.as_deref())
    {
        (Some(sid), Some(num)) => {
            sqlx::query_scalar(
                "select pr.id
                   from purchase_receipts pr
                   join tbl_tipos_maestra tm on tm.tima_id = pr.status_id
                  where pr.tenant_id = $1 and pr.supplier_id = $2 and pr.document_number = $3
                    and tm.tima_codigo <> 'ANULADA'
                    and pr.id is distinct from $4
                  order by pr.created_at
                  limit 1",
            )
            .bind(scope.tenant)
            .bind(sid)
            .bind(num)
            .bind(row.purchase_id)
            .fetch_optional(&mut **tx)
            .await?
        }
        _ => None,
    };

    let checks = SupplierDocumentChecks {
        lines_sum: if can && !lines.is_empty() {
            Some(sum)
        } else {
            None
        },
        totals_match: if lines.is_empty() {
            None
        } else {
            validate::totals_match(sum, row.total)
        },
        nit_valid: validate::nit_valid(row.supplier_nit.as_deref(), row.supplier_dv.as_deref()),
        date_ok: validate::date_ok(row.issue_date, today_co()),
        duplicate_purchase_id,
    };

    let lines = lines
        .into_iter()
        .map(|l| {
            let cost_alert = match (can, l.product_id, l.unit_cost) {
                (true, Some(_), Some(cost)) => Some(validate::cost_alert(
                    l.avg_cost,
                    validate::unit_cost_per_unit(
                        l.qty,
                        cost,
                        l.discount,
                        l.icl_amount,
                        l.pack_factor,
                    ),
                    l.sale_price,
                )),
                _ => None,
            };
            SupplierDocumentLine {
                id: l.id,
                line_no: l.line_no,
                raw_code: l.raw_code,
                raw_barcode: l.raw_barcode,
                raw_description: l.raw_description,
                qty: l.qty.normalize(),
                unit_raw: l.unit_raw,
                pack_factor: l.pack_factor.normalize(),
                units_total: (l.qty * l.pack_factor).normalize(),
                unit_cost: l.unit_cost.filter(|_| can).map(|c| c.round_dp(2)),
                discount: can.then_some(l.discount),
                tax_rate: l.tax_rate,
                icl_amount: can.then_some(l.icl_amount),
                line_total: l.line_total.filter(|_| can),
                product_id: l.product_id,
                product_name: l.product_name,
                match_method: l.match_method,
                match_score: l.match_score,
                suggestions: l.suggestions.0,
                low_confidence: l.low_confidence,
                cost_alert,
            }
        })
        .collect();

    Ok(SupplierDocumentDetail {
        summary: summary_of(&row, can),
        branch_id: row.branch_id,
        cufe: row.cufe,
        supplier_nit: row.supplier_nit,
        supplier_name_raw: row.supplier_name_raw,
        subtotal: row.subtotal.filter(|_| can),
        tax_total: row.tax_total.filter(|_| can),
        pages: row.pages,
        warnings: row.warnings,
        checks,
        lines,
        can_see_costs: can,
    })
}

// ------------------------------------------------------- guardar lectura

async fn find_supplier_by_nit(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    nit: &str,
) -> Result<Option<Uuid>, sqlx::Error> {
    sqlx::query_scalar(
        "select id from suppliers
          where tenant_id = $1 and archived_at is null
            and regexp_replace(coalesce(tax_id, ''), '[^0-9]', '', 'g') = $2
          order by created_at
          limit 1",
    )
    .bind(tenant)
    .bind(nit)
    .fetch_optional(&mut **tx)
    .await
}

/// Guarda lo leído (del XML o de Claude): proveedor, cabecera, líneas con
/// su cruce y avisos. Deja el documento POR_REVISAR.
pub async fn apply_extraction(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    doc_id: Uuid,
    inv: ParsedInvoice,
    model: Option<&str>,
    raw: Option<&Value>,
) -> Result<(), ApiError> {
    let (branch, current_supplier): (Uuid, Option<Uuid>) = sqlx::query_as(
        "select branch_id, supplier_id from supplier_documents where id = $1 for update",
    )
    .bind(doc_id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(not_found)?;

    let supplier_id = match inv.supplier_nit.as_deref() {
        Some(nit) => find_supplier_by_nit(tx, tenant, nit).await?,
        None => current_supplier,
    };

    let mut warnings: Vec<String> = Vec::new();
    let mut duplicate_of: Option<Uuid> = None;
    let mut cufe = inv.cufe.clone();
    if let Some(c) = cufe.as_deref() {
        let other: Option<Uuid> = sqlx::query_scalar(
            "select id from supplier_documents where tenant_id = $1 and cufe = $2 and id <> $3",
        )
        .bind(tenant)
        .bind(c)
        .bind(doc_id)
        .fetch_optional(&mut **tx)
        .await?;
        if other.is_some() {
            duplicate_of = other;
            cufe = None;
            warnings.push("Esta factura ya se subió antes (mismo CUFE).".into());
        }
    }
    if duplicate_of.is_none()
        && let (Some(sid), Some(num)) = (supplier_id, inv.invoice_number.as_deref())
    {
        let other: Option<Uuid> = sqlx::query_scalar(
            "select id from supplier_documents
              where tenant_id = $1 and supplier_id = $2 and invoice_number = $3
                and purchase_id is not null and id <> $4
              limit 1",
        )
        .bind(tenant)
        .bind(sid)
        .bind(num)
        .bind(doc_id)
        .fetch_optional(&mut **tx)
        .await?;
        if other.is_some() {
            duplicate_of = other;
            warnings.push("Esta factura ya entró en una compra.".into());
        }
    }
    if validate::nit_valid(inv.supplier_nit.as_deref(), inv.supplier_dv.as_deref()) == Some(false) {
        warnings.push("El NIT no pasa el dígito de verificación.".into());
    }
    if validate::date_ok(inv.issue_date, today_co()) == Some(false) {
        warnings.push("La fecha de la factura es futura o tiene más de 120 días.".into());
    }
    if !inv.header_low_confidence.is_empty() {
        warnings.push(format!(
            "Revisá en la factura: {}.",
            inv.header_low_confidence.join(", ")
        ));
    }

    sqlx::query("delete from supplier_document_lines where document_id = $1")
        .bind(doc_id)
        .execute(&mut **tx)
        .await?;

    let hundred = Decimal::from(100);
    let mut sums = Vec::with_capacity(inv.lines.len());
    for (i, l) in inv.lines.iter().enumerate() {
        let m = matching::match_line(
            tx,
            tenant,
            supplier_id,
            l.code.as_deref(),
            l.barcode.as_deref(),
            &l.description,
            l.pack_hint,
        )
        .await?;
        let pack = m
            .pack_factor
            .filter(|p| *p > Decimal::ZERO)
            .unwrap_or(Decimal::ONE);
        let qty = l.qty.max(Decimal::ZERO).round_dp(4);
        let tax_rate = l
            .tax_rate
            .filter(|r| *r >= Decimal::ZERO && *r <= hundred)
            .map(|r| r.round_dp(2));
        let mut low = l.low_confidence.clone();
        let mut flag = |f: &str| {
            if !low.iter().any(|x| x == f) {
                low.push(f.to_string());
            }
        };
        if qty <= Decimal::ZERO {
            flag("qty");
        }
        if l.unit_price.is_none() {
            flag("unit_cost");
        }
        if !validate::line_ok(
            qty,
            l.unit_price,
            l.discount,
            tax_rate,
            l.icl_amount,
            l.line_total,
        ) {
            flag("line_total");
        }
        let suggestions = serde_json::to_value(&m.suggestions).map_err(anyhow::Error::from)?;
        sqlx::query(
            r#"
            insert into supplier_document_lines (
              tenant_id, branch_id, document_id, line_no, raw_code, raw_barcode, raw_description,
              qty, unit_raw, pack_factor, unit_cost, discount, tax_rate, icl_amount, line_total,
              product_id, match_method, match_score, suggestions, low_confidence
            ) values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20)
            "#,
        )
        .bind(tenant)
        .bind(branch)
        .bind(doc_id)
        .bind(i as i32 + 1)
        .bind(&l.code)
        .bind(&l.barcode)
        .bind(&l.description)
        .bind(qty)
        .bind(&l.unit)
        .bind(pack.round_dp(4))
        .bind(l.unit_price.map(|p| p.round_dp(4)))
        .bind(l.discount.round_dp(2))
        .bind(tax_rate)
        .bind(l.icl_amount.round_dp(2))
        .bind(l.line_total.map(|t| t.round_dp(2)))
        .bind(m.product_id)
        .bind(m.method)
        .bind(m.score)
        .bind(suggestions)
        .bind(&low)
        .execute(&mut **tx)
        .await?;
        sums.push((qty, l.unit_price, l.discount, tax_rate, l.icl_amount));
    }
    if validate::totals_match(validate::lines_sum(sums), inv.total) == Some(false) {
        warnings.push("La suma de las líneas no cuadra con el total de la factura.".into());
    }

    sqlx::query(
        r#"
        update supplier_documents
           set supplier_id = $2, cufe = $3, supplier_nit = $4, supplier_dv = $5,
               supplier_name_raw = $6, invoice_number = $7, issue_date = $8,
               subtotal = $9, tax_total = $10, total = $11, prices_include_tax = $12,
               extraction = $13, model = $14, warnings = $15, duplicate_of = $16,
               error = null, claimed_at = null,
               status_id = public.tipo_id('DOC_PROVEEDOR', 'POR_REVISAR'),
               updated_at = now()
         where id = $1
        "#,
    )
    .bind(doc_id)
    .bind(supplier_id)
    .bind(cufe)
    .bind(&inv.supplier_nit)
    .bind(&inv.supplier_dv)
    .bind(&inv.supplier_name)
    .bind(&inv.invoice_number)
    .bind(inv.issue_date)
    .bind(inv.subtotal.map(|v| v.round_dp(2)))
    .bind(inv.tax_total.map(|v| v.round_dp(2)))
    .bind(inv.total.map(|v| v.round_dp(2)))
    .bind(inv.prices_include_tax)
    .bind(raw)
    .bind(model)
    .bind(&warnings)
    .bind(duplicate_of)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Deja el documento FALLIDO con un mensaje para mostrar.
pub async fn mark_failed(tx: &mut Tx<'_>, doc_id: Uuid, msg: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "update supplier_documents
            set status_id = public.tipo_id('DOC_PROVEEDOR', 'FALLIDO'), error = $2,
                claimed_at = null, updated_at = now()
          where id = $1",
    )
    .bind(doc_id)
    .bind(msg)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Lee el XML guardado (o el recién subido) y guarda el resultado.
async fn process_xml(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    doc_id: Uuid,
    xml: &[u8],
) -> Result<(), ApiError> {
    match xml_dian::parse_invoice_xml(xml) {
        Ok(inv) => apply_extraction(tx, tenant, doc_id, inv.normalize(), None, None).await,
        Err(msg) => Ok(mark_failed(tx, doc_id, &msg).await?),
    }
}

/// Para el worker: archivos visibles en orden.
pub async fn files_for_reading(
    tx: &mut Tx<'_>,
    doc_id: Uuid,
) -> Result<Vec<(String, Vec<u8>)>, sqlx::Error> {
    sqlx::query_as(
        "select mime, data from supplier_document_files
          where document_id = $1 and page >= 1 and mime <> 'application/xml'
          order by page",
    )
    .bind(doc_id)
    .fetch_all(&mut **tx)
    .await
}

/// Códigos ya conocidos del proveedor del documento (si se sabe cuál es).
pub async fn known_codes(tx: &mut Tx<'_>, doc_id: Uuid) -> Result<Vec<KnownCode>, sqlx::Error> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "select sp.supplier_code, p.name
           from supplier_documents d
           join supplier_products sp on sp.supplier_id = d.supplier_id
           join products p on p.id = sp.product_id
          where d.id = $1 and sp.supplier_code is not null
          order by sp.times_confirmed desc
          limit 100",
    )
    .bind(doc_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(|(code, product_name)| KnownCode { code, product_name })
        .collect())
}

// ------------------------------------------------------------ endpoints

/// `POST /v1/purchases/documents`.
pub async fn upload(
    pool: &PgPool,
    claims: &Claims,
    req: UploadRequest,
) -> Result<SupplierDocumentSummary, ApiError> {
    let decoded = decode_files(&req.files)?;
    let sha = format!("{:x}", Sha256::digest(&decoded[0].data));

    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, req.branch_id).await?;
    scope.require_permission(PERMISSION)?;

    // Mismo id: el documento que ya existe.
    if let Some(existing) = summary_tx(&mut tx, &scope, req.id).await? {
        tx.commit().await?;
        return Ok(existing);
    }
    // Misma huella: el documento anterior (salvo que se haya descartado).
    if let Some(dup) = reuse_or_clear(&mut tx, &scope, "file_sha256", &sha).await? {
        tx.commit().await?;
        return Ok(dup);
    }

    let plan = plan(decoded)?;
    if plan.source != "XML" && !AiConfig::is_configured() {
        return Err(unprocessable(
            "ia_no_configurada",
            "La lectura de fotos y PDF no está disponible. Subí el XML de la factura.",
        ));
    }
    if let Some(xml) = plan.xml.as_deref()
        && let Ok(inv) = xml_dian::parse_invoice_xml(xml)
        && let Some(cufe) = inv.cufe.as_deref()
        && let Some(dup) = reuse_or_clear(&mut tx, &scope, "cufe", cufe).await?
    {
        tx.commit().await?;
        return Ok(dup);
    }

    sqlx::query(
        "insert into supplier_documents
           (id, tenant_id, branch_id, source, status_id, file_sha256, created_by, processing_since)
         values ($1, $2, $3, $4, public.tipo_id('DOC_PROVEEDOR', 'PROCESANDO'), $5, $6, now())",
    )
    .bind(req.id)
    .bind(scope.tenant)
    .bind(req.branch_id)
    .bind(plan.source)
    .bind(&sha)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    for (i, f) in plan.visual.iter().enumerate() {
        insert_file(
            &mut tx,
            &scope,
            req.id,
            req.branch_id,
            i as i32 + 1,
            &f.name,
            f.mime,
            &f.data,
        )
        .await?;
    }
    if let Some(xml) = plan.xml.as_deref() {
        insert_file(
            &mut tx,
            &scope,
            req.id,
            req.branch_id,
            0,
            "factura.xml",
            "application/xml",
            xml,
        )
        .await?;
        process_xml(&mut tx, scope.tenant, req.id, xml).await?;
    }

    let summary = summary_tx(&mut tx, &scope, req.id)
        .await?
        .ok_or_else(not_found)?;
    tx.commit().await?;
    Ok(summary)
}

#[allow(clippy::too_many_arguments)]
async fn insert_file(
    tx: &mut Tx<'_>,
    scope: &Scope,
    doc_id: Uuid,
    branch: Uuid,
    page: i32,
    name: &str,
    mime: &str,
    data: &[u8],
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "insert into supplier_document_files (document_id, tenant_id, branch_id, page, name, mime, data)
         values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(doc_id)
    .bind(scope.tenant)
    .bind(branch)
    .bind(page)
    .bind(name)
    .bind(mime)
    .bind(data)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Busca otro documento con la misma huella o CUFE. Si estaba descartado, lo
/// borra para dejar subirlo de nuevo; si no, lo devuelve con `duplicate_of`.
async fn reuse_or_clear(
    tx: &mut Tx<'_>,
    scope: &Scope,
    column: &str,
    value: &str,
) -> Result<Option<SupplierDocumentSummary>, ApiError> {
    let sql = match column {
        "file_sha256" => {
            "select d.id, tm.tima_codigo::text from supplier_documents d
               join tbl_tipos_maestra tm on tm.tima_id = d.status_id
              where d.tenant_id = $1 and d.file_sha256 = $2"
        }
        _ => {
            "select d.id, tm.tima_codigo::text from supplier_documents d
               join tbl_tipos_maestra tm on tm.tima_id = d.status_id
              where d.tenant_id = $1 and d.cufe = $2"
        }
    };
    let found: Option<(Uuid, String)> = sqlx::query_as(sql)
        .bind(scope.tenant)
        .bind(value)
        .fetch_optional(&mut **tx)
        .await?;
    match found {
        None => Ok(None),
        Some((id, status)) if status == "DESCARTADO" => {
            sqlx::query("delete from supplier_documents where id = $1")
                .bind(id)
                .execute(&mut **tx)
                .await?;
            Ok(None)
        }
        Some((id, _)) => {
            let mut s = summary_tx(tx, scope, id).await?.ok_or_else(not_found)?;
            s.duplicate_of = Some(id);
            Ok(Some(s))
        }
    }
}

/// `GET /v1/purchases/documents`: los 50 más recientes.
pub async fn list(
    pool: &PgPool,
    claims: &Claims,
    q: ListQuery,
) -> Result<Vec<SupplierDocumentSummary>, ApiError> {
    let (scope, mut tx) = match q.branch_id {
        Some(b) => tenancy::begin_in_branch(pool, claims, b).await?,
        None => tenancy::begin(pool, claims).await?,
    };
    scope.require_permission(PERMISSION)?;
    let status = q
        .status
        .map(|s| s.trim().to_uppercase())
        .filter(|s| !s.is_empty());
    let sql = format!(
        "{DOC_SELECT}
          where ($1::uuid is null or d.branch_id = $1)
            and ($2::text is null or {EFFECTIVE_STATUS} = $2)
          order by d.created_at desc
          limit 50"
    );
    let rows = sqlx::query_as::<_, DocRow>(&sql)
        .bind(q.branch_id)
        .bind(status)
        .fetch_all(&mut *tx)
        .await?;
    tx.commit().await?;
    let can = scope.has_permission("costs:read");
    Ok(rows.iter().map(|r| summary_of(r, can)).collect())
}

/// `GET /v1/purchases/documents/{id}`.
pub async fn get(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
) -> Result<SupplierDocumentDetail, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission(PERMISSION)?;
    let d = detail_tx(&mut tx, &scope, id).await?;
    tx.commit().await?;
    Ok(d)
}

/// `GET /v1/purchases/documents/{id}/files/{page}`.
pub async fn file(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
    page: i32,
) -> Result<(String, Vec<u8>), ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission(PERMISSION)?;
    if page < 1 {
        return Err(not_found());
    }
    let row: Option<(String, Vec<u8>)> = sqlx::query_as(
        "select mime, data from supplier_document_files where document_id = $1 and page = $2",
    )
    .bind(id)
    .bind(page)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    row.ok_or_else(not_found)
}

/// Estado del documento bloqueado para cambiarlo: (código, vencido, fuente).
async fn lock_status(tx: &mut Tx<'_>, id: Uuid) -> Result<(String, bool, String), ApiError> {
    sqlx::query_as(
        "select tm.tima_codigo::text,
                coalesce(tm.tima_codigo = 'PROCESANDO'
                  and coalesce(d.processing_since, d.created_at) < now() - interval '3 minutes', false),
                d.source
           from supplier_documents d
           join tbl_tipos_maestra tm on tm.tima_id = d.status_id
          where d.id = $1
            for update of d",
    )
    .bind(id)
    .fetch_optional(&mut **tx)
    .await?
    .ok_or_else(not_found)
}

fn invalid_state(status: &str) -> ApiError {
    coded(
        StatusCode::CONFLICT,
        "estado_invalido",
        format!("No se puede hacer esto con un documento en estado {status}."),
    )
}

/// `POST /v1/purchases/documents/{id}/retry`: solo desde FALLIDO.
pub async fn retry(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
) -> Result<SupplierDocumentDetail, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission(PERMISSION)?;
    let (status, stale, source) = lock_status(&mut tx, id).await?;
    if !(status == "FALLIDO" || stale) {
        return Err(invalid_state(&status));
    }
    if source == "XML" {
        let xml: Option<Vec<u8>> = sqlx::query_scalar(
            "select data from supplier_document_files where document_id = $1 and page = 0",
        )
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?;
        match xml {
            Some(xml) => process_xml(&mut tx, scope.tenant, id, &xml).await?,
            None => mark_failed(&mut tx, id, xml_dian::NOT_INVOICE).await?,
        }
    } else {
        if !AiConfig::is_configured() {
            return Err(unprocessable(
                "ia_no_configurada",
                "La lectura de fotos y PDF no está disponible.",
            ));
        }
        sqlx::query(
            "update supplier_documents
                set status_id = public.tipo_id('DOC_PROVEEDOR', 'PROCESANDO'),
                    processing_since = now(), claimed_at = null, error = null, updated_at = now()
              where id = $1",
        )
        .bind(id)
        .execute(&mut *tx)
        .await?;
    }
    let d = detail_tx(&mut tx, &scope, id).await?;
    tx.commit().await?;
    Ok(d)
}

/// `POST /v1/purchases/documents/{id}/discard`: desde POR_REVISAR o FALLIDO.
pub async fn discard(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
) -> Result<SupplierDocumentDetail, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission(PERMISSION)?;
    let (status, stale, _) = lock_status(&mut tx, id).await?;
    if !(status == "POR_REVISAR" || status == "FALLIDO" || stale) {
        return Err(invalid_state(&status));
    }
    sqlx::query(
        "update supplier_documents
            set status_id = public.tipo_id('DOC_PROVEEDOR', 'DESCARTADO'), claimed_at = null,
                updated_at = now()
          where id = $1",
    )
    .bind(id)
    .execute(&mut *tx)
    .await?;
    let d = detail_tx(&mut tx, &scope, id).await?;
    tx.commit().await?;
    Ok(d)
}

#[derive(sqlx::FromRow)]
struct StoredLine {
    id: Uuid,
    raw_code: Option<String>,
    raw_description: String,
    qty: Decimal,
    unit_cost: Option<Decimal>,
    discount: Decimal,
    icl_amount: Decimal,
    tax_rate: Option<Decimal>,
}

fn tax_code_for(rate: Option<Decimal>) -> &'static str {
    match rate.map(|r| r.normalize().to_string()).as_deref() {
        Some("19") => "IVA19",
        Some("5") => "IVA5",
        Some("8") => "INC8",
        _ => "EXENTO",
    }
}

/// `POST /v1/purchases/documents/{id}/confirm`: en una sola transacción crea
/// el proveedor y los productos nuevos (con sus permisos normales), crea,
/// aprueba y recibe la compra, guarda la memoria del proveedor y deja el
/// documento CONFIRMADO.
pub async fn confirm(
    pool: &PgPool,
    claims: &Claims,
    id: Uuid,
    req: ConfirmRequest,
) -> Result<ConfirmResponse, ApiError> {
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require_permission(PERMISSION)?;

    let doc: Option<(String, Uuid, Option<String>, Option<NaiveDate>)> = sqlx::query_as(
        "select tm.tima_codigo::text, d.branch_id, d.invoice_number, d.issue_date
           from supplier_documents d
           join tbl_tipos_maestra tm on tm.tima_id = d.status_id
          where d.id = $1
            for update of d",
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await?;
    let (status, branch, invoice_number, issue_date) = doc.ok_or_else(not_found)?;
    if status == "CONFIRMADO" {
        return Err(coded(
            StatusCode::CONFLICT,
            "documento_ya_confirmado",
            "Esta factura ya se confirmó.",
        ));
    }
    if status != "POR_REVISAR" {
        return Err(invalid_state(&status));
    }
    tenancy::ensure_branch_tx(&mut tx, &scope, branch).await?;

    if req.lines.is_empty() {
        return Err(error::validation("Confirmá al menos una línea."));
    }
    for l in &req.lines {
        if l.product_id.is_none() && l.new_product.is_none() {
            return Err(unprocessable(
                "linea_sin_producto",
                "Cada línea necesita un producto o uno nuevo.",
            ));
        }
        if l.qty <= Decimal::ZERO || l.pack_factor <= Decimal::ZERO {
            return Err(error::validation(
                "La cantidad y las unidades por presentación deben ser mayores que cero.",
            ));
        }
    }

    let stored: Vec<StoredLine> = sqlx::query_as(
        "select id, raw_code, raw_description, qty, unit_cost, discount, icl_amount, tax_rate
           from supplier_document_lines where document_id = $1",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    let mut stored_for: Vec<Option<&StoredLine>> = Vec::with_capacity(req.lines.len());
    for l in &req.lines {
        match l.line_id {
            Some(lid) => stored_for.push(Some(
                stored
                    .iter()
                    .find(|s| s.id == lid)
                    .ok_or_else(|| error::validation("Una línea no es de esta factura."))?,
            )),
            None => stored_for.push(None),
        }
    }

    // 1. Proveedor.
    let supplier_id = match &req.supplier {
        ConfirmSupplier::Existing { supplier_id } => {
            let exists: bool = sqlx::query_scalar(
                "select exists(select 1 from suppliers where tenant_id = $1 and id = $2)",
            )
            .bind(scope.tenant)
            .bind(supplier_id)
            .fetch_one(&mut *tx)
            .await?;
            if !exists {
                return Err(not_found());
            }
            *supplier_id
        }
        ConfirmSupplier::New { new } => {
            procurement::create_supplier_tx(
                &mut tx,
                &scope,
                procurement::CreateSupplierRequest {
                    name: new.name.clone(),
                    tax_id: new.nit.clone(),
                    person_type: Some(new.person_type.clone()),
                    ..Default::default()
                },
            )
            .await?
            .id
        }
    };

    // 2. Factura repetida del mismo proveedor.
    if let Some(num) = invoice_number.as_deref() {
        let dup: bool = sqlx::query_scalar(
            "select exists(
               select 1 from supplier_documents
                where tenant_id = $1 and supplier_id = $2 and invoice_number = $3
                  and purchase_id is not null and id <> $4)
             or exists(
               select 1 from purchase_receipts pr
                 join tbl_tipos_maestra tm on tm.tima_id = pr.status_id
                where pr.tenant_id = $1 and pr.supplier_id = $2 and pr.document_number = $3
                  and tm.tima_codigo <> 'ANULADA' and pr.id <> $5)",
        )
        .bind(scope.tenant)
        .bind(supplier_id)
        .bind(num)
        .bind(id)
        .bind(req.id)
        .fetch_one(&mut *tx)
        .await?;
        if dup {
            return Err(coded(
                StatusCode::CONFLICT,
                "factura_duplicada",
                format!("Ya hay una compra de este proveedor con la factura {num}."),
            ));
        }
    }

    // 3. Productos nuevos.
    let mut product_ids: Vec<Uuid> = Vec::with_capacity(req.lines.len());
    let mut is_new: Vec<bool> = Vec::with_capacity(req.lines.len());
    for (l, s) in req.lines.iter().zip(&stored_for) {
        match (l.product_id, &l.new_product) {
            (Some(pid), _) => {
                product_ids.push(pid);
                is_new.push(false);
            }
            (None, Some(np)) => {
                scope.require_permission("inventory:adjust")?;
                let pid = products::create_product_tx(
                    &mut tx,
                    &scope,
                    products::ProductInput {
                        name: np.name.clone(),
                        sku: None,
                        barcode: np.barcode.clone(),
                        kind: "FISICO".into(),
                        usage: "VENTA".into(),
                        unit_measure_code: "UND".into(),
                        purchase_uom_code: None,
                        purchase_factor: Decimal::ONE,
                        tax_code: tax_code_for(s.and_then(|s| s.tax_rate)).into(),
                        cost_price: None,
                        base_price: np.sale_price,
                        reorder_qty: None,
                        max_qty: None,
                        track_lots: false,
                        allow_price_override: true,
                        has_variants: false,
                        description: None,
                        alcohol_degrees: None,
                        volume_ml: None,
                    },
                )
                .await?;
                product_ids.push(pid);
                is_new.push(true);
            }
            (None, None) => unreachable!("validado arriba"),
        }
    }

    // 4. Ítems de la compra. La compra cuenta en la unidad de compra del
    //    producto (`purchase_factor`); se convierte para que entren
    //    `qty × pack_factor` unidades a `costo / pack_factor` cada una.
    let factors: Vec<(Uuid, Decimal)> =
        sqlx::query_as("select id, purchase_factor from products where id = any($1)")
            .bind(&product_ids)
            .fetch_all(&mut *tx)
            .await?;
    let can_see_costs = scope.has_permission("costs:read");
    let mut items = Vec::with_capacity(req.lines.len());
    let mut pack_costs = Vec::with_capacity(req.lines.len());
    let mut units_received = Decimal::ZERO;
    for ((l, s), pid) in req.lines.iter().zip(&stored_for).zip(&product_ids) {
        let read_cost = s.and_then(|s| s.unit_cost).unwrap_or(Decimal::ZERO);
        let pack_cost = match (can_see_costs, l.unit_cost) {
            (true, Some(c)) if c >= Decimal::ZERO => c,
            _ => read_cost,
        };
        pack_costs.push(pack_cost);
        // Descuento e ICL por presentación, según lo leído.
        let (disc_per, icl_per) = s
            .filter(|s| s.qty > Decimal::ZERO)
            .map(|s| (s.discount / s.qty, s.icl_amount / s.qty))
            .unwrap_or((Decimal::ZERO, Decimal::ZERO));
        let effective = (pack_cost - disc_per + icl_per).max(Decimal::ZERO);
        let pf = factors
            .iter()
            .find(|(p, _)| p == pid)
            .map(|(_, f)| *f)
            .filter(|f| *f > Decimal::ZERO)
            .unwrap_or(Decimal::ONE);
        let units = l.qty * l.pack_factor;
        units_received += units;
        items.push(procurement::PurchaseItemRequest {
            product_id: *pid,
            qty: (units / pf).round_dp(4),
            unit_cost: (effective * pf / l.pack_factor).round_dp(4),
            new_sale_price: None,
        });
    }

    // 5. Compra creada, aprobada y recibida. Recibir una factura ya emitida
    //    es recibir, no pedir: no se exige purchases:create ni :approve.
    let mut elevated = scope.clone();
    elevated.permissions.insert("purchases:create".into());
    elevated.permissions.insert("purchases:approve".into());
    procurement::create_purchase_tx(
        &mut tx,
        &elevated,
        procurement::CreatePurchaseRequest {
            id: req.id,
            branch_id: branch,
            supplier_id,
            location_id: req.location_id,
            document_number: invoice_number.clone(),
            supplier_invoice_date: issue_date,
            notes: Some("Entrada con factura capturada".into()),
            items: items.clone(),
            ..Default::default()
        },
    )
    .await?;
    procurement::approve_purchase_tx(&mut tx, &elevated, req.id).await?;

    let purchase_items: Vec<(Uuid, Uuid, Decimal)> = sqlx::query_as(
        "select id, product_id, qty from purchase_receipt_items where purchase_receipt_id = $1",
    )
    .bind(req.id)
    .fetch_all(&mut *tx)
    .await?;
    let mut used: HashSet<Uuid> = HashSet::new();
    let mut receive_items = Vec::with_capacity(items.len());
    for (it, l) in items.iter().zip(&req.lines) {
        let pick = purchase_items
            .iter()
            .find(|(iid, p, q)| !used.contains(iid) && *p == it.product_id && *q == it.qty)
            .or_else(|| {
                purchase_items
                    .iter()
                    .find(|(iid, p, _)| !used.contains(iid) && *p == it.product_id)
            })
            .ok_or_else(|| anyhow::anyhow!("ítem de compra sin pareja"))?;
        used.insert(pick.0);
        receive_items.push(procurement::ReceiveItemInput {
            purchase_item_id: pick.0,
            qty: pick.2,
            lot_code: l.lot_code.clone(),
            expires_at: l.expires_at,
        });
    }
    procurement::receive_purchase_tx(
        &mut tx,
        &scope,
        req.id,
        procurement::ReceivePurchaseRequest {
            id: Uuid::new_v4(),
            items: receive_items,
        },
    )
    .await?;

    // 6. Memoria del proveedor: código y descripción → producto, factor.
    let mut remembered: HashSet<Uuid> = HashSet::new();
    for ((l, s), pid) in req.lines.iter().zip(&stored_for).zip(&product_ids) {
        let Some(s) = s else { continue };
        let code = s
            .raw_code
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let norm =
            Some(matching::normalize_description(&s.raw_description)).filter(|n| !n.is_empty());
        if let Some(c) = code {
            sqlx::query(
                "update supplier_products set supplier_code = null
                  where supplier_id = $1 and supplier_code = $2 and product_id <> $3",
            )
            .bind(supplier_id)
            .bind(c)
            .bind(pid)
            .execute(&mut *tx)
            .await?;
        }
        if let Some(n) = norm.as_deref() {
            sqlx::query(
                "update supplier_products set description_norm = null
                  where supplier_id = $1 and description_norm = $2 and product_id <> $3",
            )
            .bind(supplier_id)
            .bind(n)
            .bind(pid)
            .execute(&mut *tx)
            .await?;
        }
        let first_time = remembered.insert(*pid);
        sqlx::query(
            r#"
            insert into supplier_products
              (tenant_id, supplier_id, product_id, supplier_code, description_norm, pack_factor, times_confirmed)
            values ($1, $2, $3, $4, $5, $6, 1)
            on conflict (supplier_id, product_id) do update
              set supplier_code = coalesce(excluded.supplier_code, supplier_products.supplier_code),
                  description_norm = coalesce(excluded.description_norm, supplier_products.description_norm),
                  pack_factor = excluded.pack_factor,
                  times_confirmed = supplier_products.times_confirmed + case when $7 then 1 else 0 end
            "#,
        )
        .bind(scope.tenant)
        .bind(supplier_id)
        .bind(pid)
        .bind(code)
        .bind(norm)
        .bind(l.pack_factor.round_dp(4))
        .bind(first_time)
        .execute(&mut *tx)
        .await?;
    }

    // 7. Líneas finales y documento CONFIRMADO.
    for (i, l) in req.lines.iter().enumerate() {
        let new_product = is_new[i];
        let cost_to_store = if can_see_costs { l.unit_cost } else { None };
        match l.line_id {
            Some(lid) => {
                sqlx::query(
                    "update supplier_document_lines
                        set match_method = case when $6 then 'NUEVO'
                                                when product_id is distinct from $2 then 'MANUAL'
                                                else match_method end,
                            product_id = $2, qty = $3, pack_factor = $4,
                            unit_cost = coalesce($5, unit_cost)
                      where id = $1",
                )
                .bind(lid)
                .bind(product_ids[i])
                .bind(l.qty.round_dp(4))
                .bind(l.pack_factor.round_dp(4))
                .bind(cost_to_store.map(|c| c.round_dp(4)))
                .bind(new_product)
                .execute(&mut *tx)
                .await?;
            }
            None => {
                sqlx::query(
                    "insert into supplier_document_lines
                       (tenant_id, branch_id, document_id, line_no, raw_description, qty,
                        pack_factor, unit_cost, product_id, match_method)
                     select $1, $2, $3,
                            coalesce((select max(line_no) from supplier_document_lines where document_id = $3), 0) + 1,
                            p.name, $4, $5, $6, p.id, case when $7 then 'NUEVO' else 'MANUAL' end
                       from products p where p.id = $8",
                )
                .bind(scope.tenant)
                .bind(branch)
                .bind(id)
                .bind(l.qty.round_dp(4))
                .bind(l.pack_factor.round_dp(4))
                .bind(pack_costs[i].round_dp(4))
                .bind(new_product)
                .bind(product_ids[i])
                .execute(&mut *tx)
                .await?;
            }
        }
    }
    sqlx::query(
        "update supplier_documents
            set status_id = public.tipo_id('DOC_PROVEEDOR', 'CONFIRMADO'),
                purchase_id = $2, supplier_id = $3, confirmed_by = $4, confirmed_at = now(),
                updated_at = now()
          where id = $1",
    )
    .bind(id)
    .bind(req.id)
    .bind(supplier_id)
    .bind(scope.user)
    .execute(&mut *tx)
    .await?;

    let document = detail_tx(&mut tx, &scope, id).await?;
    tx.commit().await?;
    let distinct: HashSet<&Uuid> = product_ids.iter().collect();
    Ok(ConfirmResponse {
        purchase_id: req.id,
        products_count: distinct.len() as i64,
        units_received: units_received.normalize(),
        document,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(mime: &str, data: &[u8]) -> UploadFile {
        UploadFile {
            name: "f".into(),
            mime: mime.into(),
            data_base64: base64::engine::general_purpose::STANDARD.encode(data),
        }
    }

    #[test]
    fn valida_tipos_y_contenido() {
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 1, 2];
        assert_eq!(
            decode_files(&[up("image/jpeg", &jpg)]).unwrap()[0].mime,
            "image/jpeg"
        );
        // el navegador dice webp pero es jpeg: se guarda como lo que es
        assert_eq!(
            decode_files(&[up("image/webp", &jpg)]).unwrap()[0].mime,
            "image/jpeg"
        );
        assert_eq!(
            decode_files(&[up("text/xml", b"\xEF\xBB\xBF  <Invoice/>")]).unwrap()[0].mime,
            "application/xml"
        );
        assert_eq!(
            decode_files(&[up("application/pdf", b"%PDF-1.7 ...")]).unwrap()[0].mime,
            "application/pdf"
        );
        let err = |r: Result<Vec<DecodedFile>, ApiError>| match r {
            Err(ApiError::Domain(DomainError::Coded { code, .. })) => code,
            _ => "ok",
        };
        assert_eq!(
            err(decode_files(&[up("image/gif", b"GIF89a")])),
            "archivo_no_soportado"
        );
        assert_eq!(
            err(decode_files(&[up("application/pdf", &jpg)])),
            "archivo_no_soportado"
        );
        assert_eq!(err(decode_files(&[])), "archivo_no_soportado");
        let big = vec![0xFFu8; MAX_FILE_BYTES + 1];
        assert_eq!(
            err(decode_files(&[up("image/jpeg", &big)])),
            "archivo_muy_grande"
        );
        let seven: Vec<UploadFile> = (0..7).map(|_| up("image/jpeg", &jpg)).collect();
        assert_eq!(err(decode_files(&seven)), "archivo_no_soportado");
    }

    #[test]
    fn el_plan_elige_la_fuente() {
        let f = |mime: &'static str, data: &[u8]| DecodedFile {
            name: "x".into(),
            mime,
            data: data.to_vec(),
        };
        let p = plan(vec![f("image/jpeg", b"a"), f("image/png", b"b")]).unwrap();
        assert_eq!((p.source, p.visual.len()), ("FOTO", 2));
        let p = plan(vec![f("application/pdf", b"%PDF-")]).unwrap();
        assert_eq!(p.source, "PDF");
        let p = plan(vec![
            f("application/xml", b"<x/>"),
            f("application/pdf", b"%PDF-"),
        ])
        .unwrap();
        assert_eq!((p.source, p.visual.len()), ("XML", 1));
    }

    #[test]
    fn codigo_de_impuesto_desde_la_tarifa() {
        assert_eq!(tax_code_for(Some(Decimal::new(1900, 2))), "IVA19");
        assert_eq!(tax_code_for(Some(Decimal::new(5, 0))), "IVA5");
        assert_eq!(tax_code_for(Some(Decimal::ZERO)), "EXENTO");
        assert_eq!(tax_code_for(None), "EXENTO");
    }
}
