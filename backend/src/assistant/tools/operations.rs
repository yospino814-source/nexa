//! Consultas operativas de solo lectura para NEXI.

use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::{ToolExecOutcome, map_api_error, parse_range};
use crate::auth::Claims;
use crate::error::ApiError;
use crate::tenancy::{self, Scope};

type Tx<'a> = Transaction<'a, Postgres>;

fn ok(specialist: &'static str, value: Value) -> ToolExecOutcome {
    ToolExecOutcome {
        output_json: value.to_string(),
        specialist,
        status: "OK",
        error_code: None,
    }
}

fn invalid_date(specialist: &'static str, message: String) -> ToolExecOutcome {
    ToolExecOutcome {
        output_json: json!({"error": message}).to_string(),
        specialist,
        status: "VALIDATION_ERROR",
        error_code: Some("INVALID_DATE"),
    }
}

async fn begin<'a>(
    pool: &'a PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    permission: &str,
) -> Result<(Scope, Tx<'a>), ApiError> {
    let (scope, tx) = match branch_id {
        Some(id) => tenancy::begin_in_branch(pool, claims, id).await?,
        None => tenancy::begin(pool, claims).await?,
    };
    scope.require_permission(permission)?;
    Ok((scope, tx))
}

fn period(
    input: &Value,
    specialist: &'static str,
) -> Result<(NaiveDate, NaiveDate), ToolExecOutcome> {
    let (from, to) = parse_range(input).map_err(|e| invalid_date(specialist, e))?;
    let today = crate::assistant::context::today_colombia();
    let from = from.unwrap_or(today);
    let to = to.unwrap_or(from);
    if to < from || (to - from).num_days() > 365 {
        return Err(invalid_date(
            specialist,
            "El período debe ser válido y de máximo 365 días.".into(),
        ));
    }
    Ok((from, to))
}

pub async fn estado_caja_actual(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    _input: &Value,
) -> ToolExecOutcome {
    const S: &str = "caja";
    async fn run(
        pool: &PgPool,
        claims: &Claims,
        branch_id: Option<Uuid>,
    ) -> Result<Value, ApiError> {
        let (scope, mut tx) = match branch_id {
            Some(id) => tenancy::begin_in_branch(pool, claims, id).await?,
            None => tenancy::begin(pool, claims).await?,
        };
        scope.require_any(&["cash:see_expected", "reports:read"])?;
        let rows: Vec<(Uuid,)> = sqlx::query_as(
            "select id from public.cash_sessions where tenant_id = $1
             and ($2::uuid is null or branch_id = $2) and closed_at is null
             order by opened_at desc limit 25",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .fetch_all(&mut *tx)
        .await?;
        let mut sessions = Vec::with_capacity(rows.len());
        for (id,) in rows {
            let s = crate::cash::summary_tx(&mut tx, id).await?;
            sessions.push(json!({"sesion_id": id, "sede_id": s.session.branch_id,
                "caja": s.session.register_name, "abierta_desde": s.session.opened_at,
                "base_inicial": s.session.opening_amount,
                "ingresos_turno": s.cash_in, "egresos_turno": s.cash_out,
                "ventas_efectivo": s.by_method.iter().filter(|m| m.method == "EFECTIVO")
                    .map(|m| m.amount).sum::<Decimal>(),
                "saldo_actual": s.expected_cash}));
        }
        tx.commit().await?;
        Ok(json!({"sesiones_abiertas": sessions}))
    }
    match run(pool, claims, branch_id).await {
        Ok(v) => ok(S, v),
        Err(e) => map_api_error(&e, S),
    }
}

pub async fn cartera_y_clientes(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    input: &Value,
) -> ToolExecOutcome {
    const S: &str = "clientes";
    let (from, to) = match period(input, S) {
        Ok(v) => v,
        Err(e) => return e,
    };
    async fn run(
        pool: &PgPool,
        claims: &Claims,
        branch_id: Option<Uuid>,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Value, ApiError> {
        let (scope, mut tx) = begin(pool, claims, branch_id, "reports:read").await?;
        let (open_count, open_balance, overdue_count, overdue_balance): (
            i64,
            Decimal,
            i64,
            Decimal,
        ) = sqlx::query_as(
            "select count(*)::bigint, coalesce(sum(amount_total - amount_paid),0),
              count(*) filter (where due_date < $3)::bigint,
              coalesce(sum(amount_total - amount_paid) filter (where due_date < $3),0)
              from public.receivables where tenant_id = $1 and ($2::uuid is null or branch_id = $2)
              and status in ('ABIERTA','PARCIAL') and amount_total > amount_paid",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .bind(crate::assistant::context::today_colombia())
        .fetch_one(&mut *tx)
        .await?;
        let top: Vec<(String, Decimal, i64, Decimal)> = sqlx::query_as(
            "with debt as (select customer_id, sum(amount_total - amount_paid) balance
                 from public.receivables where tenant_id = $1 and ($2::uuid is null or branch_id = $2)
                 and status in ('ABIERTA','PARCIAL') and amount_total > amount_paid group by customer_id),
              purchases as (select customer_id, count(*)::bigint orders, sum(total_amount) total
                 from public.orders where tenant_id = $1 and ($2::uuid is null or branch_id = $2)
                 and customer_id is not null and status_id in
                   (public.tipo_id('ORD','COBRADA'), public.tipo_id('ORD','CERRADA'))
                 and (created_at at time zone 'America/Bogota')::date between $3 and $4
                 group by customer_id)
              select c.name, coalesce(d.balance,0), coalesce(p.orders,0)::bigint, coalesce(p.total,0)
              from public.customers c left join debt d on d.customer_id = c.id
              left join purchases p on p.customer_id = c.id
              where c.tenant_id = $1 and (d.customer_id is not null or p.customer_id is not null)
              order by coalesce(d.balance,0) desc, coalesce(p.total,0) desc, c.name limit 25")
            .bind(scope.tenant).bind(scope.branch).bind(from).bind(to).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        Ok(
            json!({"desde":from,"hasta":to,"cuentas_abiertas":open_count,
            "saldo_abierto":open_balance,"cuentas_vencidas":overdue_count,
            "saldo_vencido":overdue_balance,"clientes":top.iter().map(|(name,balance,orders,total)|
                json!({"nombre":name,"saldo":balance,"compras":orders,"total_compras":total}))
                .collect::<Vec<_>>() }),
        )
    }
    match run(pool, claims, branch_id, from, to).await {
        Ok(v) => ok(S, v),
        Err(e) => map_api_error(&e, S),
    }
}

pub async fn resumen_domicilios(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    _input: &Value,
) -> ToolExecOutcome {
    const S: &str = "domicilios";
    async fn run(
        pool: &PgPool,
        claims: &Claims,
        branch_id: Option<Uuid>,
    ) -> Result<Value, ApiError> {
        let (scope, mut tx) = begin(pool, claims, branch_id, "delivery:read").await?;
        let today = crate::assistant::context::today_colombia();
        let states: Vec<(String, i64)> = sqlx::query_as(
            "select status, count(*)::bigint from public.delivery_jobs
             where tenant_id = $1 and ($2::uuid is null or branch_id = $2)
               and (created_at at time zone 'America/Bogota')::date = $3
             group by status order by status",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .bind(today)
        .fetch_all(&mut *tx)
        .await?;
        let delayed: i64 = sqlx::query_scalar(
            "select count(*)::bigint from public.delivery_jobs where tenant_id = $1
             and ($2::uuid is null or branch_id = $2)
             and status not in ('DELIVERED','CANCELLED','RETURNED_TO_STORE','DELIVERY_FAILED')
             and (created_at at time zone 'America/Bogota')::date = $3
             and created_at < now() - interval '60 minutes'",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .bind(today)
        .fetch_one(&mut *tx)
        .await?;
        let (cod_expected, cod_collected): (Decimal, Decimal) = sqlx::query_as(
            "select coalesce(sum(j.cod_expected),0),
              coalesce(sum((select coalesce(sum(case when m.movement_type = 'CHANGE_GIVEN' then -m.amount else m.amount end),0) from public.delivery_cash_movements m
                where m.tenant_id = j.tenant_id and m.delivery_job_id = j.id
                and m.movement_type in ('COLLECTED_FROM_CUSTOMER','CHANGE_GIVEN'))),0)
             from public.delivery_jobs j where j.tenant_id = $1
               and ($2::uuid is null or j.branch_id = $2)
               and (j.created_at at time zone 'America/Bogota')::date = $3",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .bind(today)
        .fetch_one(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(
            json!({"fecha":today,"por_estado":states.iter().map(|(s,n)|json!({"estado":s,"cantidad":n}))
            .collect::<Vec<_>>(),"entregas_demoradas":delayed,
            "recaudo_contra_entrega_esperado":cod_expected,
            "recaudo_contra_entrega_cobrado":cod_collected}),
        )
    }
    match run(pool, claims, branch_id).await {
        Ok(v) => ok(S, v),
        Err(e) => map_api_error(&e, S),
    }
}

pub async fn estado_facturacion_dian(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    input: &Value,
) -> ToolExecOutcome {
    const S: &str = "facturacion";
    let (from, to) = match period(input, S) {
        Ok(v) => v,
        Err(e) => return e,
    };
    async fn run(
        pool: &PgPool,
        claims: &Claims,
        branch_id: Option<Uuid>,
        from: NaiveDate,
        to: NaiveDate,
    ) -> Result<Value, ApiError> {
        let (scope, mut tx) = begin(pool, claims, branch_id, "reports:read").await?;
        let counts: Vec<(String, i64)> = sqlx::query_as(
            "select tm.tima_codigo, count(*)::bigint from public.fiscal_documents d
             join public.tbl_tipos_maestra tm on tm.tima_id = d.status_id
             where d.tenant_id = $1 and ($2::uuid is null or d.branch_id = $2)
               and (d.created_at at time zone 'America/Bogota')::date between $3 and $4
               and tm.tima_codigo in ('PENDIENTE','ENVIADO','ACEPTADO','RECHAZADO')
             group by tm.tima_codigo",
        )
        .bind(scope.tenant)
        .bind(scope.branch)
        .bind(from)
        .bind(to)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        let count = |status: &str| {
            counts
                .iter()
                .find(|(s, _)| s == status)
                .map_or(0, |(_, n)| *n)
        };
        Ok(
            json!({"desde":from,"hasta":to,"PENDIENTE":count("PENDIENTE"),
            "ENVIADO":count("ENVIADO"),"ACEPTADO":count("ACEPTADO"),"RECHAZADO":count("RECHAZADO")}),
        )
    }
    match run(pool, claims, branch_id, from, to).await {
        Ok(v) => ok(S, v),
        Err(e) => map_api_error(&e, S),
    }
}

pub async fn flota_y_zonas(pool: &PgPool, claims: &Claims, branch: Option<Uuid>) -> ToolExecOutcome {
    const S: &str = "operaciones";
    let result: Result<Value, ApiError> = async {
        let id = branch.ok_or_else(|| crate::error::validation("Selecciona una sede"))?;
        let (_, mut tx) = begin(pool, claims, Some(id), "delivery:read").await?;
        let data = sqlx::query_scalar::<_, Value>(
            "select jsonb_build_object(
                'domiciliarios', coalesce((select jsonb_agg(jsonb_build_object(
                    'nombre', c.display_name, 'vehiculo', c.vehicle_type, 'turno', s.status) order by c.display_name)
                    from public.delivery_couriers c left join public.delivery_courier_shifts s
                    on s.courier_id=c.id and s.branch_id=$1 and s.status in ('ACTIVE','PAUSED')
                    where c.active and (cardinality(c.allowed_branch_ids)=0 or $1=any(c.allowed_branch_ids))), '[]'),
                'zonas', coalesce((select jsonb_agg(jsonb_build_object(
                    'zona', name, 'tarifa', fee, 'barrios', neighborhoods, 'gratis_desde', free_from) order by name)
                    from public.delivery_zones where branch_id=$1 and active), '[]'))"
        ).bind(id).fetch_one(&mut *tx).await?;
        tx.commit().await?;
        Ok(data)
    }.await;
    match result {
        Ok(data) => ok(S, data),
        Err(e) => map_api_error(&e, S),
    }
}
