//! Business Context Graph por cliente (`tenant_id`) y sede (`branch_id`).
//!
//! Construye y mantiene un mapa estructural y de relaciones en `public.nexi_business_graphs`
//! (con RLS estricto): perfil operativo, sedes/zonas, categorías y productos clave,
//! relaciones proveedor -> productos, afinidades de canasta (productos comprados juntos),
//! ventanas pico históricas y clientes frecuentes.
//!
//! Regla de diseño:
//! - Nunca guarda costos ni márgenes sensibles (protegidos por `costs:read` / `margins:read`).
//! - Nunca congela ventas del día como fuente de verdad: las cifras en vivo siempre
//!   salen de las herramientas autorizadas.
//! - Genera un `prompt_summary` compacto y determinista (~400–800 tokens) que se
//!   inyecta al inicio del sistema para dar contexto inmediato y aprovechar prompt caching.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::ApiError;
use crate::tenancy;

/// Caduca todos los alcances del grafo del negocio dentro de la transacción comercial.
/// Un negocio sin grafo previo simplemente afecta cero filas.
pub async fn invalidate_for_tenant(
    tx: &mut Transaction<'_, Postgres>,
    tenant_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query("update public.nexi_business_graphs set expires_at = now() where tenant_id = $1")
        .bind(tenant_id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessProfileNode {
    pub tenant_name: String,
    pub business_name: Option<String>,
    pub iva_responsible: bool,
    pub uses_tables: bool,
    pub uses_delivery: bool,
    pub uses_fiscal: bool,
    pub active_products_count: i64,
    pub active_suppliers_count: i64,
    pub active_customers_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BranchNode {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub timezone: String,
    pub registers_count: i64,
    pub tables_count: i64,
    pub zones: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryNode {
    pub name: String,
    pub product_count: i64,
    pub top_products: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierEdge {
    pub name: String,
    pub category: Option<String>,
    pub delivery_days: Option<i32>,
    pub products_supplied: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductAffinityEdge {
    pub product_a: String,
    pub product_b: String,
    pub co_occurrences: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeakWindowNode {
    pub day_of_week: String,
    pub hour: i32,
    pub order_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerNode {
    pub name: String,
    pub orders_90d: i64,
    pub open_receivables_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessGraphData {
    pub profile: BusinessProfileNode,
    pub branches: Vec<BranchNode>,
    pub categories: Vec<CategoryNode>,
    pub suppliers: Vec<SupplierEdge>,
    pub affinities: Vec<ProductAffinityEdge>,
    pub peak_windows: Vec<PeakWindowNode>,
    pub top_customers: Vec<CustomerNode>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessGraphSnapshot {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub branch_id: Option<Uuid>,
    pub scope_key: String,
    pub version: i32,
    pub node_count: i32,
    pub edge_count: i32,
    pub generated_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub prompt_summary: String,
    pub graph: BusinessGraphData,
}

#[derive(sqlx::FromRow)]
struct CachedGraphRow {
    id: Uuid,
    tenant_id: Uuid,
    branch_id: Option<Uuid>,
    scope_key: String,
    version: i32,
    graph_json: serde_json::Value,
    prompt_summary: String,
    node_count: i32,
    edge_count: i32,
    generated_at: DateTime<Utc>,
    expires_at: DateTime<Utc>,
}

#[derive(sqlx::FromRow)]
struct SupplierRow {
    name: String,
    category: Option<String>,
    delivery_days: Option<i32>,
    products_supplied: Vec<String>,
}

fn scope_key_for(branch_id: Option<Uuid>) -> String {
    match branch_id {
        Some(bid) => bid.to_string(),
        None => "TENANT".to_string(),
    }
}

fn day_name_es(isodow: i32) -> &'static str {
    match isodow {
        1 => "Lunes",
        2 => "Martes",
        3 => "Miércoles",
        4 => "Jueves",
        5 => "Viernes",
        6 => "Sábado",
        7 => "Domingo",
        _ => "Día",
    }
}

/// Construye el bloque textual determinista (~400–800 tokens) que se inyecta en el
/// system prompt de NEXI para darle conocimiento estructural inmediato del negocio.
pub fn render_prompt_summary(data: &BusinessGraphData) -> String {
    let mut lines: Vec<String> = Vec::new();
    let p = &data.profile;

    let mut modules = Vec::new();
    if p.uses_tables {
        modules.push("salón con mesas");
    }
    if p.uses_delivery {
        modules.push("domicilios");
    }
    if p.uses_fiscal {
        modules.push("facturación electrónica DIAN");
    }
    let mods_str = if modules.is_empty() {
        "mostrador".to_string()
    } else {
        modules.join(", ")
    };

    lines.push(format!(
        "- Perfil: {} (IVA: {}, operación: {}, {} productos activos, {} proveedores, {} clientes).",
        p.business_name.as_deref().unwrap_or(&p.tenant_name),
        if p.iva_responsible {
            "responsable de IVA"
        } else {
            "no responsable / sin definir"
        },
        mods_str,
        p.active_products_count,
        p.active_suppliers_count,
        p.active_customers_count,
    ));

    if !data.branches.is_empty() {
        let brs: Vec<String> = data
            .branches
            .iter()
            .take(5)
            .map(|b| {
                if b.tables_count > 0 {
                    format!(
                        "{} ({} cajas, {} mesas)",
                        b.name, b.registers_count, b.tables_count
                    )
                } else {
                    format!("{} ({} cajas)", b.name, b.registers_count)
                }
            })
            .collect();
        lines.push(format!("- Sedes: {}.", brs.join("; ")));
    }

    if !data.categories.is_empty() {
        let cats: Vec<String> = data
            .categories
            .iter()
            .take(8)
            .map(|c| {
                if c.top_products.is_empty() {
                    format!("{} ({})", c.name, c.product_count)
                } else {
                    format!(
                        "{} ({}: {})",
                        c.name,
                        c.product_count,
                        c.top_products
                            .iter()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            })
            .collect();
        lines.push(format!("- Categorías clave: {}.", cats.join("; ")));
    }

    if !data.suppliers.is_empty() {
        let sups: Vec<String> = data
            .suppliers
            .iter()
            .take(6)
            .map(|s| {
                if s.products_supplied.is_empty() {
                    s.name.clone()
                } else {
                    format!(
                        "{} -> [{}]",
                        s.name,
                        s.products_supplied
                            .iter()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            })
            .collect();
        lines.push(format!("- Proveedores y surtido: {}.", sups.join("; ")));
    }

    if !data.affinities.is_empty() {
        let affs: Vec<String> = data
            .affinities
            .iter()
            .take(5)
            .map(|a| {
                format!(
                    "{} + {} ({} tickets)",
                    a.product_a, a.product_b, a.co_occurrences
                )
            })
            .collect();
        lines.push(format!(
            "- Afinidades frecuentes (90 días): {}.",
            affs.join("; ")
        ));
    }

    if !data.peak_windows.is_empty() {
        let peaks: Vec<String> = data
            .peak_windows
            .iter()
            .take(4)
            .map(|w| {
                format!(
                    "{} {:02}:00 ({} ventas)",
                    w.day_of_week, w.hour, w.order_count
                )
            })
            .collect();
        lines.push(format!(
            "- Franjas pico históricas (90 días): {}.",
            peaks.join(", ")
        ));
    }

    let mut summary = lines.join("\n");
    if summary.chars().count() > 1800 {
        summary = summary.chars().take(1800).collect();
    }
    summary
}

/// Obtiene el grafo del negocio desde caché en PostgreSQL (TTL 6h) o lo
/// reconstruye automáticamente si no existe, caducó o `force_refresh == true`.
pub async fn get_or_refresh_graph(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    force_refresh: bool,
) -> Result<BusinessGraphSnapshot, ApiError> {
    let (scope, mut tx) = if let Some(bid) = branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };
    scope.require_permission("nexi:use")?;

    let effective_branch = scope.branch;
    let scope_key = scope_key_for(effective_branch);

    if !force_refresh {
        let cached: Option<CachedGraphRow> = sqlx::query_as(
            "select id, tenant_id, branch_id, scope_key, version, graph_json,
                    prompt_summary, node_count, edge_count, generated_at, expires_at
               from public.nexi_business_graphs
              where tenant_id = $1
                and scope_key = $2
                and expires_at > now()",
        )
        .bind(scope.tenant)
        .bind(&scope_key)
        .fetch_optional(&mut *tx)
        .await?;

        if let Some(row) = cached
            && let Ok(graph) = serde_json::from_value::<BusinessGraphData>(row.graph_json)
        {
            tx.commit().await?;
            return Ok(BusinessGraphSnapshot {
                id: row.id,
                tenant_id: row.tenant_id,
                branch_id: row.branch_id,
                scope_key: row.scope_key,
                version: row.version,
                node_count: row.node_count,
                edge_count: row.edge_count,
                generated_at: row.generated_at,
                expires_at: row.expires_at,
                prompt_summary: row.prompt_summary,
                graph,
            });
        }
    }

    // 1. Perfil del negocio
    let (tenant_name, business_name, iva_responsible): (String, Option<String>, bool) =
        sqlx::query_as(
            "select name, business_name, coalesce(iva_responsible, false)
               from public.tenants
              where id = $1",
        )
        .bind(scope.tenant)
        .fetch_optional(&mut *tx)
        .await?
        .unwrap_or_else(|| ("Negocio".to_string(), None, false));

    let active_products_count: i64 = sqlx::query_scalar(
        "select count(*)::bigint from public.products
          where tenant_id = $1 and active = true and archived_at is null",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;

    let active_suppliers_count: i64 = sqlx::query_scalar(
        "select count(*)::bigint from public.suppliers
          where tenant_id = $1 and active = true and archived_at is null
            and ($2::uuid is null or branch_id is null or branch_id = $2)",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_one(&mut *tx)
    .await?;

    let active_customers_count: i64 = sqlx::query_scalar(
        "select count(*)::bigint from public.customers
          where tenant_id = $1 and archived_at is null",
    )
    .bind(scope.tenant)
    .fetch_one(&mut *tx)
    .await?;

    let uses_delivery: bool = sqlx::query_scalar(
        "select exists(
            select 1 from public.delivery_settings
             where tenant_id = $1 and enabled = true
               and ($2::uuid is null or branch_id = $2)
         )",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_one(&mut *tx)
    .await?;

    let uses_fiscal: bool = sqlx::query_scalar(
        "select exists(
            select 1 from public.fiscal_settings
             where tenant_id = $1 and enabled = true
               and ($2::uuid is null or branch_id = $2)
         )",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_one(&mut *tx)
    .await?;

    // 2. Sedes, cajas, mesas y zonas
    let branch_rows: Vec<(Uuid, String, String, String, i64, i64)> = sqlx::query_as(
        "select b.id, b.name, coalesce(b.code, ''), b.timezone,
                (select count(*)::bigint from public.cash_registers cr
                  where cr.tenant_id = b.tenant_id and cr.branch_id = b.id and cr.active = true),
                (select count(*)::bigint from public.restaurant_tables rt
                  where rt.tenant_id = b.tenant_id and rt.branch_id = b.id and rt.active = true)
           from public.branches b
          where b.tenant_id = $1
            and ($2::uuid is null or b.id = $2)
          order by b.created_at asc
          limit 20",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let zone_rows: Vec<(Uuid, String)> = sqlx::query_as(
        "select branch_id, name from public.salon_zones
          where tenant_id = $1
            and ($2::uuid is null or branch_id = $2)
          order by name asc",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let mut zones_by_branch: HashMap<Uuid, Vec<String>> = HashMap::new();
    for (bid, zname) in zone_rows {
        zones_by_branch.entry(bid).or_default().push(zname);
    }

    let mut branches = Vec::with_capacity(branch_rows.len());
    let mut total_tables: i64 = 0;
    for (id, name, code, timezone, registers_count, tables_count) in branch_rows {
        total_tables += tables_count;
        branches.push(BranchNode {
            id,
            name,
            code,
            timezone,
            registers_count,
            tables_count,
            zones: zones_by_branch.remove(&id).unwrap_or_default(),
        });
    }

    let uses_tables = total_tables > 0;

    // 3. Categorías y productos más representativos (ordenados por unidades vendidas 30d o catálogo)
    let cat_rows: Vec<(String, i64, Vec<String>)> = sqlx::query_as(
        "with prod_sales as (
            select oi.product_id, coalesce(sum(oi.qty), 0) as sold_30d
              from public.order_items oi
              join public.orders o on o.id = oi.order_id and o.tenant_id = oi.tenant_id
             where o.tenant_id = $1
               and ($2::uuid is null or o.branch_id = $2)
               and o.status_id in (public.tipo_id('ORD','COBRADA'), public.tipo_id('ORD','CERRADA'))
               and o.created_at >= now() - interval '30 days'
             group by oi.product_id
         ),
         cat_prods as (
            select pc.name as cat_name,
                   p.name as prod_name,
                   coalesce(ps.sold_30d, 0) as sold_30d,
                   row_number() over (partition by pc.name order by coalesce(ps.sold_30d, 0) desc, p.name asc) as rn
              from public.branch_products bp
              join public.product_categories pc on pc.id = bp.category_id and pc.tenant_id = bp.tenant_id
              join public.products p on p.id = bp.product_id and p.tenant_id = bp.tenant_id
              left join prod_sales ps on ps.product_id = p.id
             where bp.tenant_id = $1
               and ($2::uuid is null or bp.branch_id = $2)
               and pc.active = true
               and p.active = true
               and p.archived_at is null
             group by pc.name, p.id, p.name, ps.sold_30d
         )
         select cat_name,
                count(*)::bigint as product_count,
                coalesce(
                  array_agg(prod_name order by rn asc) filter (where rn <= 5),
                  array[]::text[]
                ) as top_products
           from cat_prods
          group by cat_name
          order by product_count desc, cat_name asc
          limit 20",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let categories: Vec<CategoryNode> = cat_rows
        .into_iter()
        .map(|(name, product_count, top_products)| CategoryNode {
            name,
            product_count,
            top_products,
        })
        .collect();

    // 4. Relación Proveedor -> Productos que surte (últimos 180 días)
    let sup_rows: Vec<SupplierRow> = sqlx::query_as(
        "with sup_prods as (
            select pr.supplier_id,
                   p.name as prod_name,
                   count(*) as freq,
                   row_number() over (partition by pr.supplier_id order by count(*) desc, p.name asc) as rn
              from public.purchase_receipts pr
              join public.purchase_receipt_items pri
                on pri.purchase_receipt_id = pr.id and pri.tenant_id = pr.tenant_id
              join public.products p
                on p.id = pri.product_id and p.tenant_id = pr.tenant_id
             where pr.tenant_id = $1
               and ($2::uuid is null or pr.branch_id = $2)
               and pr.status_id in (public.tipo_id('PUR','RECIBIDA'), public.tipo_id('PUR','PARCIAL'))
               and pr.created_at >= now() - interval '180 days'
             group by pr.supplier_id, p.name
         )
         select s.name,
                s.category,
                s.delivery_days,
                coalesce(
                  array_agg(sp.prod_name order by sp.rn asc) filter (where sp.rn <= 6),
                  array[]::text[]
                ) as products_supplied
           from public.suppliers s
           left join sup_prods sp on sp.supplier_id = s.id
          where s.tenant_id = $1
            and s.active = true
            and s.archived_at is null
            and ($2::uuid is null or s.branch_id is null or s.branch_id = $2)
          group by s.id, s.name, s.category, s.delivery_days
          order by cardinality(coalesce(array_agg(sp.prod_name) filter (where sp.rn <= 6), array[]::text[])) desc,
                   s.name asc
          limit 20",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let suppliers: Vec<SupplierEdge> = sup_rows
        .into_iter()
        .map(|row| SupplierEdge {
            name: row.name,
            category: row.category,
            delivery_days: row.delivery_days,
            products_supplied: row.products_supplied,
        })
        .collect();

    // 5. Afinidades de canasta (Producto A <-> Producto B comprados en el mismo ticket, 90d)
    let aff_rows: Vec<(String, String, i64)> = sqlx::query_as(
        "with recent_items as (
            select distinct oi.order_id, oi.product_id, p.name
              from public.order_items oi
              join public.orders o on o.id = oi.order_id and o.tenant_id = oi.tenant_id
              join public.products p on p.id = oi.product_id and p.tenant_id = oi.tenant_id
             where o.tenant_id = $1
               and ($2::uuid is null or o.branch_id = $2)
               and o.status_id in (public.tipo_id('ORD','COBRADA'), public.tipo_id('ORD','CERRADA'))
               and o.created_at >= now() - interval '90 days'
               and oi.product_id is not null
         )
         select a.name, b.name, count(*)::bigint as co_occurrences
           from recent_items a
           join recent_items b
             on a.order_id = b.order_id
            and a.product_id < b.product_id
          group by a.name, b.name
         having count(*) >= 2
          order by co_occurrences desc, a.name asc
          limit 15",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let affinities: Vec<ProductAffinityEdge> = aff_rows
        .into_iter()
        .map(
            |(product_a, product_b, co_occurrences)| ProductAffinityEdge {
                product_a,
                product_b,
                co_occurrences,
            },
        )
        .collect();

    // 6. Ventanas horarias pico (hora de Colombia, últimos 90 días)
    let peak_rows: Vec<(i32, i32, i64)> = sqlx::query_as(
        "select extract(isodow from (o.created_at at time zone 'America/Bogota'))::int as dow,
                extract(hour from (o.created_at at time zone 'America/Bogota'))::int as hr,
                count(*)::bigint as order_count
           from public.orders o
          where o.tenant_id = $1
            and ($2::uuid is null or o.branch_id = $2)
            and o.status_id in (public.tipo_id('ORD','COBRADA'), public.tipo_id('ORD','CERRADA'))
            and o.created_at >= now() - interval '90 days'
          group by dow, hr
          order by order_count desc
          limit 8",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let peak_windows: Vec<PeakWindowNode> = peak_rows
        .into_iter()
        .map(|(dow, hour, order_count)| PeakWindowNode {
            day_of_week: day_name_es(dow).to_string(),
            hour,
            order_count,
        })
        .collect();

    // 7. Clientes frecuentes / con cartera abierta (solo nombre y conteos, sin PII sensible)
    let cust_rows: Vec<(String, i64, i64)> = sqlx::query_as(
        "with ord_counts as (
            select o.customer_id, count(*)::bigint as orders_90d
              from public.orders o
             where o.tenant_id = $1
               and ($2::uuid is null or o.branch_id = $2)
               and o.customer_id is not null
               and o.status_id in (public.tipo_id('ORD','COBRADA'), public.tipo_id('ORD','CERRADA'))
               and o.created_at >= now() - interval '90 days'
             group by o.customer_id
         ),
         rec_counts as (
            select r.customer_id, count(*)::bigint as open_rec
              from public.receivables r
             where r.tenant_id = $1
               and ($2::uuid is null or r.branch_id = $2)
               and r.amount_total > r.amount_paid
               and r.status not in ('PAID', 'WRITTEN_OFF', 'CANCELLED')
             group by r.customer_id
         )
         select c.name,
                coalesce(oc.orders_90d, 0)::bigint,
                coalesce(rc.open_rec, 0)::bigint
           from public.customers c
           left join ord_counts oc on oc.customer_id = c.id
           left join rec_counts rc on rc.customer_id = c.id
          where c.tenant_id = $1
            and c.archived_at is null
            and (coalesce(oc.orders_90d, 0) > 0 or coalesce(rc.open_rec, 0) > 0)
          order by coalesce(oc.orders_90d, 0) desc, coalesce(rc.open_rec, 0) desc, c.name asc
          limit 15",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .fetch_all(&mut *tx)
    .await?;

    let top_customers: Vec<CustomerNode> = cust_rows
        .into_iter()
        .map(|(name, orders_90d, open_receivables_count)| CustomerNode {
            name,
            orders_90d,
            open_receivables_count,
        })
        .collect();

    let graph = BusinessGraphData {
        profile: BusinessProfileNode {
            tenant_name,
            business_name,
            iva_responsible,
            uses_tables,
            uses_delivery,
            uses_fiscal,
            active_products_count,
            active_suppliers_count,
            active_customers_count,
        },
        branches,
        categories,
        suppliers,
        affinities,
        peak_windows,
        top_customers,
    };

    let node_count = (1
        + graph.branches.len()
        + graph.categories.len()
        + graph.suppliers.len()
        + graph.top_customers.len()) as i32;
    let supplier_edges: usize = graph
        .suppliers
        .iter()
        .map(|s| s.products_supplied.len())
        .sum();
    let category_edges: usize = graph.categories.iter().map(|c| c.top_products.len()).sum();
    let edge_count = (supplier_edges + category_edges + graph.affinities.len()) as i32;

    let prompt_summary = render_prompt_summary(&graph);
    let graph_json = serde_json::to_value(&graph)
        .map_err(|e| ApiError::Internal(anyhow::anyhow!("serialize business graph: {e}")))?;

    let saved: CachedGraphRow = sqlx::query_as(
        "insert into public.nexi_business_graphs
            (tenant_id, branch_id, scope_key, version, graph_json, prompt_summary,
             node_count, edge_count, generated_at, expires_at)
         values ($1, $2, $3, 1, $4, $5, $6, $7, now(), now() + interval '6 hours')
         on conflict (tenant_id, scope_key) do update
            set branch_id = excluded.branch_id,
                version = public.nexi_business_graphs.version + 1,
                graph_json = excluded.graph_json,
                prompt_summary = excluded.prompt_summary,
                node_count = excluded.node_count,
                edge_count = excluded.edge_count,
                generated_at = excluded.generated_at,
                expires_at = excluded.expires_at
         returning id, tenant_id, branch_id, scope_key, version, graph_json,
                   prompt_summary, node_count, edge_count, generated_at, expires_at",
    )
    .bind(scope.tenant)
    .bind(effective_branch)
    .bind(&scope_key)
    .bind(&graph_json)
    .bind(&prompt_summary)
    .bind(node_count)
    .bind(edge_count)
    .fetch_one(&mut *tx)
    .await?;

    tx.commit().await?;

    Ok(BusinessGraphSnapshot {
        id: saved.id,
        tenant_id: saved.tenant_id,
        branch_id: saved.branch_id,
        scope_key: saved.scope_key,
        version: saved.version,
        node_count: saved.node_count,
        edge_count: saved.edge_count,
        generated_at: saved.generated_at,
        expires_at: saved.expires_at,
        prompt_summary: saved.prompt_summary,
        graph,
    })
}
