//! Especialista de Ventas y Finanzas: 7 herramientas de solo lectura.

use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{MAX_TOOL_ROWS, ToolExecOutcome, build_report_query, map_api_error, parse_range};
use crate::auth::Claims;
use crate::reports::{dashboard, queries};

pub async fn resumen_del_negocio(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match dashboard::get(pool, claims, dashboard::DashboardQuery { branch_id, from, to }).await {
        Ok(res) => ToolExecOutcome {
            output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
            specialist: "ventas",
            status: "OK",
            error_code: None,
        },
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn ventas_por_producto(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_by_product_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            let total_rows = res.rows.len();
            res.rows.truncate(MAX_TOOL_ROWS);
            let mut val = serde_json::to_value(&res).unwrap_or(Value::Null);
            if total_rows > MAX_TOOL_ROWS
                && let Some(obj) = val.as_object_mut()
            {
                obj.insert("total_productos".into(), json!(total_rows));
                obj.insert("mostrados".into(), json!(MAX_TOOL_ROWS));
            }
            ToolExecOutcome {
                output_json: val.to_string(),
                specialist: "ventas",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn ventas_por_medio_pago(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_by_method_data(pool, claims, build_report_query(branch_id, from, to)).await
    {
        Ok(res) => ToolExecOutcome {
            output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
            specialist: "ventas",
            status: "OK",
            error_code: None,
        },
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn ventas_por_dia(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_by_day_data(pool, claims, build_report_query(branch_id, from, to)).await {
        Ok(mut res) => {
            res.rows.truncate(62);
            ToolExecOutcome {
                output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                specialist: "ventas",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn ventas_por_categoria(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_by_category_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            res.rows.truncate(MAX_TOOL_ROWS);
            ToolExecOutcome {
                output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                specialist: "ventas",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn ventas_por_cajero(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_by_cashier_data(pool, claims, build_report_query(branch_id, from, to))
        .await
    {
        Ok(mut res) => {
            res.rows.truncate(MAX_TOOL_ROWS);
            ToolExecOutcome {
                output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                specialist: "ventas",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "ventas"),
    }
}

pub async fn mapa_de_ventas(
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
                specialist: "ventas",
                status: "VALIDATION_ERROR",
                error_code: Some("INVALID_DATE"),
            };
        }
    };
    match queries::sales_heatmap(pool, claims, build_report_query(branch_id, from, to)).await {
        Ok(mut res) => {
            // Conservar solo franjas día/hora con ventas > 0 para no saturar tokens con ceros.
            res.rows
                .retain(|r| r.ventas > 0 || r.venta_bruta > Decimal::ZERO);
            ToolExecOutcome {
                output_json: serde_json::to_string(&res).unwrap_or_else(|_| "{}".into()),
                specialist: "ventas",
                status: "OK",
                error_code: None,
            }
        }
        Err(e) => map_api_error(&e, "ventas"),
    }
}
