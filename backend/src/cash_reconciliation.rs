//! Herramienta de conciliación financiera de solo lectura entre Caja,
//! Compras, Gastos y Cuentas por pagar.
//!
//! Nunca modifica registros históricos: solo detecta y reporta inconsistencias
//! para auditoría y reparación controlada.

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::auth::Claims;
use crate::error::{ApiError, DomainError};
use crate::tenancy::{self, Scope};

type Tx<'a> = Transaction<'a, Postgres>;

#[derive(Debug, Deserialize)]
pub struct ReconciliationQuery {
    pub branch_id: Option<Uuid>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationIssue {
    pub code: String,
    pub severity: String,
    pub entity_type: String,
    pub entity_id: Uuid,
    pub detail: String,
    pub expected: Option<Decimal>,
    pub actual: Option<Decimal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconciliationReport {
    pub checked_at: DateTime<Utc>,
    pub branch_id: Option<Uuid>,
    pub consistent: bool,
    pub total_issues: usize,
    pub issues: Vec<ReconciliationIssue>,
}

pub async fn reconcile(
    pool: &PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
) -> Result<ReconciliationReport, ApiError> {
    let (scope, mut tx) = if let Some(bid) = branch_id {
        tenancy::begin_in_branch(pool, claims, bid).await?
    } else {
        tenancy::begin(pool, claims).await?
    };
    let report = reconcile_tx(&mut tx, &scope, branch_id).await?;
    tx.commit().await?;
    Ok(report)
}

pub async fn reconcile_tx(
    tx: &mut Tx<'_>,
    scope: &Scope,
    branch_id: Option<Uuid>,
) -> Result<ReconciliationReport, ApiError> {
    let allowed = scope.is_admin()
        || scope.has_permission("reports:read")
        || scope.has_permission("cash:see_expected");
    if !allowed {
        return Err(ApiError::Domain(DomainError::Forbidden));
    }

    let mut issues = Vec::new();

    // 1. Pagos en efectivo sin movimiento de caja vinculado o sin sesión de caja.
    let missing_movs: Vec<(Uuid, Decimal)> = sqlx::query_as(
        r#"
        select pp.id, pp.amount
          from payable_payments pp
          join payables p on p.id = pp.payable_id and p.tenant_id = pp.tenant_id
          left join cash_movements m on m.id = pp.cash_movement_id and m.tenant_id = pp.tenant_id
         where pp.tenant_id = $1
           and ($2::uuid is null or p.branch_id = $2)
           and pp.method = 'EFECTIVO'
           and (pp.cash_session_id is null or m.id is null)
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for (payment_id, amount) in missing_movs {
        issues.push(ReconciliationIssue {
            code: "CASH_PAYMENT_WITHOUT_MOVEMENT".into(),
            severity: "HIGH".into(),
            entity_type: "payable_payments".into(),
            entity_id: payment_id,
            detail: "Pago en EFECTIVO sin turno de caja o sin movimiento de caja asociado".into(),
            expected: Some(amount),
            actual: Some(Decimal::ZERO),
        });
    }

    // 2. Movimientos duplicados para el mismo pago CxP.
    let dup_movs: Vec<(Uuid, i64)> = sqlx::query_as(
        r#"
        select m.ref_id, count(*) as cnt
          from cash_movements m
         where m.tenant_id = $1
           and ($2::uuid is null or m.branch_id = $2)
           and m.ref_type = 'PAYABLE_PAYMENT'
           and m.ref_id is not null
         group by m.ref_id
        having count(*) > 1
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for (ref_id, cnt) in dup_movs {
        issues.push(ReconciliationIssue {
            code: "DUPLICATE_CASH_MOVEMENT".into(),
            severity: "HIGH".into(),
            entity_type: "payable_payments".into(),
            entity_id: ref_id,
            detail: format!("Se detectaron {cnt} movimientos de caja para el mismo pago"),
            expected: Some(Decimal::ONE),
            actual: Some(Decimal::from(cnt)),
        });
    }

    // 3. Egresos obligatorios (PAGO_PROVEEDOR, GASTO, DEVOLUCION) sin documento asociado.
    let orphan_outflows: Vec<(Uuid, String, Decimal)> = sqlx::query_as(
        r#"
        select m.id, t.tima_codigo, m.amount
          from cash_movements m
          join tbl_tipos_maestra t on t.tima_id = m.kind_id
         where m.tenant_id = $1
           and ($2::uuid is null or m.branch_id = $2)
           and t.tima_codigo in ('PAGO_PROVEEDOR', 'GASTO', 'DEVOLUCION')
           and m.ref_id is null
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for (mov_id, kind, amount) in orphan_outflows {
        issues.push(ReconciliationIssue {
            code: "OUTFLOW_WITHOUT_DOCUMENT".into(),
            severity: "MEDIUM".into(),
            entity_type: "cash_movements".into(),
            entity_id: mov_id,
            detail: format!("Movimiento de caja {kind} sin documento de referencia (ref_id)"),
            expected: None,
            actual: Some(amount),
        });
    }

    // 4 & 7. Obligaciones con saldo/estado inconsistente o pagos superiores al total.
    #[derive(sqlx::FromRow)]
    struct PayableCheckRow {
        id: Uuid,
        amount_total: Decimal,
        amount_paid: Decimal,
        status: String,
        sum_payments: Decimal,
    }

    let payable_checks = sqlx::query_as::<_, PayableCheckRow>(
        r#"
        select
            p.id,
            p.amount_total,
            p.amount_paid,
            p.status,
            coalesce(sum(pp.amount), 0) as sum_payments
          from payables p
          left join payable_payments pp on pp.payable_id = p.id and pp.tenant_id = p.tenant_id
         where p.tenant_id = $1
           and ($2::uuid is null or p.branch_id = $2)
         group by p.id, p.amount_total, p.amount_paid, p.status
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for row in payable_checks {
        if row.sum_payments > row.amount_total || row.amount_paid > row.amount_total {
            issues.push(ReconciliationIssue {
                code: "PAYABLE_OVERPAID".into(),
                severity: "HIGH".into(),
                entity_type: "payables".into(),
                entity_id: row.id,
                detail: "La suma de pagos supera el monto total de la obligación".into(),
                expected: Some(row.amount_total),
                actual: Some(row.sum_payments.max(row.amount_paid)),
            });
        }
        let expected_status = if row.status == "CASTIGADA" {
            "CASTIGADA"
        } else if row.sum_payments >= row.amount_total && row.amount_total > Decimal::ZERO {
            "PAGADA"
        } else if row.sum_payments > Decimal::ZERO {
            "PARCIAL"
        } else {
            "ABIERTA"
        };
        if row.amount_paid != row.sum_payments || row.status != expected_status {
            issues.push(ReconciliationIssue {
                code: "PAYABLE_BALANCE_INCONSISTENT".into(),
                severity: "HIGH".into(),
                entity_type: "payables".into(),
                entity_id: row.id,
                detail: format!(
                    "Obligación desfasada: status={}, esperado={}, amount_paid={}, suma_pagos={}",
                    row.status, expected_status, row.amount_paid, row.sum_payments
                ),
                expected: Some(row.sum_payments),
                actual: Some(row.amount_paid),
            });
        }
    }

    // 5. Movimientos o pagos asociados a turnos de otra sucursal.
    let wrong_branch_movs: Vec<(Uuid, Decimal)> = sqlx::query_as(
        r#"
        select m.id, m.amount
          from cash_movements m
          join cash_sessions s on s.id = m.cash_session_id and s.tenant_id = m.tenant_id
         where m.tenant_id = $1
           and ($2::uuid is null or m.branch_id = $2 or s.branch_id = $2)
           and m.branch_id <> s.branch_id
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for (mov_id, amount) in wrong_branch_movs {
        issues.push(ReconciliationIssue {
            code: "MOVEMENT_WRONG_BRANCH_SESSION".into(),
            severity: "HIGH".into(),
            entity_type: "cash_movements".into(),
            entity_id: mov_id,
            detail: "Movimiento de caja asociado a un turno de otra sucursal".into(),
            expected: None,
            actual: Some(amount),
        });
    }

    let wrong_branch_pay: Vec<(Uuid, Decimal)> = sqlx::query_as(
        r#"
        select pp.id, pp.amount
          from payable_payments pp
          join payables p on p.id = pp.payable_id and p.tenant_id = pp.tenant_id
          join cash_sessions s on s.id = pp.cash_session_id and s.tenant_id = pp.tenant_id
         where pp.tenant_id = $1
           and ($2::uuid is null or p.branch_id = $2 or s.branch_id = $2)
           and p.branch_id <> s.branch_id
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for (pay_id, amount) in wrong_branch_pay {
        issues.push(ReconciliationIssue {
            code: "MOVEMENT_WRONG_BRANCH_SESSION".into(),
            severity: "HIGH".into(),
            entity_type: "payable_payments".into(),
            entity_id: pay_id,
            detail: "Pago de CxP asociado a un turno de caja de otra sucursal".into(),
            expected: None,
            actual: Some(amount),
        });
    }

    // 6. Diferencia entre efectivo calculado (fórmula canónica) y expected_cash registrado en turnos cerrados.
    #[derive(sqlx::FromRow)]
    struct SessionDriftRow {
        id: Uuid,
        recorded_expected: Decimal,
        computed_expected: Decimal,
    }

    let drift_rows = sqlx::query_as::<_, SessionDriftRow>(
        r#"
        select
            s.id,
            s.expected_cash as recorded_expected,
            (
              s.opening_amount
              + coalesce((
                  select sum(p.amount)
                    from payments p
                    join tbl_tipos_maestra tm on tm.tima_id = p.method_id
                    join orders o on o.id = p.order_id
                   where p.cash_session_id = s.id
                     and tm.tima_codigo = 'EFECTIVO'
                     and o.status_id != public.tipo_id('ORD', 'CANCELADA')
                ), 0)
              + coalesce((
                  select sum(m.amount)
                    from cash_movements m
                    join tbl_tipos_maestra tm on tm.tima_id = m.kind_id
                   where m.cash_session_id = s.id
                     and tm.tima_codigo in ('INGRESO','ABONO_CARTERA','ABONO_SEPARADO','RECARGA_SALDO')
                ), 0)
              - coalesce((
                  select sum(m.amount)
                    from cash_movements m
                    join tbl_tipos_maestra tm on tm.tima_id = m.kind_id
                   where m.cash_session_id = s.id
                     and tm.tima_codigo in ('RETIRO','DEVOLUCION','PROPINA_PAGADA','PAGO_PROVEEDOR','GASTO')
                ), 0)
            ) as computed_expected
          from cash_sessions s
         where s.tenant_id = $1
           and ($2::uuid is null or s.branch_id = $2)
           and s.closed_at is not null
           and s.expected_cash is not null
        "#,
    )
    .bind(scope.tenant)
    .bind(branch_id)
    .fetch_all(&mut **tx)
    .await?;

    for row in drift_rows {
        if crate::money::money(row.recorded_expected) != crate::money::money(row.computed_expected)
        {
            issues.push(ReconciliationIssue {
                code: "SESSION_EXPECTED_CASH_MISMATCH".into(),
                severity: "HIGH".into(),
                entity_type: "cash_sessions".into(),
                entity_id: row.id,
                detail: "Diferencia entre el efectivo esperado registrado en cierre y el calculado por movimientos".into(),
                expected: Some(crate::money::money(row.computed_expected)),
                actual: Some(crate::money::money(row.recorded_expected)),
            });
        }
    }

    let total_issues = issues.len();
    Ok(ReconciliationReport {
        checked_at: Utc::now(),
        branch_id,
        consistent: total_issues == 0,
        total_issues,
        issues,
    })
}
