#![allow(clippy::collapsible_if, clippy::needless_range_loop)]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read};

use axum::http::StatusCode;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::{self, ApiError};
use crate::tenancy::{self, Action, Scope};

type Tx<'a> = sqlx::Transaction<'a, sqlx::Postgres>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRowData {
    pub sku: Option<String>,
    pub codigo_barras: Option<String>,
    pub nombre: String,
    pub categoria: Option<String>,
    pub unidad: String,
    pub impuesto: String,
    pub costo: Option<Decimal>,
    pub precio: Option<Decimal>,
    pub cantidad_inicial: Option<Decimal>,
    pub sku_padre: Option<String>,
    pub atributos: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportRowResult {
    pub line: usize,
    pub status: String, // "OK" | "ADVERTENCIA" | "ERROR"
    pub action: String, // "CREAR" | "ACTUALIZAR"
    pub messages: Vec<String>,
    pub data: ImportRowData,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ImportSummary {
    pub ok: usize,
    pub warnings: usize,
    pub errors: usize,
    pub create: usize,
    pub update: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ColumnMapping {
    pub nombre: Option<usize>,
    pub sku: Option<usize>,
    pub codigo_barras: Option<usize>,
    pub categoria: Option<usize>,
    pub unidad: Option<usize>,
    pub impuesto: Option<usize>,
    pub costo: Option<usize>,
    pub precio: Option<usize>,
    pub cantidad_inicial: Option<usize>,
    pub sku_padre: Option<usize>,
    pub atributos: Option<usize>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ImportOptions {
    pub mapping: Option<ColumnMapping>,
    pub default_tax: Option<String>,
    pub default_uom: Option<String>,
    pub header_row: Option<usize>,
    /// "FIXED" (usa default_tax) o "AUTO_CO" (sugiere EXENTO / IVA5 / IVA19 según producto).
    pub tax_mode: Option<String>,
    /// Mapa opcional { "aseo del hogar": "IVA19", ... } para fijar IVA por categoría en 1 clic.
    #[serde(default)]
    pub category_taxes: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InspectResponse {
    pub headers: Vec<String>,
    pub header_row: usize,
    pub total_rows: usize,
    pub sample_rows: Vec<Vec<String>>,
    pub suggested_mapping: ColumnMapping,
    pub available_uoms: Vec<String>,
    pub detected_categories: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalyzeResponse {
    pub session_id: Uuid,
    pub summary: ImportSummary,
    pub rows: Vec<ImportRowResult>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommitRequest {
    pub session_id: Uuid,
    pub offset: usize,
    pub limit: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommitResponse {
    pub committed_rows: usize,
    pub done: bool,
}

/// Parsea un archivo CSV en filas considerando delimitador ';' o ',' y comillas dobles.
pub fn parse_csv_records(content: &str) -> Result<Vec<Vec<String>>, ApiError> {
    let clean = content.strip_prefix('\u{feff}').unwrap_or(content);
    let mut lines = clean.lines().filter(|l| !l.trim().is_empty());
    let first_line = match lines.next() {
        Some(l) => l,
        None => {
            return Err(error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "CSV_EMPTY",
                "El archivo CSV está vacío",
                None,
            ));
        }
    };

    let comma_count = first_line.matches(',').count();
    let semi_count = first_line.matches(';').count();
    let delimiter = if semi_count > comma_count { ';' } else { ',' };

    let mut records = Vec::new();
    let mut current_field = String::new();
    let mut current_record = Vec::new();
    let mut in_quotes = false;
    let mut chars = clean.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    // Doble comilla escapada
                    chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
            }
            c if c == delimiter && !in_quotes => {
                current_record.push(current_field.trim().to_string());
                current_field.clear();
            }
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                if !in_quotes {
                    current_record.push(current_field.trim().to_string());
                    current_field.clear();
                    if !current_record.iter().all(|f| f.is_empty()) {
                        records.push(std::mem::take(&mut current_record));
                    }
                } else {
                    current_field.push('\n');
                }
            }
            '\n' => {
                if !in_quotes {
                    current_record.push(current_field.trim().to_string());
                    current_field.clear();
                    if !current_record.iter().all(|f| f.is_empty()) {
                        records.push(std::mem::take(&mut current_record));
                    }
                } else {
                    current_field.push('\n');
                }
            }
            other => {
                current_field.push(other);
            }
        }
    }

    if !current_field.is_empty() || !current_record.is_empty() {
        current_record.push(current_field.trim().to_string());
        if !current_record.iter().all(|f| f.is_empty()) {
            records.push(current_record);
        }
    }

    Ok(records)
}

/// Extrae partes de un payload multipart/form-data.
pub fn parse_multipart_body(
    body: &[u8],
    boundary: &str,
) -> HashMap<String, (Option<String>, Vec<u8>)> {
    let mut parts = HashMap::new();
    let delimiter = format!("--{boundary}");
    let delimiter_bytes = delimiter.as_bytes();

    let mut start = 0;
    while let Some(pos) = find_subsequence(&body[start..], delimiter_bytes) {
        let part_start = start + pos + delimiter_bytes.len();
        if part_start >= body.len() || &body[part_start..part_start.min(body.len())] == b"--" {
            break;
        }

        // Buscar fin de cabeceras (\r\n\r\n)
        let header_end_marker = b"\r\n\r\n";
        if let Some(h_end) = find_subsequence(&body[part_start..], header_end_marker) {
            let headers_bytes = &body[part_start..part_start + h_end];
            let content_start = part_start + h_end + header_end_marker.len();

            // Buscar siguiente delimitador
            let content_end =
                if let Some(next_del) = find_subsequence(&body[content_start..], delimiter_bytes) {
                    // Quitar el \r\n anterior al delimitador si existe
                    let mut end = content_start + next_del;
                    if end >= 2 && &body[end - 2..end] == b"\r\n" {
                        end -= 2;
                    }
                    end
                } else {
                    body.len()
                };

            let headers_str = String::from_utf8_lossy(headers_bytes);
            let mut name = None;
            let mut filename = None;

            for line in headers_str.lines() {
                if line.to_lowercase().starts_with("content-disposition:") {
                    for param in line.split(';') {
                        let param = param.trim();
                        if let Some(stripped) = param.strip_prefix("name=") {
                            name = Some(stripped.trim_matches('"').to_string());
                        } else if let Some(stripped) = param.strip_prefix("filename=") {
                            filename = Some(stripped.trim_matches('"').to_string());
                        }
                    }
                }
            }

            if let Some(n) = name {
                let data = body[content_start..content_end].to_vec();
                parts.insert(n, (filename, data));
            }

            start = content_end;
        } else {
            break;
        }
    }

    parts
}

fn find_subsequence(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn detect_columns(headers: &[String]) -> ColumnMapping {
    let col_any = |aliases: &[&str]| -> Option<usize> {
        aliases
            .iter()
            .find_map(|a| headers.iter().position(|h| h == a))
    };

    ColumnMapping {
        nombre: col_any(&[
            "nombre",
            "nombre_producto",
            "nombre_del_producto",
            "producto",
            "descripcion",
            "item",
            "articulo",
            "name",
        ]),
        sku: col_any(&["sku", "codigo", "codigo_sku", "referencia", "ref", "cod"]),
        codigo_barras: col_any(&[
            "codigo_barras",
            "codigo_de_barras",
            "cod_barras",
            "barras",
            "ean",
            "ean13",
            "barcode",
        ]),
        categoria: col_any(&[
            "categoria",
            "linea",
            "grupo",
            "departamento",
            "familia",
            "category",
        ]),
        unidad: col_any(&[
            "unidad",
            "unidad_medida",
            "unidad_de_medida",
            "uom",
            "medida",
            "presentacion",
            "unit",
        ]),
        impuesto: col_any(&["impuesto", "iva", "tributo", "tipo_impuesto", "tax"]),
        costo: col_any(&[
            "costo",
            "costo_unitario",
            "costo_cop",
            "precio_costo",
            "precio_de_costo",
            "precio_compra",
            "precio_de_compra",
            "precio_compra_cop",
            "precio_de_compra_cop",
            "valor_costo",
            "valor_compra",
            "cost",
        ]),
        precio: col_any(&[
            "precio",
            "precio_cop",
            "precio_unitario",
            "precio_venta",
            "precio_de_venta",
            "precio_venta_cop",
            "precio_de_venta_cop",
            "precio_publico",
            "pvp",
            "valor",
            "valor_venta",
            "price",
        ]),
        cantidad_inicial: col_any(&[
            "cantidad_inicial",
            "stock_inicial",
            "stock",
            "cantidad",
            "inventario",
            "inventario_inicial",
            "existencias",
            "existencia",
            "qty",
        ]),
        sku_padre: col_any(&["sku_padre", "padre", "producto_padre", "parent_sku"]),
        atributos: col_any(&["atributos", "variante", "variantes", "attributes"]),
    }
}

fn parse_import_records(csv_bytes: &[u8]) -> Result<Vec<Vec<String>>, ApiError> {
    if csv_bytes.len() > 2 * 1024 * 1024 {
        return Err(error::coded(
            StatusCode::PAYLOAD_TOO_LARGE,
            "FILE_TOO_LARGE",
            "El archivo excede el límite máximo de 2 MB",
            None,
        ));
    }

    let records = if csv_bytes.starts_with(b"PK\x03\x04") {
        parse_xlsx_records(csv_bytes)?
    } else {
        let csv_text = String::from_utf8(csv_bytes.to_vec()).map_err(|_| {
            error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "CSV_INVALID_UTF8",
                "El archivo no tiene una codificación UTF-8 válida (si es Excel, guardalo como .xlsx o CSV UTF-8)",
                None,
            )
        })?;
        parse_csv_records(&csv_text)?
    };
    if records.len() < 2 {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_NO_DATA",
            "El archivo debe tener al menos una fila de datos además de los encabezados",
            None,
        ));
    }
    if records.len() > 5001 {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_TOO_MANY_ROWS",
            "El archivo excede el límite de 5.000 filas",
            None,
        ));
    }
    Ok(records)
}

/// Inspecciona encabezados, filas de ejemplo y mapeo sugerido antes de validar.
pub async fn inspect_file(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
    csv_bytes: &[u8],
) -> Result<InspectResponse, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require(Action::ManageInventory)?;

    let records = parse_import_records(csv_bytes)?;

    let (header_row_idx, norm_headers) = records
        .iter()
        .take(5)
        .enumerate()
        .find_map(|(i, row)| {
            let norm: Vec<String> = row.iter().map(|h| normalize_header(h)).collect();
            if detect_columns(&norm).nombre.is_some() {
                Some((i, norm))
            } else {
                None
            }
        })
        .unwrap_or_else(|| {
            let norm: Vec<String> = records[0].iter().map(|h| normalize_header(h)).collect();
            (0, norm)
        });

    let suggested_mapping = detect_columns(&norm_headers);
    let headers: Vec<String> = records[header_row_idx]
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let trimmed = h.trim();
            if trimmed.is_empty() {
                format!("Columna {}", i + 1)
            } else {
                trimmed.to_string()
            }
        })
        .collect();

    let data_rows = &records[header_row_idx + 1..];
    let sample_rows: Vec<Vec<String>> = data_rows
        .iter()
        .take(3)
        .map(|row| {
            let mut padded = row.clone();
            if padded.len() < headers.len() {
                padded.resize(headers.len(), String::new());
            }
            padded
        })
        .collect();

    let mut available_uoms: Vec<String> = sqlx::query_scalar(
        "select tima_codigo from tbl_tipos_maestra
          where padre_id = (select tima_id from tbl_tipos_maestra where padre_id is null and tima_codigo = 'UOM')
          order by tima_codigo asc",
    )
    .fetch_all(&mut *tx)
    .await?;
    if available_uoms.is_empty() {
        available_uoms.push("UND".to_string());
    }

    let mut detected_cats = std::collections::BTreeSet::new();
    if let Some(cat_idx) = suggested_mapping.categoria {
        for row in data_rows {
            if let Some(val) = row.get(cat_idx) {
                let t = val.trim();
                if !t.is_empty() {
                    detected_cats.insert(t.to_string());
                }
            }
        }
    }

    tx.commit().await?;

    Ok(InspectResponse {
        headers,
        header_row: header_row_idx,
        total_rows: data_rows.len(),
        sample_rows,
        suggested_mapping,
        available_uoms,
        detected_categories: detected_cats.into_iter().collect(),
    })
}

/// Analiza un archivo CSV y genera la sesión de importación.
pub async fn analyze_csv(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
    csv_bytes: &[u8],
) -> Result<AnalyzeResponse, ApiError> {
    analyze_csv_with_options(pool, claims, branch_id, csv_bytes, ImportOptions::default()).await
}

/// Analiza y valida un CSV/Excel con mapeo de columnas y valores por defecto opcionales.
pub async fn analyze_csv_with_options(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Uuid,
    csv_bytes: &[u8],
    opts: ImportOptions,
) -> Result<AnalyzeResponse, ApiError> {
    let (scope, mut tx) = tenancy::begin_in_branch(pool, claims, branch_id).await?;
    scope.require(Action::ManageInventory)?;

    let records = parse_import_records(csv_bytes)?;

    let (header_row_idx, mapping) = if let Some(custom) = opts.mapping {
        let h_idx = opts.header_row.unwrap_or(0).min(records.len() - 1);
        (h_idx, custom)
    } else {
        let found = records.iter().take(5).enumerate().find_map(|(i, row)| {
            let norm: Vec<String> = row.iter().map(|h| normalize_header(h)).collect();
            let m = detect_columns(&norm);
            if m.nombre.is_some() {
                Some((i, m))
            } else {
                None
            }
        });
        match found {
            Some(pair) => pair,
            None => {
                let first: Vec<String> = records[0]
                    .iter()
                    .map(|s| s.trim())
                    .filter(|s| !s.is_empty())
                    .take(8)
                    .map(|s| format!("'{s}'"))
                    .collect();
                let detail = if first.is_empty() {
                    String::new()
                } else {
                    format!(" (en fila 1 se encontró: {})", first.join(", "))
                };
                return Err(error::coded(
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "CSV_MISSING_HEADER",
                    format!("Falta el encabezado obligatorio 'nombre'{detail}"),
                    None,
                ));
            }
        }
    };

    let idx_name = mapping.nombre.ok_or_else(|| {
        error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_MISSING_HEADER",
            "Debés seleccionar cuál columna corresponde al nombre del producto",
            None,
        )
    })?;

    let data_rows = &records[header_row_idx + 1..];
    if data_rows.is_empty() {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_NO_DATA",
            "El archivo debe tener al menos una fila de datos además de los encabezados",
            None,
        ));
    }

    let idx_sku = mapping.sku;
    let idx_barcode = mapping.codigo_barras;
    let idx_cat = mapping.categoria;
    let idx_uom = mapping.unidad;
    let idx_tax = mapping.impuesto;
    let idx_cost = mapping.costo;
    let idx_price = mapping.precio;
    let idx_init_qty = mapping.cantidad_inicial;
    let idx_parent_sku = mapping.sku_padre;
    let idx_attrs = mapping.atributos;

    let fallback_tax = opts
        .default_tax
        .as_deref()
        .map(normalize_tax_code)
        .filter(|t| matches!(t.as_str(), "IVA19" | "IVA5" | "INC8" | "EXENTO"))
        .unwrap_or_else(|| "EXENTO".to_string());
    let auto_tax_co = opts
        .tax_mode
        .as_deref()
        .map(|m| m.eq_ignore_ascii_case("AUTO_CO"))
        .unwrap_or(false);
    let category_taxes: HashMap<String, String> = opts
        .category_taxes
        .into_iter()
        .filter_map(|(k, v)| {
            let key = k.trim().to_lowercase();
            let code = normalize_tax_code(&v);
            if !key.is_empty() && matches!(code.as_str(), "IVA19" | "IVA5" | "INC8" | "EXENTO") {
                Some((key, code))
            } else {
                None
            }
        })
        .collect();
    let fallback_uom = opts
        .default_uom
        .as_deref()
        .map(|u| u.trim().to_uppercase())
        .filter(|u| !u.is_empty());

    // Consultar unidades UOM válidas en tbl_tipos_maestra
    let valid_uoms: HashSet<String> = sqlx::query_scalar(
        "select tima_codigo from tbl_tipos_maestra where padre_id = (select tima_id from tbl_tipos_maestra where padre_id is null and tima_codigo = 'UOM')",
    )
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .collect();

    // Consultar SKUs existentes en el tenant y si tienen stock
    let existing_skus: HashMap<String, (Uuid, Decimal)> = sqlx::query_as::<_, (String, Uuid, Decimal)>(
        "select p.sku, p.id, coalesce((select sum(s.on_hand) from stock s where s.product_id = p.id and s.branch_id = $2), 0) as on_hand
           from products p
          where p.tenant_id = $1 and p.sku is not null",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut *tx)
    .await?
    .into_iter()
    .map(|(sku, id, on_hand)| (sku, (id, on_hand)))
    .collect();

    // Consultar categorías existentes en la sucursal
    let existing_categories: HashSet<String> =
        sqlx::query_scalar("select lower(name) from product_categories where branch_id = $1")
            .bind(branch_id)
            .fetch_all(&mut *tx)
            .await?
            .into_iter()
            .collect();

    // SKUs definidos en el propio archivo para verificar referencias de variantes
    let file_skus: HashSet<String> = data_rows
        .iter()
        .filter_map(|r| idx_sku.and_then(|i| r.get(i)).map(|s| s.trim().to_string()))
        .filter(|s| !s.is_empty())
        .collect();

    let valid_taxes: HashSet<&str> = ["IVA19", "IVA5", "INC8", "EXENTO"].into_iter().collect();

    let mut row_results = Vec::new();
    let mut summary = ImportSummary::default();
    let mut new_categories = std::collections::BTreeSet::new();
    let mut auto_tax_counts: BTreeMap<String, usize> = BTreeMap::new();

    let can_costs = scope.has_permission("costs:read");
    if !can_costs && idx_cost.is_some() {
        let msg = "Columna de costo ignorada: se requiere permiso costs:read".to_string();
        summary.messages.push(msg.clone());
        summary.notes.push(msg);
    }

    for (row_num, row) in data_rows.iter().enumerate() {
        let line = header_row_idx + row_num + 2;
        let get_val = |opt_idx: Option<usize>| -> Option<String> {
            opt_idx
                .and_then(|i| row.get(i))
                .map(|s| s.trim().to_string())
        };

        let raw_name = get_val(Some(idx_name)).unwrap_or_default();
        let raw_sku = get_val(idx_sku).filter(|s| !s.is_empty());
        let raw_barcode = get_val(idx_barcode).filter(|s| !s.is_empty());
        let raw_cat = get_val(idx_cat).filter(|s| !s.is_empty());
        let raw_uom = get_val(idx_uom).unwrap_or_else(|| "UND".to_string());
        let raw_tax = get_val(idx_tax).unwrap_or_else(|| "IVA19".to_string());
        let raw_cost = get_val(idx_cost).filter(|s| !s.is_empty());
        let raw_price = get_val(idx_price).filter(|s| !s.is_empty());
        let raw_init_qty = get_val(idx_init_qty).filter(|s| !s.is_empty());
        let raw_parent_sku = get_val(idx_parent_sku).filter(|s| !s.is_empty());
        let raw_attrs_str = get_val(idx_attrs).unwrap_or_default();

        let mut attrs = BTreeMap::new();
        if !raw_attrs_str.is_empty() {
            for pair in raw_attrs_str.split('|') {
                if let Some((k, v)) = pair.split_once('=') {
                    if !k.trim().is_empty() && !v.trim().is_empty() {
                        attrs.insert(k.trim().to_string(), v.trim().to_string());
                    }
                }
            }
        }

        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        // 1. nombre vacío
        if raw_name.is_empty() {
            errors.push("nombre vacío".to_string());
        }

        // 2. codigo_barras en notación científica
        if let Some(ref bc) = raw_barcode {
            if bc.contains("E+") || bc.contains("e+") {
                errors.push("código en notación científica".to_string());
            }
        }

        // 3. impuesto: celda explícita -> override por categoría -> auto Colombia -> fallback_tax
        let raw_tax_trim = raw_tax.trim();
        let tax_code = if raw_tax_trim.is_empty() {
            let resolved = raw_cat
                .as_deref()
                .and_then(|c| category_taxes.get(&c.trim().to_lowercase()))
                .cloned()
                .unwrap_or_else(|| {
                    if auto_tax_co {
                        suggest_colombia_tax(&raw_name, raw_cat.as_deref()).to_string()
                    } else {
                        fallback_tax.clone()
                    }
                });
            *auto_tax_counts.entry(resolved.clone()).or_insert(0) += 1;
            resolved
        } else {
            normalize_tax_code(raw_tax_trim)
        };
        if !valid_taxes.contains(tax_code.as_str()) {
            errors.push(format!("impuesto inválido: {tax_code}"));
        }

        // 4. unidad: aceptar códigos UOM, presentaciones comerciales o unidad por defecto
        let normalized_uom = normalize_uom_code(&raw_uom, &valid_uoms);
        let uom_code = if valid_uoms.contains(&normalized_uom) {
            normalized_uom
        } else if let Some(ref fb) = fallback_uom
            && valid_uoms.contains(fb)
        {
            warnings.push(format!(
                "unidad '{}' reemplazada por {}",
                raw_uom.trim(),
                fb
            ));
            fb.clone()
        } else {
            errors.push(format!("unidad no existe: {normalized_uom}"));
            normalized_uom
        };

        // 5. precio o costo no numérico o negativo (limpia $, espacios y separadores de miles)
        let parsed_cost = if !can_costs {
            None
        } else if let Some(ref c_str) = raw_cost {
            match parse_money_cell(c_str) {
                Some(val) if val >= Decimal::ZERO => Some(val),
                _ => {
                    errors.push("costo no numérico o negativo".to_string());
                    None
                }
            }
        } else {
            None
        };

        let parsed_price = if let Some(ref p_str) = raw_price {
            match parse_money_cell(p_str) {
                Some(val) if val >= Decimal::ZERO => Some(val),
                _ => {
                    errors.push("precio no numérico o negativo".to_string());
                    None
                }
            }
        } else {
            None
        };

        let parsed_init_qty = if let Some(ref q_str) = raw_init_qty {
            match q_str.parse::<Decimal>() {
                Ok(val) if val >= Decimal::ZERO => Some(val),
                _ => {
                    errors.push("cantidad_inicial no numérica o negativa".to_string());
                    None
                }
            }
        } else {
            None
        };

        // 6. sku existe en el negocio -> OK con acción ACTUALIZAR
        // 7. sku no existe -> acción CREAR
        let action = if let Some(ref s) = raw_sku {
            if existing_skus.contains_key(s) {
                "ACTUALIZAR"
            } else {
                "CREAR"
            }
        } else {
            "CREAR"
        };

        // 8. categoria no existe en la sucursal -> registrar en resumen global (no ensucia cada fila)
        if let Some(ref c) = raw_cat {
            if !existing_categories.contains(&c.to_lowercase()) {
                new_categories.insert(c.clone());
            }
        }

        // 9. sku_padre con atributos -> la fila es una variante; si no existe ni está en el archivo: ERROR
        if let Some(ref parent_sku) = raw_parent_sku {
            if !attrs.is_empty()
                && !existing_skus.contains_key(parent_sku)
                && !file_skus.contains(parent_sku)
            {
                errors.push("padre no existe".to_string());
            }
        }

        // 10. cantidad_inicial > 0 y el producto ya tiene stock -> ADVERTENCIA "se ignora la cantidad inicial"
        if let Some(init_q) = parsed_init_qty {
            if init_q > Decimal::ZERO {
                if let Some(ref s) = raw_sku {
                    if let Some((_, on_hand)) = existing_skus.get(s) {
                        if *on_hand > Decimal::ZERO {
                            warnings.push("se ignora la cantidad inicial".to_string());
                        }
                    }
                }
            }
        }

        let status = if !errors.is_empty() {
            summary.errors += 1;
            "ERROR"
        } else if !warnings.is_empty() {
            summary.warnings += 1;
            "ADVERTENCIA"
        } else {
            summary.ok += 1;
            "OK"
        };

        if action == "CREAR" {
            summary.create += 1;
        } else {
            summary.update += 1;
        }

        let mut messages = errors;
        messages.extend(warnings);

        row_results.push(ImportRowResult {
            line,
            status: status.to_string(),
            action: action.to_string(),
            messages,
            data: ImportRowData {
                sku: raw_sku,
                codigo_barras: raw_barcode,
                nombre: raw_name,
                categoria: raw_cat,
                unidad: uom_code,
                impuesto: tax_code,
                costo: parsed_cost,
                precio: parsed_price,
                cantidad_inicial: parsed_init_qty,
                sku_padre: raw_parent_sku,
                atributos: attrs,
            },
        });
    }

    if !new_categories.is_empty() {
        let preview: Vec<&str> = new_categories.iter().take(6).map(String::as_str).collect();
        let extra = if new_categories.len() > 6 {
            format!(" y {} más", new_categories.len() - 6)
        } else {
            String::new()
        };
        let label = if new_categories.len() == 1 {
            "categoría nueva"
        } else {
            "categorías nuevas"
        };
        summary.notes.push(format!(
            "Se crearán {} {}: {}{}.",
            new_categories.len(),
            label,
            preview.join(", "),
            extra
        ));
    }
    let auto_tax_total: usize = auto_tax_counts.values().sum();
    if auto_tax_total > 0 {
        let breakdown: Vec<String> = auto_tax_counts
            .iter()
            .map(|(code, cnt)| format!("{cnt} {code}"))
            .collect();
        let origin = if auto_tax_co {
            "IVA sugerido automáticamente (Colombia)"
        } else if !category_taxes.is_empty() {
            "IVA asignado por categoría / valor por defecto"
        } else {
            "IVA por defecto"
        };
        summary.notes.push(format!(
            "{origin} aplicado a {auto_tax_total} productos sin IVA en el archivo ({}).",
            breakdown.join(", ")
        ));
    }

    // Guardar sesión en import_sessions
    let rows_json = serde_json::to_value(&row_results)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("Error serializando filas: {e}")))?;

    let session_id: Uuid = sqlx::query_scalar(
        "insert into import_sessions (tenant_id, branch_id, created_by, rows, committed_rows)
         values ($1, $2, $3, $4, 0)
         returning id",
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .bind(scope.user)
    .bind(rows_json)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(AnalyzeResponse {
        session_id,
        summary,
        rows: row_results,
    })
}

/// Aplica un bloque de filas analizadas previamente.
pub async fn commit_import(
    pool: &PgPool,
    claims: &Claims,
    req: CommitRequest,
) -> Result<CommitResponse, ApiError> {
    if req.limit > 200 {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "LIMIT_EXCEEDED",
            "El límite máximo por lote es 200",
            None,
        ));
    }

    // 1. Iniciar transacción en el tenant
    let (scope, mut tx) = tenancy::begin(pool, claims).await?;
    scope.require(Action::ManageInventory)?;

    // 2. Cargar sesión
    let session_row: Option<(Uuid, serde_json::Value, i32, DateTime<Utc>)> = sqlx::query_as(
        "select branch_id, rows, committed_rows, expires_at
           from import_sessions
          where tenant_id = $1 and id = $2
            for update",
    )
    .bind(scope.tenant)
    .bind(req.session_id)
    .fetch_optional(&mut *tx)
    .await?;

    let (branch_id, rows_json, current_committed, expires_at) = session_row.ok_or_else(|| {
        error::coded(
            StatusCode::NOT_FOUND,
            "SESSION_NOT_FOUND",
            "Sesión de importación no encontrada",
            None,
        )
    })?;

    if expires_at < Utc::now() {
        return Err(error::coded(
            StatusCode::GONE,
            "IMPORT_EXPIRED",
            "La sesión de importación ha expirado (más de 24 horas)",
            None,
        ));
    }

    let rows: Vec<ImportRowResult> = serde_json::from_value(rows_json)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("Error deserializando filas: {e}")))?;

    // Con al menos un ERROR, responde 409 IMPORT_HAS_ERRORS
    if rows.iter().any(|r| r.status == "ERROR") {
        return Err(error::coded(
            StatusCode::CONFLICT,
            "IMPORT_HAS_ERRORS",
            "No se puede confirmar una importación con errores",
            None,
        ));
    }

    let total_rows = rows.len();
    let current_committed_usize = current_committed as usize;

    // Rango de filas a aplicar
    let start_idx = req.offset;
    let end_idx = (req.offset + req.limit).min(total_rows);

    for idx in start_idx..end_idx {
        // Idempotencia: Si la fila ya fue comprometida previamente, se ignora
        if idx < current_committed_usize {
            continue;
        }

        let item = &rows[idx];
        let data = &item.data;
        let row_cost = if scope.has_permission("costs:read") {
            data.costo
        } else {
            None
        };

        // Resolver o crear categoría si está especificada
        let category_id: Option<Uuid> = if let Some(ref cat_name) = data.categoria {
            let cat_id: Option<Uuid> = sqlx::query_scalar(
                "select id from product_categories where branch_id = $1 and lower(name) = lower($2)",
            )
            .bind(branch_id)
            .bind(cat_name)
            .fetch_optional(&mut *tx)
            .await?;

            if let Some(id) = cat_id {
                Some(id)
            } else {
                let new_cat_id: Uuid = sqlx::query_scalar(
                    "insert into product_categories (tenant_id, branch_id, name)
                     values ($1, $2, $3)
                     returning id",
                )
                .bind(scope.tenant)
                .bind(branch_id)
                .bind(cat_name)
                .fetch_one(&mut *tx)
                .await?;
                Some(new_cat_id)
            }
        } else {
            None
        };

        // Buscar si es variante con padre
        let is_variant = data.sku_padre.is_some() && !data.atributos.is_empty();

        if is_variant {
            let parent_sku = data.sku_padre.as_ref().unwrap();
            let parent_id_opt: Option<Uuid> =
                sqlx::query_scalar("select id from products where tenant_id = $1 and sku = $2")
                    .bind(scope.tenant)
                    .bind(parent_sku)
                    .fetch_optional(&mut *tx)
                    .await?;

            if let Some(parent_id) = parent_id_opt {
                sqlx::query(
                    "update products set has_variants = true where tenant_id = $1 and id = $2",
                )
                .bind(scope.tenant)
                .bind(parent_id)
                .execute(&mut *tx)
                .await?;

                // Crear variante
                let var_input = crate::products::CreateVariantInput {
                    sku: data.sku.clone(),
                    barcode: data.codigo_barras.clone(),
                    attrs: data.atributos.clone(),
                    price: data.precio.unwrap_or_default(),
                    cost_price: row_cost,
                };
                let variant_id =
                    crate::products::create_variant_tx(&mut tx, &scope, parent_id, var_input)
                        .await?;

                // Asignar categoría en la sucursal si existe
                if let Some(cid) = category_id {
                    sqlx::query(
                        "update branch_products set category_id = $1 where branch_id = $2 and product_id = $3",
                    )
                    .bind(cid)
                    .bind(branch_id)
                    .bind(variant_id)
                    .execute(&mut *tx)
                    .await?;
                }

                // Carga de inventario inicial si corresponde
                if let Some(init_q) = data.cantidad_inicial {
                    if init_q > Decimal::ZERO {
                        apply_initial_stock(
                            &mut tx,
                            &scope,
                            branch_id,
                            variant_id,
                            init_q,
                            row_cost,
                            req.session_id,
                        )
                        .await?;
                    }
                }
            }
        } else {
            // Producto regular (padre o independiente)
            let existing_id: Option<Uuid> = if let Some(ref s) = data.sku {
                sqlx::query_scalar("select id from products where tenant_id = $1 and sku = $2")
                    .bind(scope.tenant)
                    .bind(s)
                    .fetch_optional(&mut *tx)
                    .await?
            } else {
                None
            };

            let product_id = if let Some(id) = existing_id {
                // Actualizar
                let p_input = crate::products::ProductInput {
                    name: data.nombre.clone(),
                    sku: data.sku.clone(),
                    barcode: data.codigo_barras.clone(),
                    kind: "FISICO".into(),
                    usage: "VENTA".into(),
                    unit_measure_code: data.unidad.clone(),
                    purchase_uom_code: None,
                    purchase_factor: Decimal::ONE,
                    tax_code: data.impuesto.clone(),
                    cost_price: row_cost,
                    base_price: data.precio,
                    reorder_qty: None,
                    max_qty: None,
                    track_lots: false,
                    allow_price_override: true,
                    has_variants: false,
                    description: None,
                    alcohol_degrees: None,
                    volume_ml: None,
                };
                crate::products::update_product_tx(&mut tx, &scope, id, p_input).await?;
                id
            } else {
                let is_parent = data
                    .sku
                    .as_ref()
                    .map(|s| {
                        rows.iter()
                            .any(|r| r.data.sku_padre.as_deref() == Some(s.as_str()))
                    })
                    .unwrap_or(false);

                // Crear
                let p_input = crate::products::ProductInput {
                    name: data.nombre.clone(),
                    sku: data.sku.clone(),
                    barcode: data.codigo_barras.clone(),
                    kind: "FISICO".into(),
                    usage: "VENTA".into(),
                    unit_measure_code: data.unidad.clone(),
                    purchase_uom_code: None,
                    purchase_factor: Decimal::ONE,
                    tax_code: data.impuesto.clone(),
                    cost_price: row_cost,
                    base_price: data.precio,
                    reorder_qty: None,
                    max_qty: None,
                    track_lots: false,
                    allow_price_override: true,
                    has_variants: is_parent,
                    description: None,
                    alcohol_degrees: None,
                    volume_ml: None,
                };
                crate::products::create_product_tx(&mut tx, &scope, p_input).await?
            };

            // Categoría en la sucursal
            if let Some(cid) = category_id {
                sqlx::query(
                    "update branch_products set category_id = $1 where branch_id = $2 and product_id = $3",
                )
                .bind(cid)
                .bind(branch_id)
                .bind(product_id)
                .execute(&mut *tx)
                .await?;
            }

            // Cantidad inicial
            if let Some(init_q) = data.cantidad_inicial {
                if init_q > Decimal::ZERO {
                    let current_on_hand: Decimal = sqlx::query_scalar(
                        "select coalesce(sum(on_hand), 0) from stock where branch_id = $1 and product_id = $2",
                    )
                    .bind(branch_id)
                    .bind(product_id)
                    .fetch_one(&mut *tx)
                    .await?;

                    if current_on_hand == Decimal::ZERO {
                        apply_initial_stock(
                            &mut tx,
                            &scope,
                            branch_id,
                            product_id,
                            init_q,
                            row_cost,
                            req.session_id,
                        )
                        .await?;
                    }
                }
            }
        }
    }

    let new_committed = current_committed_usize.max(end_idx);
    sqlx::query(
        "update import_sessions
            set committed_rows = $1
          where tenant_id = $2 and id = $3",
    )
    .bind(new_committed as i32)
    .bind(scope.tenant)
    .bind(req.session_id)
    .execute(&mut *tx)
    .await?;

    if new_committed > current_committed_usize {
        crate::assistant::graph::invalidate_for_tenant(&mut tx, scope.tenant).await?;
    }
    tx.commit().await?;

    Ok(CommitResponse {
        committed_rows: new_committed,
        done: new_committed >= total_rows,
    })
}

async fn apply_initial_stock(
    tx: &mut Tx<'_>,
    scope: &Scope,
    branch_id: Uuid,
    product_id: Uuid,
    qty: Decimal,
    cost: Option<Decimal>,
    session_id: Uuid,
) -> Result<(), ApiError> {
    let loc_opt: Option<Uuid> =
        sqlx::query_scalar("select id from locations where branch_id = $1 and is_default = true")
            .bind(branch_id)
            .fetch_optional(&mut **tx)
            .await?;

    let loc_id = match loc_opt {
        Some(id) => id,
        None => {
            return Err(error::coded(
                StatusCode::CONFLICT,
                "IMPORT_NO_DEFAULT_LOCATION",
                "La sucursal no tiene una bodega principal",
                None,
            ));
        }
    };

    crate::inventory::apply_delta_tx(
        tx,
        scope,
        crate::inventory::StockDelta {
            branch_id,
            location_id: loc_id,
            product_id,
            delta: qty,
            movement: "AJUSTE_ENTRADA",
            unit_cost: cost,
            lot_id: None,
            ref_type: "IMPORT",
            ref_id: session_id,
            cause: Some("Carga inicial".to_string()),
        },
    )
    .await?;

    if let Some(c) = cost {
        sqlx::query(
            "update products set cost_price = coalesce(cost_price, $1) where tenant_id = $2 and id = $3",
        )
        .bind(c)
        .bind(scope.tenant)
        .bind(product_id)
        .execute(&mut **tx)
        .await?;
    }

    Ok(())
}

/// Heurística práctica de IVA en Colombia para minimizar trabajo manual al tendero:
/// - `EXENTO` (0%): canasta básica (leche, huevos, arroz, granos, pan, queso, agua, panela, sal, frutas/verduras).
/// - `IVA5` (5%): café, chocolate de mesa, avena, harinas, pastas, aceite vegetal, azúcar, embutidos, toallas/pañales.
/// - `IVA19` (19%): bebidas azucaradas, snacks, confitería, aseo del hogar, cuidado personal, enlatados, mascotas, licores.
fn suggest_colombia_tax(name: &str, category: Option<&str>) -> &'static str {
    let text = normalize_header(name);
    let cat = category.map(normalize_header).unwrap_or_default();

    // 1. Exentos / excluidos típicos de canasta básica (0%)
    const EXENTO_KW: &[&str] = &[
        "arroz",
        "leche",
        "huevo",
        "pan_tajado",
        "pan_para",
        "arepa",
        "queso",
        "panela",
        "lenteja",
        "frijol",
        "arveja",
        "agua_sin_gas",
        "sal_refinada",
        "pollo",
        "carne",
        "pescado",
        "papa_criolla",
        "fruta",
        "verdura",
        "banano",
        "platano",
        "tomate",
        "cebolla",
    ];
    if EXENTO_KW.iter().any(|kw| text.contains(kw))
        && !text.contains("conserva")
        && !text.contains("saborizada")
    {
        return "EXENTO";
    }

    // 2. Gravados al 5% típicos en minimercados colombianos
    const IVA5_KW: &[&str] = &[
        "cafe",
        "chocolate_de_mesa",
        "avena",
        "harina",
        "pasta_",
        "espagueti",
        "aceite",
        "azucar",
        "salchicha",
        "mortadela",
        "jamon",
        "toallas_higienicas",
        "panales",
        "mantequilla",
        "margarina",
    ];
    if IVA5_KW.iter().any(|kw| text.contains(kw)) {
        return "IVA5";
    }

    // 3. Categorías claramente al 19% o resto general
    if cat.contains("aseo")
        || cat.contains("cuidado")
        || cat.contains("snack")
        || cat.contains("bebida")
        || cat.contains("enlatado")
        || cat.contains("mascota")
        || cat.contains("licor")
    {
        return "IVA19";
    }

    "IVA19"
}

/// Normaliza valores de IVA/impuesto desde Excel o CSV (`19`, `19%`, `IVA 19%`, `0`, etc.).
fn normalize_tax_code(raw: &str) -> String {
    let cleaned: String = raw
        .trim()
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    match cleaned.as_str() {
        "" | "0" | "EXENTO" | "EXCLUIDO" | "IVA0" | "NOAPLICA" => "EXENTO".to_string(),
        "5" | "IVA5" => "IVA5".to_string(),
        "19" | "IVA19" => "IVA19".to_string(),
        "8" | "INC8" | "IMPOCONSUMO" | "IMPOCONSUMO8" => "INC8".to_string(),
        _ => raw.trim().to_uppercase(),
    }
}

/// Normaliza unidades comerciales en español (`bolsa`, `botella`, `paquete`, `caja`, `lata`, etc.)
/// al código UOM vigente en `tbl_tipos_maestra`.
fn normalize_uom_code(raw: &str, valid_uoms: &HashSet<String>) -> String {
    let upper = raw.trim().to_uppercase();
    if valid_uoms.contains(&upper) {
        return upper;
    }
    let norm = normalize_header(raw);
    let candidates: &[&str] = match norm.as_str() {
        "unidad" | "unidades" | "un" | "und" | "u" | "pza" | "pieza" | "bolsa" | "frasco"
        | "sobre" | "cubeta" | "lata" | "tarro" | "tubo" | "rollo" | "barra" | "bandeja" => {
            &["UND"]
        }
        "botella" | "bot" => &["BOT", "UND"],
        "caja" | "cja" => &["CAJA", "UND"],
        "paquete" | "paq" | "pack" => &["PAQ", "UND"],
        "kilo" | "kilos" | "kilogramo" | "kilogramos" | "kg" => &["KG", "UND"],
        "gramo" | "gramos" | "gr" | "g" => &["G", "GR", "UND"],
        "litro" | "litros" | "lt" | "l" => &["L", "LT", "UND"],
        "mililitro" | "mililitros" | "ml" => &["ML", "UND"],
        _ => &[],
    };
    for cand in candidates {
        if valid_uoms.contains(*cand) {
            return (*cand).to_string();
        }
    }
    upper
}

/// Parsea valores monetarios de Excel/CSV tolerando `$`, espacios y separadores de miles (`$3,900`).
fn parse_money_cell(raw: &str) -> Option<Decimal> {
    let trimmed = raw
        .trim()
        .trim_start_matches("COP")
        .trim()
        .trim_start_matches('$')
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(v) = trimmed.parse::<Decimal>() {
        return Some(v);
    }
    // Quitar comas de miles cuando hay exactamente 3 dígitos después (ej: "3,900" o "1,250,000").
    let no_spaces: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    let stripped = if no_spaces.contains(',') && !no_spaces.contains('.') {
        let parts: Vec<&str> = no_spaces.split(',').collect();
        if parts.len() >= 2 && parts[1..].iter().all(|p| p.len() == 3) {
            no_spaces.replace(',', "")
        } else {
            no_spaces.replace(',', ".")
        }
    } else {
        no_spaces.replace(',', "")
    };
    stripped.parse::<Decimal>().ok()
}

/// Normaliza un encabezado de CSV/Excel: minúsculas, sin tildes y separadores a `_`.
fn normalize_header(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_sep = true;
    for ch in raw.trim().chars() {
        let mapped = match ch.to_lowercase().next().unwrap_or(ch) {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c => c,
        };
        if mapped.is_ascii_alphanumeric() {
            out.push(mapped);
            prev_sep = false;
        } else if !prev_sep {
            out.push('_');
            prev_sep = true;
        }
    }
    while out.ends_with('_') {
        out.pop();
    }
    out
}

/// Tope al descomprimir XML dentro de un `.xlsx` (protege contra zip bombs).
const MAX_XLSX_XML_BYTES: u64 = 16 * 1024 * 1024;

fn read_zip_utf8<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
    name: &str,
) -> Result<Option<String>, ApiError> {
    let entry = match archive.by_name(name) {
        Ok(f) => f,
        Err(zip::result::ZipError::FileNotFound) => return Ok(None),
        Err(_) => {
            return Err(error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "XLSX_INVALID",
                "No se pudo leer el archivo Excel (.xlsx). Guardalo de nuevo e intentá otra vez.",
                None,
            ));
        }
    };
    let mut buf = Vec::new();
    entry
        .take(MAX_XLSX_XML_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|_| {
            error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "XLSX_INVALID",
                "El archivo Excel (.xlsx) está dañado.",
                None,
            )
        })?;
    if buf.len() as u64 > MAX_XLSX_XML_BYTES {
        return Err(error::coded(
            StatusCode::PAYLOAD_TOO_LARGE,
            "FILE_TOO_LARGE",
            "El archivo Excel es demasiado grande para procesarse.",
            None,
        ));
    }
    String::from_utf8(buf).map(Some).map_err(|_| {
        error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "XLSX_INVALID",
            "El archivo Excel (.xlsx) tiene caracteres inválidos.",
            None,
        )
    })
}

fn col_index_from_ref(cell_ref: &str) -> Option<usize> {
    let mut col = 0usize;
    let mut seen = false;
    for b in cell_ref.bytes() {
        if b.is_ascii_alphabetic() {
            seen = true;
            col = col
                .checked_mul(26)?
                .checked_add((b.to_ascii_uppercase() - b'A') as usize + 1)?;
        } else {
            break;
        }
    }
    if seen { Some(col - 1) } else { None }
}

/// Lee la primera hoja de un archivo Excel `.xlsx` como filas de texto,
/// en el mismo formato que `parse_csv_records`.
pub fn parse_xlsx_records(bytes: &[u8]) -> Result<Vec<Vec<String>>, ApiError> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| {
        error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "XLSX_INVALID",
            "El archivo no es un Excel (.xlsx) válido.",
            None,
        )
    })?;

    // 1. Tabla de textos compartidos (opcional en OOXML).
    let mut shared_strings: Vec<String> = Vec::new();
    if let Some(ss_xml) = read_zip_utf8(&mut archive, "xl/sharedStrings.xml")? {
        let doc = roxmltree::Document::parse(&ss_xml).map_err(|_| {
            error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "XLSX_INVALID",
                "No se pudieron leer los textos del archivo Excel.",
                None,
            )
        })?;
        for si in doc
            .descendants()
            .filter(|n| n.is_element() && n.tag_name().name() == "si")
        {
            let mut text = String::new();
            for t in si
                .descendants()
                .filter(|n| n.is_element() && n.tag_name().name() == "t")
            {
                if let Some(s) = t.text() {
                    text.push_str(s);
                }
            }
            shared_strings.push(text);
        }
    }

    // 2. Primera hoja disponible (`xl/worksheets/sheet1.xml` o la primera `xl/worksheets/sheet*.xml`).
    let sheet_name = if archive.by_name("xl/worksheets/sheet1.xml").is_ok() {
        "xl/worksheets/sheet1.xml".to_string()
    } else {
        let mut candidates: Vec<String> = (0..archive.len())
            .filter_map(|i| archive.by_index(i).ok().map(|f| f.name().to_string()))
            .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
            .collect();
        candidates.sort();
        candidates.into_iter().next().ok_or_else(|| {
            error::coded(
                StatusCode::UNPROCESSABLE_ENTITY,
                "XLSX_INVALID",
                "El archivo Excel no contiene hojas de cálculo.",
                None,
            )
        })?
    };

    let sheet_xml = read_zip_utf8(&mut archive, &sheet_name)?.ok_or_else(|| {
        error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "XLSX_INVALID",
            "No se encontró la hoja principal en el archivo Excel.",
            None,
        )
    })?;

    let doc = roxmltree::Document::parse(&sheet_xml).map_err(|_| {
        error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "XLSX_INVALID",
            "No se pudo leer la hoja del archivo Excel.",
            None,
        )
    })?;

    let mut records: Vec<Vec<String>> = Vec::new();
    for row_node in doc
        .descendants()
        .filter(|n| n.is_element() && n.tag_name().name() == "row")
    {
        let mut row: Vec<String> = Vec::new();
        for cell in row_node
            .children()
            .filter(|n| n.is_element() && n.tag_name().name() == "c")
        {
            let col_idx = cell
                .attribute("r")
                .and_then(col_index_from_ref)
                .unwrap_or(row.len());
            if col_idx > 200 {
                continue;
            }
            while row.len() <= col_idx {
                row.push(String::new());
            }

            let cell_type = cell.attribute("t").unwrap_or("");
            let value = match cell_type {
                "s" => {
                    let idx = cell
                        .children()
                        .find(|n| n.is_element() && n.tag_name().name() == "v")
                        .and_then(|n| n.text())
                        .and_then(|s| s.trim().parse::<usize>().ok());
                    idx.and_then(|i| shared_strings.get(i))
                        .cloned()
                        .unwrap_or_default()
                }
                "inlineStr" => {
                    let mut text = String::new();
                    for t in cell
                        .descendants()
                        .filter(|n| n.is_element() && n.tag_name().name() == "t")
                    {
                        if let Some(s) = t.text() {
                            text.push_str(s);
                        }
                    }
                    text
                }
                "b" => match cell
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name() == "v")
                    .and_then(|n| n.text())
                    .map(str::trim)
                {
                    Some("1") => "true".to_string(),
                    Some("0") => "false".to_string(),
                    _ => String::new(),
                },
                _ => cell
                    .children()
                    .find(|n| n.is_element() && n.tag_name().name() == "v")
                    .and_then(|n| n.text())
                    .unwrap_or("")
                    .to_string(),
            };
            row[col_idx] = value.trim().to_string();
        }
        if row.iter().any(|c| !c.is_empty()) {
            records.push(row);
        }
    }

    if records.is_empty() {
        return Err(error::coded(
            StatusCode::UNPROCESSABLE_ENTITY,
            "CSV_EMPTY",
            "El archivo Excel está vacío",
            None,
        ));
    }

    Ok(records)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn build_test_xlsx(shared_strings: Option<&str>, sheet_xml: &str) -> Vec<u8> {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut zip = zip::ZipWriter::new(&mut buf);
            let opts = zip::write::SimpleFileOptions::default();
            if let Some(ss) = shared_strings {
                zip.start_file("xl/sharedStrings.xml", opts).unwrap();
                zip.write_all(ss.as_bytes()).unwrap();
            }
            zip.start_file("xl/worksheets/sheet1.xml", opts).unwrap();
            zip.write_all(sheet_xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }
        buf.into_inner()
    }

    #[test]
    fn parses_xlsx_with_shared_strings_sparse_cells_and_numbers() {
        let ss = r#"<?xml version="1.0" encoding="UTF-8"?>
        <sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
          <si><t>nombre</t></si>
          <si><t>sku</t></si>
          <si><t>precio</t></si>
          <si><r><t>Cerveza </t></r><r><t>Águila</t></r></si>
          <si><t>CERV-01</t></si>
        </sst>"#;
        let sheet = r#"<?xml version="1.0" encoding="UTF-8"?>
        <worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
          <sheetData>
            <row r="1">
              <c r="A1" t="s"><v>0</v></c>
              <c r="B1" t="s"><v>1</v></c>
              <c r="D1" t="s"><v>2</v></c>
            </row>
            <row r="2">
              <c r="A2" t="s"><v>3</v></c>
              <c r="B2" t="s"><v>4</v></c>
              <c r="D2"><v>4500</v></c>
            </row>
            <row r="3">
              <c r="A3" t="inlineStr"><is><t>Agua Cristal</t></is></c>
              <c r="D3"><v>2000</v></c>
            </row>
          </sheetData>
        </worksheet>"#;

        let bytes = build_test_xlsx(Some(ss), sheet);
        let rows = parse_xlsx_records(&bytes).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0], vec!["nombre", "sku", "", "precio"]);
        assert_eq!(rows[1], vec!["Cerveza Águila", "CERV-01", "", "4500"]);
        assert_eq!(rows[2], vec!["Agua Cristal", "", "", "2000"]);
    }

    #[test]
    fn suggests_colombia_tax_by_product_and_category() {
        assert_eq!(
            suggest_colombia_tax("Leche entera 1 L", Some("Lácteos")),
            "EXENTO"
        );
        assert_eq!(
            suggest_colombia_tax("Huevos AA x 12", Some("Lácteos")),
            "EXENTO"
        );
        assert_eq!(
            suggest_colombia_tax("Arroz blanco 1 kg", Some("Abarrotes")),
            "EXENTO"
        );
        assert_eq!(
            suggest_colombia_tax("Café molido 250 g", Some("Abarrotes")),
            "IVA5"
        );
        assert_eq!(
            suggest_colombia_tax("Azúcar blanca 1 kg", Some("Abarrotes")),
            "IVA5"
        );
        assert_eq!(
            suggest_colombia_tax("Pasta espagueti 500 g", Some("Abarrotes")),
            "IVA5"
        );
        assert_eq!(
            suggest_colombia_tax("Detergente en polvo 500 g", Some("Aseo del hogar")),
            "IVA19"
        );
        assert_eq!(
            suggest_colombia_tax("Gaseosa cola 1.5 L", Some("Bebidas")),
            "IVA19"
        );
    }
}
