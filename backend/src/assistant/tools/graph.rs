//! Herramienta `explorar_grafo_negocio`: permite a NEXI navegar relaciones del
//! negocio del cliente (proveedores->productos, categorías->productos, afinidades
//! de canasta, horarios pico, clientes frecuentes y stock crítico filtrado) sin
//! inflar el prompt de sistema ni exponer costos sin permiso.

use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use super::{ToolExecOutcome, map_api_error};
use crate::assistant::graph;
use crate::auth::Claims;
use crate::tenancy;

pub fn tool_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "enfoque": {
                "type": "string",
                "enum": ["resumen", "proveedor", "categoria", "producto", "afinidades", "horarios", "clientes"],
                "description": "Qué relación del grafo del negocio consultar: resumen general, proveedor y sus productos, categoría, producto (stock y afinidades), afinidades de canasta, horarios pico o clientes frecuentes."
            },
            "filtro": {
                "type": "string",
                "description": "Texto opcional para filtrar por nombre de proveedor, categoría, producto o cliente."
            }
        },
        "additionalProperties": false
    })
}

pub async fn explorar_grafo_negocio(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    input: &Value,
) -> ToolExecOutcome {
    let enfoque = input
        .get("enfoque")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("resumen")
        .to_ascii_lowercase();
    let filtro = input
        .get("filtro")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_lowercase());

    let snap = match graph::get_or_refresh_graph(pool, claims, branch_id, false).await {
        Ok(s) => s,
        Err(e) => return map_api_error(&e, "grafo"),
    };

    let data = &snap.graph;
    let payload = match enfoque.as_str() {
        "proveedor" => {
            let items: Vec<_> = data
                .suppliers
                .iter()
                .filter(|s| match &filtro {
                    Some(f) => {
                        s.name.to_lowercase().contains(f)
                            || s.products_supplied
                                .iter()
                                .any(|p| p.to_lowercase().contains(f))
                    }
                    None => true,
                })
                .collect();
            json!({
                "enfoque": "proveedor",
                "actualizado_en": snap.generated_at,
                "proveedores": items,
            })
        }
        "categoria" => {
            let items: Vec<_> = data
                .categories
                .iter()
                .filter(|c| match &filtro {
                    Some(f) => {
                        c.name.to_lowercase().contains(f)
                            || c.top_products.iter().any(|p| p.to_lowercase().contains(f))
                    }
                    None => true,
                })
                .collect();
            json!({
                "enfoque": "categoria",
                "actualizado_en": snap.generated_at,
                "categorias": items,
            })
        }
        "afinidades" => {
            let items: Vec<_> = data
                .affinities
                .iter()
                .filter(|a| match &filtro {
                    Some(f) => {
                        a.product_a.to_lowercase().contains(f)
                            || a.product_b.to_lowercase().contains(f)
                    }
                    None => true,
                })
                .collect();
            json!({
                "enfoque": "afinidades",
                "actualizado_en": snap.generated_at,
                "afinidades_ticket_90d": items,
            })
        }
        "horarios" => json!({
            "enfoque": "horarios",
            "actualizado_en": snap.generated_at,
            "franjas_pico_90d": data.peak_windows,
        }),
        "clientes" => {
            let items: Vec<_> = data
                .top_customers
                .iter()
                .filter(|c| match &filtro {
                    Some(f) => c.name.to_lowercase().contains(f),
                    None => true,
                })
                .collect();
            json!({
                "enfoque": "clientes",
                "actualizado_en": snap.generated_at,
                "clientes_frecuentes": items,
            })
        }
        "producto" => {
            // Cruce en vivo de existencias sin exponer costos (protegidos por costs:read)
            let stock_matches = query_product_stock_live(pool, claims, branch_id, filtro.as_deref())
                .await
                .unwrap_or_default();
            let related_suppliers: Vec<_> = data
                .suppliers
                .iter()
                .filter(|s| match &filtro {
                    Some(f) => s
                        .products_supplied
                        .iter()
                        .any(|p| p.to_lowercase().contains(f)),
                    None => !s.products_supplied.is_empty(),
                })
                .map(|s| json!({ "proveedor": s.name, "productos": s.products_supplied }))
                .collect();
            let related_affinities: Vec<_> = data
                .affinities
                .iter()
                .filter(|a| match &filtro {
                    Some(f) => {
                        a.product_a.to_lowercase().contains(f)
                            || a.product_b.to_lowercase().contains(f)
                    }
                    None => true,
                })
                .collect();
            json!({
                "enfoque": "producto",
                "filtro": filtro,
                "stock_en_vivo": stock_matches,
                "proveedores_relacionados": related_suppliers,
                "se_vende_junto_con": related_affinities,
            })
        }
        _ => json!({
            "enfoque": "resumen",
            "actualizado_en": snap.generated_at,
            "nodos": snap.node_count,
            "relaciones": snap.edge_count,
            "perfil": data.profile,
            "sedes": data.branches,
            "categorias": data.categories.iter().take(10).collect::<Vec<_>>(),
            "proveedores": data.suppliers.iter().take(10).collect::<Vec<_>>(),
            "afinidades": data.affinities.iter().take(8).collect::<Vec<_>>(),
            "franjas_pico": data.peak_windows.iter().take(6).collect::<Vec<_>>(),
        }),
    };

    ToolExecOutcome {
        output_json: payload.to_string(),
        specialist: "grafo",
        status: "OK",
        error_code: None,
    }
}

async fn query_product_stock_live(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    filtro: Option<&str>,
) -> Result<Vec<Value>, crate::error::ApiError> {
    let (scope, mut tx) = if let Some(bid) = branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };

    let pattern = filtro.map(|f| format!("%{f}%"));
    let rows: Vec<(String, Option<String>, String, String, String)> = sqlx::query_as(
        "select p.name,
                p.sku,
                coalesce(sum(st.on_hand), 0)::text as on_hand,
                coalesce(max(st.min_qty), 0)::text as min_qty,
                coalesce(p.base_price, 0)::text as base_price
           from public.products p
           left join public.stock st
             on st.product_id = p.id
            and st.tenant_id = p.tenant_id
            and ($2::uuid is null or st.branch_id = $2)
          where p.tenant_id = $1
            and p.active = true
            and p.archived_at is null
            and ($3::text is null or lower(p.name) like $3 or lower(coalesce(p.sku, '')) like $3)
          group by p.id, p.name, p.sku, p.base_price
          order by coalesce(sum(st.on_hand), 0) asc, p.name asc
          limit 15",
    )
    .bind(scope.tenant)
    .bind(scope.branch)
    .bind(pattern)
    .fetch_all(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(rows
        .into_iter()
        .map(|(name, sku, on_hand, min_qty, base_price)| {
            json!({
                "producto": name,
                "sku": sku,
                "existencias": on_hand,
                "minimo": min_qty,
                "precio_venta": base_price,
            })
        })
        .collect())
}
