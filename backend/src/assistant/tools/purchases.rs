//! Especialista de Compras: compras por proveedor.

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{MAX_TOOL_ROWS, ToolExecOutcome, build_report_query, map_api_error, parse_range};
use crate::auth::Claims;
use crate::reports::queries;

pub async fn compras_por_proveedor(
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
                specialist: "compras",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::purchases_by_supplier_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            res.rows.truncate(MAX_TOOL_ROWS);
            ToolExecOutcome {
                output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                specialist: "compras",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "compras"),
    }
}
