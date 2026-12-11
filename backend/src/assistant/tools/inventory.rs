//! Especialista de Inventario: valoración y rotación de existencias.

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{MAX_TOOL_ROWS, ToolExecOutcome, build_report_query, map_api_error, parse_range};
use crate::auth::Claims;
use crate::reports::queries;

pub async fn valoracion_inventario(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    input: &Value,
) -> ToolExecOutcome {
    let (from, to) = match parse_range(input) {
        Ok(r) => r,
        Err(msg) => {
            return ToolExecOutcome {
                output_json: json!({ "error": msg }).to_string(),
                specialist: "inventario",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::inventory_valuation_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            let total_items = res.rows.len();
            res.rows.truncate(MAX_TOOL_ROWS);
            let mut val = serde_json::to_value(&res).unwrap_or(Value::Null);
            if total_items > MAX_TOOL_ROWS
                && let Some(obj) = val.as_object_mut()
            {
                obj.insert("total_items".into(), json!(total_items));
                obj.insert("mostrados".into(), json!(MAX_TOOL_ROWS));
            }
            ToolExecOutcome {
                output_json: val.to_string(),
                specialist: "inventario",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "inventario"),
    }
}

pub async fn rotacion_inventario(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    input: &Value,
) -> ToolExecOutcome {
    let (from, to) = match parse_range(input) {
        Ok(r) => r,
        Err(msg) => {
            return ToolExecOutcome {
                output_json: json!({ "error": msg }).to_string(),
                specialist: "inventario",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::inventory_rotation_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            let total_items = res.rows.len();
            res.rows.truncate(MAX_TOOL_ROWS);
            let mut val = serde_json::to_value(&res).unwrap_or(Value::Null);
            if total_items > MAX_TOOL_ROWS
                && let Some(obj) = val.as_object_mut()
            {
                obj.insert("total_items".into(), json!(total_items));
                obj.insert("mostrados".into(), json!(MAX_TOOL_ROWS));
            }
            ToolExecOutcome {
                output_json: val.to_string(),
                specialist: "inventario",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "inventario"),
    }
}
