//! Herramientas registradas de solo lectura para NEXI 1.0.
//!
//! Ninguna herramienta ejecuta SQL arbitrario ni escribe datos comerciales:
//! todas delegan en servicios existentes que validan `Scope`, RLS, `reports:read`,
//! `costs:read` y `margins:read`.

pub mod graph;
pub mod inventory;
pub mod operations;
pub mod purchases;
pub mod registry;
pub mod sales;

use chrono::NaiveDate;
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::ApiError;
use crate::reports::queries::ReportQuery;

pub const MAX_TOOL_ROWS: usize = 25;

#[derive(Debug, Clone)]
pub struct ToolExecOutcome {
    pub output_json: String,
    pub specialist: &'static str,
    /// OK | FORBIDDEN | VALIDATION_ERROR | ERROR
    pub status: &'static str,
    pub error_code: Option<&'static str>,
}

pub fn date_range_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "desde": {
                "type": "string",
                "description": "Fecha inicial en formato AAAA-MM-DD. Si se omite, hoy."
            },
            "hasta": {
                "type": "string",
                "description": "Fecha final en formato AAAA-MM-DD. Si se omite, igual a desde o hoy."
            }
        },
        "additionalProperties": false
    })
}

pub fn parse_date_arg(input: &Value, key: &str) -> Result<Option<NaiveDate>, String> {
    match input.get(key).and_then(Value::as_str).map(str::trim) {
        None | Some("") => Ok(None),
        Some(s) => s
            .parse::<NaiveDate>()
            .map(Some)
            .map_err(|_| format!("La fecha «{s}» no es válida; use AAAA-MM-DD.")),
    }
}

pub fn parse_range(input: &Value) -> Result<(Option<NaiveDate>, Option<NaiveDate>), String> {
    let from = parse_date_arg(input, "desde")?;
    let to = parse_date_arg(input, "hasta")?;
    Ok((from, to))
}

pub fn build_report_query(
    branch_id: Option<Uuid>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> ReportQuery {
    ReportQuery {
        branch_id,
        from,
        to,
        format: None,
    }
}

pub fn map_api_error(err: &ApiError, specialist: &'static str) -> ToolExecOutcome {
    use axum::http::StatusCode;
    match err.status() {
        StatusCode::FORBIDDEN => ToolExecOutcome {
            output_json: json!({
                "error": "El usuario no tiene permiso para consultar esta información."
            })
            .to_string(),
            specialist,
            status: "FORBIDDEN",
            error_code: Some("FORBIDDEN"),
        },
        StatusCode::BAD_REQUEST | StatusCode::UNPROCESSABLE_ENTITY => ToolExecOutcome {
            output_json: json!({
                "error": "Los parámetros de fecha o sede no son válidos."
            })
            .to_string(),
            specialist,
            status: "VALIDATION_ERROR",
            error_code: Some("VALIDATION_ERROR"),
        },
        _ => ToolExecOutcome {
            output_json: json!({
                "error": "No se pudo consultar el reporte en este momento."
            })
            .to_string(),
            specialist,
            status: "ERROR",
            error_code: Some("INTERNAL_ERROR"),
        },
    }
}
