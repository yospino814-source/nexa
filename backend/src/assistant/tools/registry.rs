//! Tool Registry: catálogo cerrado de herramientas autorizadas para NEXI 1.0.
//!
//! Cada herramienta declara su especialista, permiso requerido, esquema JSON
//! y función ejecutora de solo lectura.

use std::collections::HashSet;

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{ToolExecOutcome, date_range_schema, graph, inventory, operations, purchases, sales};
use crate::assistant::providers::ToolSpec;
use crate::auth::Claims;

#[derive(Debug, Clone)]
pub struct RegisteredTool {
    pub name: &'static str,
    pub specialist: &'static str,
    pub required_permission: &'static str,
    pub description: &'static str,
    pub parameters: Value,
}

pub fn all_tools() -> Vec<RegisteredTool> {
    let range = date_range_schema();
    let empty_obj = json!({
        "type": "object",
        "properties": {},
        "additionalProperties": false
    });
    vec![
        RegisteredTool {
            name: "resumen_del_negocio",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Resumen general del período: venta bruta y neta, cantidad de ventas, ticket promedio, margen (si autorizado), devoluciones, ventas por hora/día, top productos, medios de pago, productos con stock bajo y fiado vencido.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "flota_y_zonas",
            specialist: "operaciones",
            required_permission: "delivery:read",
            description: "Consulta domiciliarios, vehículos, turnos, zonas, barrios y tarifas de envío de la sede actual.",
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        },
        RegisteredTool {
            name: "ventas_por_producto",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Ventas por producto en el período: unidades vendidas, ingresos y, si el rol tiene permiso, costo y margen.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "ventas_por_medio_pago",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Desglose de ventas por medio de pago (efectivo, datáfono/tarjeta, Nequi/QR, transferencia, crédito/fiado).",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "ventas_por_dia",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Serie diaria de ventas cobradas, devoluciones, venta neta y margen diario en el período.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "ventas_por_categoria",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Ventas agrupadas por categoría de producto en el período.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "ventas_por_cajero",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Rendimiento y ventas cobradas por cajero/usuario en el período.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "mapa_de_ventas",
            specialist: "ventas",
            required_permission: "reports:read",
            description: "Mapa de calor de ventas por día de la semana (1=lunes..7=domingo) y hora (0..23) para identificar horas pico.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "valoracion_inventario",
            specialist: "inventario",
            required_permission: "reports:read",
            description: "Existencias actuales en inventario y valoración total (costo visible solo con permiso costs:read).",
            parameters: empty_obj,
        },
        RegisteredTool {
            name: "rotacion_inventario",
            specialist: "inventario",
            required_permission: "reports:read",
            description: "Rotación de inventario en el período: unidades vendidas frente al stock disponible para detectar baja o alta rotación.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "compras_por_proveedor",
            specialist: "compras",
            required_permission: "reports:read",
            description: "Total de compras recibidas agrupadas por proveedor en el período.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "estado_caja_actual",
            specialist: "caja",
            required_permission: "cash:see_expected|reports:read",
            description: "Sesiones de caja abiertas de la sede, base inicial, ingresos, egresos y saldo de efectivo actual.",
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        },
        RegisteredTool {
            name: "cartera_y_clientes",
            specialist: "clientes",
            required_permission: "reports:read",
            description: "Cuentas por cobrar abiertas y vencidas, y clientes con mayor saldo o compras del período.",
            parameters: range.clone(),
        },
        RegisteredTool {
            name: "resumen_domicilios",
            specialist: "domicilios",
            required_permission: "delivery:read",
            description: "Domicilios de hoy por estado, entregas demoradas y recaudo contra entrega.",
            parameters: json!({"type":"object","properties":{},"additionalProperties":false}),
        },
        RegisteredTool {
            name: "estado_facturacion_dian",
            specialist: "facturacion",
            required_permission: "reports:read",
            description: "Documentos fiscales del período por estado DIAN.",
            parameters: date_range_schema(),
        },
        RegisteredTool {
            name: "explorar_grafo_negocio",
            specialist: "grafo",
            required_permission: "nexi:use",
            description: "Explora el mapa de relaciones del negocio del cliente: qué productos surte cada proveedor, categorías y productos clave, afinidades de productos que se venden juntos, franjas horarias pico, clientes frecuentes y existencias en vivo por producto.",
            parameters: graph::tool_schema(),
        },
    ]
}

/// Filtra las especificaciones de herramientas según los permisos efectivos del usuario.
pub fn specs_for_permissions(is_owner: bool, perms: &HashSet<String>) -> Vec<ToolSpec> {
    all_tools()
        .into_iter()
        .filter(|t| allowed(is_owner, perms, t.required_permission))
        .map(|t| ToolSpec {
            name: t.name,
            description: t.description,
            parameters: t.parameters,
        })
        .collect()
}

/// Ejecuta una herramienta validando primero que exista en el registro y que el usuario tenga su permiso.
pub async fn execute_tool(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    is_owner: bool,
    perms: &HashSet<String>,
    name: &str,
    input: &Value,
) -> ToolExecOutcome {
    let tools = all_tools();
    let Some(meta) = tools.iter().find(|t| t.name == name) else {
        return ToolExecOutcome {
            output_json: json!({ "error": format!("Herramienta no registrada: {name}") })
                .to_string(),
            specialist: "core",
            status: "VALIDATION_ERROR",
            error_code: Some("UNKNOWN_TOOL"),
        };
    };

    if !allowed(is_owner, perms, meta.required_permission) {
        return ToolExecOutcome {
            output_json: json!({
                "error": format!("Su rol no tiene el permiso requerido ({}) para esta consulta.", meta.required_permission)
            })
            .to_string(),
            specialist: meta.specialist,
            status: "FORBIDDEN",
            error_code: Some("MISSING_PERMISSION"),
        };
    }

    match name {
        "resumen_del_negocio" => sales::resumen_del_negocio(pool, claims, branch_id, input).await,
        "flota_y_zonas" => operations::flota_y_zonas(pool, claims, branch_id).await,
        "ventas_por_producto" => sales::ventas_por_producto(pool, claims, branch_id, input).await,
        "ventas_por_medio_pago" => {
            sales::ventas_por_medio_pago(pool, claims, branch_id, input).await
        }
        "ventas_por_dia" => sales::ventas_por_dia(pool, claims, branch_id, input).await,
        "ventas_por_categoria" => sales::ventas_por_categoria(pool, claims, branch_id, input).await,
        "ventas_por_cajero" => sales::ventas_por_cajero(pool, claims, branch_id, input).await,
        "mapa_de_ventas" => sales::mapa_de_ventas(pool, claims, branch_id, input).await,
        "valoracion_inventario" => {
            inventory::valoracion_inventario(pool, claims, branch_id, input).await
        }
        "rotacion_inventario" => {
            inventory::rotacion_inventario(pool, claims, branch_id, input).await
        }
        "compras_por_proveedor" => {
            purchases::compras_por_proveedor(pool, claims, branch_id, input).await
        }
        "estado_caja_actual" => {
            operations::estado_caja_actual(pool, claims, branch_id, input).await
        }
        "cartera_y_clientes" => {
            operations::cartera_y_clientes(pool, claims, branch_id, input).await
        }
        "resumen_domicilios" => {
            operations::resumen_domicilios(pool, claims, branch_id, input).await
        }
        "estado_facturacion_dian" => {
            operations::estado_facturacion_dian(pool, claims, branch_id, input).await
        }
        "explorar_grafo_negocio" => {
            graph::explorar_grafo_negocio(pool, claims, branch_id, input).await
        }
        _ => ToolExecOutcome {
            output_json: json!({ "error": "Herramienta no disponible." }).to_string(),
            specialist: "core",
            status: "ERROR",
            error_code: Some("UNHANDLED_TOOL"),
        },
    }
}

fn allowed(is_owner: bool, perms: &HashSet<String>, required: &str) -> bool {
    is_owner
        || required
            .split('|')
            .any(|permission| perms.contains(permission))
}
