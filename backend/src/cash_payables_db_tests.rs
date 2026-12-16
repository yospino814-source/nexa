//! Batería completa de pruebas de integración PostgreSQL y concurrencia
//! para la integridad financiera entre Caja, Compras, Gastos y Cuentas por pagar
//! (Escenarios 01 al 32 + Conciliación de solo lectura).

use std::str::FromStr;

use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::auth::Claims;
use crate::cash::CashMovementKind;
use crate::error::{ApiError, DomainError};
use crate::expenses::CreateExpenseRequest;
use crate::payables::{CreatePayablePaymentRequest, WriteOffPayableRequest};
use crate::{cash, cash_reconciliation, expenses, payables, tenancy, test_support as ts};

fn dec(s: &str) -> Decimal {
    Decimal::from_str(s).expect("decimal valido")
}

fn error_code(err: &ApiError) -> Option<String> {
    match err {
        ApiError::Domain(DomainError::Coded { code, .. }) => Some((*code).to_string()),
        _ => None,
    }
}

async fn default_register(admin: &PgPool, branch: Uuid) -> Uuid {
    sqlx::query_scalar(
        "select id from cash_registers where branch_id = $1 order by created_at asc limit 1",
    )
    .bind(branch)
    .fetch_one(admin)
    .await
    .expect("default register")
}

async fn seed_register(admin: &PgPool, tenant: Uuid, branch: Uuid, code: &str, name: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into cash_registers (tenant_id, branch_id, code, name, active)
         values ($1, $2, $3, $4, true) returning id",
    )
    .bind(tenant)
    .bind(branch)
    .bind(code)
    .bind(name)
    .fetch_one(admin)
    .await
    .expect("seed register")
}

async fn seed_supplier(admin: &PgPool, tenant: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into suppliers (tenant_id, name, tax_id, dv)
         values ($1, $2, '900123456', '8') returning id",
    )
    .bind(tenant)
    .bind(name)
    .fetch_one(admin)
    .await
    .expect("seed supplier")
}

async fn seed_payable(
    admin: &PgPool,
    tenant: Uuid,
    branch: Uuid,
    supplier: Option<Uuid>,
    source_type: &str,
    amount_total: Decimal,
) -> Uuid {
    sqlx::query_scalar(
        "insert into payables (
            id, tenant_id, branch_id, supplier_id, source_type, source_id,
            amount_total, amount_paid, status, due_date
         ) values (
            gen_random_uuid(), $1, $2, $3, $4, gen_random_uuid(),
            $5, 0, 'ABIERTA', current_date
         ) returning id",
    )
    .bind(tenant)
    .bind(branch)
    .bind(supplier)
    .bind(source_type)
    .bind(amount_total)
    .fetch_one(admin)
    .await
    .expect("seed payable")
}

async fn seed_expense_category(admin: &PgPool, tenant: Uuid, name: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into expense_categories (tenant_id, name, color, active)
         values ($1, $2, '#0EA5E9', true) returning id",
    )
    .bind(tenant)
    .bind(name)
    .fetch_one(admin)
    .await
    .expect("seed expense category")
}

async fn setup_env() -> Option<(PgPool, PgPool, Uuid, Uuid, Uuid, Claims)> {
    let admin = ts::admin_pool().await?;
    let app = ts::app_pool().await?;
    let tenant = ts::seed_tenant(&admin).await;
    let branch = ts::seed_branch(&admin, tenant).await;
    let user = ts::seed_user(&admin).await;
    ts::seed_membership(&admin, tenant, None, user, "DUENO").await;
    let claims = ts::claims(user, Some(tenant), Some(branch));
    Some((admin, app, tenant, branch, user, claims))
}

async fn pay_payable(
    app: &PgPool,
    claims: &Claims,
    payable_id: Uuid,
    req: CreatePayablePaymentRequest,
) -> Result<payables::PayableDetail, ApiError> {
    let (scope, mut tx) = tenancy::begin(app, claims).await?;
    let detail = payables::create_payment_tx(&mut tx, &scope, payable_id, req).await?;
    tx.commit().await?;
    Ok(detail)
}

/// Escenarios 01-07: Apertura $3.000.000, pago $20.000, pago $2.000.000, saldo $980.000,
/// intento de pago $1.000.000 rechazado por CASH_INSUFFICIENT y saldo intacto.
#[tokio::test]
async fn scenario_01_to_07_cash_flow_and_insufficient_cash() {
    let Some((admin, app, tenant, branch, _user, claims)) = setup_env().await else {
        return;
    };
    let reg = default_register(&admin, branch).await;
    let _session = cash::open(&app, &claims, branch, reg, dec("3000000.00"))
        .await
        .expect("01: apertura $3.000.000");

    let supplier = seed_supplier(&admin, tenant, "Proveedor Licores").await;
    let p1 = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("20000.00")).await;
    let p2 = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("2000000.00")).await;
    let p3 = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("1000000.00")).await;

    // 02: Pago $20.000 en efectivo
    let d1 = pay_payable(
        &app,
        &claims,
        p1,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("20000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("02: pago $20.000");
    assert_eq!(d1.payable.status, "PAGADA");
    assert!(d1.payments[0].cash_movement_id.is_some());

    // 03: Segundo pago $2.000.000 en efectivo
    let d2 = pay_payable(
        &app,
        &claims,
        p2,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("2000000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("03: pago $2.000.000");
    assert_eq!(d2.payable.status, "PAGADA");
    assert!(d2.payments[0].cash_movement_id.is_some());

    // 04: Saldo final $980.000
    let summary = cash::current(&app, &claims, branch).await.unwrap().unwrap();
    assert_eq!(summary.expected_cash, dec("980000.00"));
    assert_eq!(summary.cash_out, dec("2020000.00"));

    // 05-06: Intentar pagar $1.000.000 adicionales -> CASH_INSUFFICIENT
    let err = pay_payable(
        &app,
        &claims,
        p3,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("1000000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect_err("05-06: debe rechazar por efectivo insuficiente");
    assert_eq!(error_code(&err), Some("CASH_INSUFFICIENT".into()));

    // 07: Saldo permanece en $980.000 y p3 sigue ABIERTA
    let summary_after = cash::current(&app, &claims, branch).await.unwrap().unwrap();
    assert_eq!(summary_after.expected_cash, dec("980000.00"));
    let (scope, mut tx) = tenancy::begin(&app, &claims).await.unwrap();
    let p3_detail = payables::get_payable_detail_tx(&mut tx, &scope, p3).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(p3_detail.payable.status, "ABIERTA");
    assert_eq!(p3_detail.payable.amount_paid, dec("0.00"));

    let recon = cash_reconciliation::reconcile(&app, &claims, Some(branch)).await.unwrap();
    assert!(recon.consistent, "reconciliacion limpia: {:?}", recon.issues);
}

/// Escenarios 08-12 y 31: Transferencia, Tarjeta (rechazada), Crédito, abonos parciales,
/// saldo restante y pago mixto (efectivo + transferencia en 2 abonos).
#[tokio::test]
async fn scenario_08_to_12_and_31_methods_credit_and_partials() {
    let Some((admin, app, tenant, branch, _user, claims)) = setup_env().await else {
        return;
    };
    let reg = default_register(&admin, branch).await;
    cash::open(&app, &claims, branch, reg, dec("1500000.00")).await.unwrap();

    let supplier = seed_supplier(&admin, tenant, "Proveedor Mixto").await;
    let p_transfer = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("2000000.00")).await;
    let p_credit = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("500000.00")).await;
    let p_partial = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("1000000.00")).await;
    let p_mixed = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("800000.00")).await;

    // 08: Compra pagada por transferencia -> no descuenta efectivo de caja
    let dt = pay_payable(
        &app,
        &claims,
        p_transfer,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("2000000.00"),
            method: "TRANSFERENCIA".into(),
            reference: Some("TR-998877".into()),
        },
    )
    .await
    .expect("08: pago transferencia");
    assert_eq!(dt.payable.status, "PAGADA");
    assert!(dt.payments[0].cash_session_id.is_none());
    assert!(dt.payments[0].cash_movement_id.is_none());
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("1500000.00"));

    // 09: Pago con TARJETA no admitido en CxP -> PAYMENT_METHOD_INVALID
    let err_card = pay_payable(
        &app,
        &claims,
        p_credit,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("100000.00"),
            method: "TARJETA".into(),
            reference: Some("AUTH-123".into()),
        },
    )
    .await
    .expect_err("09: tarjeta no admitida en CxP");
    assert_eq!(error_code(&err_card), Some("PAYMENT_METHOD_INVALID".into()));

    // 10: Compra a crédito sin pago -> sin salida de efectivo
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("1500000.00"));

    // 11: Abono parcial en efectivo ($400.000 de $1.000.000)
    let dp1 = pay_payable(
        &app,
        &claims,
        p_partial,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("400000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("11: abono parcial");
    assert_eq!(dp1.payable.status, "PARCIAL");
    assert_eq!(dp1.payable.balance, dec("600000.00"));

    // 12: Pago completo del saldo restante ($600.000)
    let dp2 = pay_payable(
        &app,
        &claims,
        p_partial,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("600000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("12: saldo restante");
    assert_eq!(dp2.payable.status, "PAGADA");
    assert_eq!(dp2.payments.len(), 2);
    assert_ne!(dp2.payments[0].cash_movement_id, dp2.payments[1].cash_movement_id);
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("500000.00"));

    // 31: Pago mixto (efectivo $300.000 + transferencia $500.000 sobre $800.000)
    pay_payable(
        &app,
        &claims,
        p_mixed,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("300000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("31a: porcion efectivo");
    let dm = pay_payable(
        &app,
        &claims,
        p_mixed,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("500000.00"),
            method: "TRANSFERENCIA".into(),
            reference: Some("TR-MIXTO-1".into()),
        },
    )
    .await
    .expect("31b: porcion transferencia");
    assert_eq!(dm.payable.status, "PAGADA");
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("200000.00"));

    let recon = cash_reconciliation::reconcile(&app, &claims, Some(branch)).await.unwrap();
    assert!(recon.consistent, "reconciliacion limpia: {:?}", recon.issues);
}

/// Escenarios 13, 14, 15, 30 y 32: Concurrencia, doble clic, reintentos HTTP,
/// dos egresos simultáneos que exceden saldo y cierre simultáneo con pago.
#[tokio::test]
async fn scenario_13_to_15_and_30_32_concurrency_and_idempotency() {
    let Some((admin, app, tenant, branch, _user, claims)) = setup_env().await else {
        return;
    };
    let reg = default_register(&admin, branch).await;
    let session = cash::open(&app, &claims, branch, reg, dec("1000000.00")).await.unwrap();
    let supplier = seed_supplier(&admin, tenant, "Proveedor Concurrente").await;

    // 13 & 30: Doble clic / reintento simultáneo con el MISMO id
    let p_dup = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("100000.00")).await;
    let same_id = Uuid::new_v4();
    let (r1, r2) = tokio::join!(
        pay_payable(
            &app,
            &claims,
            p_dup,
            CreatePayablePaymentRequest {
                id: same_id,
                amount: dec("100000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
        pay_payable(
            &app,
            &claims,
            p_dup,
            CreatePayablePaymentRequest {
                id: same_id,
                amount: dec("100000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
    );
    assert!(r1.is_ok(), "r1 debe ser ok: {:?}", r1);
    assert!(r2.is_ok(), "r2 debe ser ok (idempotente): {:?}", r2);
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("900000.00"));

    // Reutilizar same_id en otra CxP -> IDEMPOTENCY_CONFLICT
    let p_other = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("100000.00")).await;
    let err_reuse = pay_payable(
        &app,
        &claims,
        p_other,
        CreatePayablePaymentRequest {
            id: same_id,
            amount: dec("100000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect_err("reutilizar id en otra CxP debe fallar");
    assert_eq!(error_code(&err_reuse), Some("IDEMPOTENCY_CONFLICT".into()));

    // 14: Dos solicitudes simultáneas con distinto id sobre la MISMA deuda
    let p_race = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("200000.00")).await;
    let (a, b) = tokio::join!(
        pay_payable(
            &app,
            &claims,
            p_race,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("200000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
        pay_payable(
            &app,
            &claims,
            p_race,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("200000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
    );
    let ok_count = usize::from(a.is_ok()) + usize::from(b.is_ok());
    assert_eq!(ok_count, 1, "exactamente una debe pagar: a={:?}, b={:?}", a.is_ok(), b.is_ok());
    let loser = a.err().or_else(|| b.err()).unwrap();
    assert_eq!(error_code(&loser), Some("PAYABLE_CLOSED".into()));
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("700000.00"));

    // 15: Dos egresos simultáneos ($500.000 + $500.000) con saldo $700.000 -> solo 1 pasa, sin deadlock
    let p_e1 = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("500000.00")).await;
    let p_e2 = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("500000.00")).await;
    let (e1, e2) = tokio::join!(
        pay_payable(
            &app,
            &claims,
            p_e1,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("500000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
        pay_payable(
            &app,
            &claims,
            p_e2,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("500000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
    );
    assert_eq!(usize::from(e1.is_ok()) + usize::from(e2.is_ok()), 1);
    let e_loser = e1.err().or_else(|| e2.err()).unwrap();
    assert_eq!(error_code(&e_loser), Some("CASH_INSUFFICIENT".into()));
    assert_eq!(cash::current(&app, &claims, branch).await.unwrap().unwrap().expected_cash, dec("200000.00"));

    // 32: Cierre de caja simultáneo con un pago en efectivo
    let snap = cash::current(&app, &claims, branch).await.unwrap().unwrap();
    let p_close = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("50000.00")).await;
    let (pay_res, close_res) = tokio::join!(
        pay_payable(
            &app,
            &claims,
            p_close,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("50000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        ),
        cash::close(&app, &claims, session.id, snap.expected_cash, None, &snap.state_token),
    );
    // Exactamente una operación puede ganar; la otra debe fallar con error estructurado, nunca deadlock
    assert_eq!(
        usize::from(pay_res.is_ok()) + usize::from(close_res.is_ok()),
        1,
        "pago={:?}, cierre={:?}",
        pay_res.is_ok(),
        close_res.is_ok()
    );
    if let Err(err) = close_res {
        assert_eq!(error_code(&err), Some("CASH_STATE_CHANGED".into()));
    }
    if let Err(err) = pay_res {
        assert!(matches!(
            error_code(&err).as_deref(),
            Some("PAYMENT_NEEDS_OPEN_SESSION") | Some("CASH_SESSION_CLOSED")
        ));
    }

    let recon = cash_reconciliation::reconcile(&app, &claims, Some(branch)).await.unwrap();
    assert!(recon.consistent, "reconciliacion tras concurrencia: {:?}", recon.issues);
}

/// Escenarios 16-23: Sin turno abierto, turno cerrado, gasto manual, retiro,
/// devolución, write-off en CxP pagada, cierre y nuevo turno limpio.
#[tokio::test]
async fn scenario_16_to_23_sessions_expenses_withdrawals_and_new_shift() {
    let Some((admin, app, tenant, branch, _user, claims)) = setup_env().await else {
        return;
    };
    let supplier = seed_supplier(&admin, tenant, "Proveedor Servicios").await;
    let p_no_shift = seed_payable(&admin, tenant, branch, Some(supplier), "COMPRA", dec("50000.00")).await;

    // 16: Pago sin turno abierto -> PAYMENT_NEEDS_OPEN_SESSION
    let err_no_shift = pay_payable(
        &app,
        &claims,
        p_no_shift,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("50000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect_err("16: sin turno abierto debe fallar");
    assert_eq!(error_code(&err_no_shift), Some("PAYMENT_NEEDS_OPEN_SESSION".into()));

    // Abrir turno con $500.000
    let reg = default_register(&admin, branch).await;
    let session1 = cash::open(&app, &claims, branch, reg, dec("500000.00")).await.unwrap();

    // 18: Gasto manual aprobado y pagado en efectivo
    let cat_id = seed_expense_category(&admin, tenant, "Servicios Publicos").await;
    let exp_id = Uuid::new_v4();
    let exp_payable_id = {
        let (scope, mut tx) = tenancy::begin(&app, &claims).await.unwrap();
        expenses::create_expense_tx(
            &mut tx,
            &scope,
            CreateExpenseRequest {
                id: exp_id,
                branch_id: branch,
                category_id: cat_id,
                supplier_id: Some(supplier),
                description: "Recibo de energia electrica".into(),
                amount: dec("120000.00"),
                tax_amount: Some(dec("0.00")),
                expense_date: chrono::Utc::now().date_naive(),
            },
        )
        .await
        .unwrap();
        let approved = expenses::approve_expense_tx(&mut tx, &scope, exp_id).await.unwrap();
        tx.commit().await.unwrap();
        approved.payable_id.expect("gasto aprobado crea CxP")
    };
    let pay_exp_id = Uuid::new_v4();
    let exp_paid = pay_payable(
        &app,
        &claims,
        exp_payable_id,
        CreatePayablePaymentRequest {
            id: pay_exp_id,
            amount: dec("120000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect("18: pago gasto efectivo");
    assert_eq!(exp_paid.payable.status, "PAGADA");
    let (reason, ref_type, ref_id): (String, Option<String>, Option<Uuid>) = sqlx::query_as(
        "select reason, ref_type, ref_id from cash_movements where id = $1",
    )
    .bind(exp_paid.payments[0].cash_movement_id.unwrap())
    .fetch_one(&admin)
    .await
    .unwrap();
    assert!(reason.starts_with("Pago de gasto CxP "));
    assert_eq!(ref_type.as_deref(), Some("PAYABLE_PAYMENT"));
    assert_eq!(ref_id, Some(pay_exp_id));

    // 19: Retiro de efectivo ($80.000)
    cash::add_movement(
        &app,
        &claims,
        session1.id,
        CashMovementKind::Retiro,
        dec("80000.00"),
        Some("Consignacion parcial"),
        Some("CONSIGNACION"),
    )
    .await
    .expect("19: retiro");

    // 20: Devolución en efectivo ($30.000) con documento de referencia
    {
        let (scope, mut tx) = tenancy::begin(&app, &claims).await.unwrap();
        cash::record_movement_tx(
            &mut tx,
            &scope,
            session1.id,
            CashMovementKind::Devolucion,
            dec("30000.00"),
            "Devolucion venta POS",
            None,
            Some("REFUND"),
            Some(Uuid::new_v4()),
        )
        .await
        .expect("20: devolucion efectivo");
        tx.commit().await.unwrap();
    }

    // 21: Write-off sobre CxP ya pagada rechazado con PAYABLE_CLOSED
    let wo_err = {
        let (scope, mut tx) = tenancy::begin(&app, &claims).await.unwrap();
        payables::write_off_tx(
            &mut tx,
            &scope,
            exp_payable_id,
            WriteOffPayableRequest {
                reason: "Intento sobre pagada".into(),
            },
        )
        .await
    }
    .expect_err("21: write-off en pagada debe fallar");
    assert_eq!(error_code(&wo_err), Some("PAYABLE_CLOSED".into()));

    // 22: Cierre y arqueo ($500k - $120k - $80k - $30k = $270k)
    let sum1 = cash::current(&app, &claims, branch).await.unwrap().unwrap();
    assert_eq!(sum1.expected_cash, dec("270000.00"));
    let closed = cash::close(&app, &claims, session1.id, dec("270000.00"), None, &sum1.state_token)
        .await
        .expect("22: cierre");
    assert_eq!(closed.session.difference, Some(dec("0.00")));

    // 17: Operar sobre turno cerrado -> CASH_SESSION_CLOSED
    let closed_err = cash::add_movement(
        &app,
        &claims,
        session1.id,
        CashMovementKind::Retiro,
        dec("1000.00"),
        Some("Turno cerrado"),
        Some("OTRO"),
    )
    .await
    .expect_err("17: turno cerrado");
    assert_eq!(error_code(&closed_err), Some("CASH_SESSION_CLOSED".into()));

    // 23: Nuevo turno sin arrastrar movimientos
    let _session2 = cash::open(&app, &claims, branch, reg, dec("100000.00")).await.unwrap();
    let sum2 = cash::current(&app, &claims, branch).await.unwrap().unwrap();
    assert_eq!(sum2.expected_cash, dec("100000.00"));
    assert_eq!(sum2.cash_out, dec("0.00"));
    assert_eq!(sum2.cash_in, dec("0.00"));

    let recon = cash_reconciliation::reconcile(&app, &claims, Some(branch)).await.unwrap();
    assert!(recon.consistent, "reconciliacion limpia: {:?}", recon.issues);
}

/// Escenarios 24-29 + detector de conciliación: 2 cajas, 2 sucursales, 2 negocios (RLS),
/// usuario sin permisos, rollback atómico, costo $20k -> $2M y detección de anomalías.
#[tokio::test]
async fn scenario_24_to_29_isolation_rollback_cost_and_reconciliation() {
    let Some((admin, app, tenant_a, branch_a1, _user_a1, claims_a1)) = setup_env().await else {
        return;
    };

    // 24: Dos cajas diferentes en la misma sucursal (2 usuarios)
    let reg1 = default_register(&admin, branch_a1).await;
    let reg2 = seed_register(&admin, tenant_a, branch_a1, "CAJA-2", "Caja 2").await;
    let user_a2 = ts::seed_user(&admin).await;
    ts::seed_membership(&admin, tenant_a, Some(branch_a1), user_a2, "ADMIN_CAJA").await;
    let claims_a2 = ts::claims(user_a2, Some(tenant_a), Some(branch_a1));

    let _s1 = cash::open(&app, &claims_a1, branch_a1, reg1, dec("500000.00")).await.unwrap();
    let _s2 = cash::open(&app, &claims_a2, branch_a1, reg2, dec("300000.00")).await.unwrap();

    let supplier_a = seed_supplier(&admin, tenant_a, "Proveedor A").await;
    let p_reg1 = seed_payable(&admin, tenant_a, branch_a1, Some(supplier_a), "COMPRA", dec("100000.00")).await;
    pay_payable(
        &app,
        &claims_a1,
        p_reg1,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("100000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(cash::current(&app, &claims_a1, branch_a1).await.unwrap().unwrap().expected_cash, dec("400000.00"));
    assert_eq!(cash::current(&app, &claims_a2, branch_a1).await.unwrap().unwrap().expected_cash, dec("300000.00"));

    // 25: Dos sucursales diferentes (turno abierto en branch_a1 NO paga CxP de branch_a2)
    let branch_a2 = ts::seed_branch(&admin, tenant_a).await;
    let p_b2 = seed_payable(&admin, tenant_a, branch_a2, Some(supplier_a), "COMPRA", dec("50000.00")).await;
    let claims_a1_b2 = ts::claims(_user_a1, Some(tenant_a), Some(branch_a2));
    let err_b2 = pay_payable(
        &app,
        &claims_a1_b2,
        p_b2,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("50000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect_err("25: turno de otra sucursal no sirve");
    assert_eq!(error_code(&err_b2), Some("PAYMENT_NEEDS_OPEN_SESSION".into()));

    // 26: Dos negocios diferentes con aislamiento RLS
    let tenant_b = ts::seed_tenant(&admin).await;
    let branch_b = ts::seed_branch(&admin, tenant_b).await;
    let user_b = ts::seed_user(&admin).await;
    ts::seed_membership(&admin, tenant_b, None, user_b, "DUENO").await;
    let claims_b = ts::claims(user_b, Some(tenant_b), Some(branch_b));
    let err_rls = pay_payable(
        &app,
        &claims_b,
        p_b2,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("50000.00"),
            method: "TRANSFERENCIA".into(),
            reference: Some("TR-INTRUSO".into()),
        },
    )
    .await
    .expect_err("26: tenant B no puede ver ni pagar CxP de tenant A");
    assert!(matches!(err_rls, ApiError::Domain(DomainError::NotFound)));

    // 27: Usuario sin permisos (CAJERO no tiene purchases:pay)
    let cashier = ts::seed_user(&admin).await;
    ts::seed_membership(&admin, tenant_a, Some(branch_a1), cashier, "CAJERO").await;
    let claims_cashier = ts::claims(cashier, Some(tenant_a), Some(branch_a1));
    let err_perm = pay_payable(
        &app,
        &claims_cashier,
        p_b2,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("10000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .expect_err("27: cajero sin purchases:pay debe recibir Forbidden");
    assert!(matches!(err_perm, ApiError::Domain(DomainError::Forbidden)));

    // 28: Fallo provocado antes de commit -> ROLLBACK total (ni pago ni movimiento ni saldo cambian)
    let p_rb = seed_payable(&admin, tenant_a, branch_a1, Some(supplier_a), "COMPRA", dec("75000.00")).await;
    {
        let (scope, mut tx) = tenancy::begin(&app, &claims_a1).await.unwrap();
        let res = payables::create_payment_tx(
            &mut tx,
            &scope,
            p_rb,
            CreatePayablePaymentRequest {
                id: Uuid::new_v4(),
                amount: dec("75000.00"),
                method: "EFECTIVO".into(),
                reference: None,
            },
        )
        .await;
        assert!(res.is_ok());
        // Simulamos fallo posterior haciendo rollback explícito en lugar de commit
        tx.rollback().await.unwrap();
    }
    assert_eq!(cash::current(&app, &claims_a1, branch_a1).await.unwrap().unwrap().expected_cash, dec("400000.00"));
    let (scope, mut tx) = tenancy::begin(&app, &claims_a1).await.unwrap();
    let rb_detail = payables::get_payable_detail_tx(&mut tx, &scope, p_rb).await.unwrap();
    tx.commit().await.unwrap();
    assert_eq!(rb_detail.payable.status, "ABIERTA");
    assert!(rb_detail.payments.is_empty());

    // 29: Producto cuyo costo cambia de $20.000 a $2.000.000 (flete/costo) -> caja descuenta exacto
    let reg_b2 = default_register(&admin, branch_a2).await;
    cash::open(&app, &claims_a1_b2, branch_a2, reg_b2, dec("2500000.00")).await.unwrap();
    let p_20k = seed_payable(&admin, tenant_a, branch_a2, Some(supplier_a), "COMPRA", dec("20000.00")).await;
    let p_2m = seed_payable(&admin, tenant_a, branch_a2, Some(supplier_a), "COMPRA", dec("2000000.00")).await;
    pay_payable(
        &app,
        &claims_a1_b2,
        p_20k,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("20000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .unwrap();
    pay_payable(
        &app,
        &claims_a1_b2,
        p_2m,
        CreatePayablePaymentRequest {
            id: Uuid::new_v4(),
            amount: dec("2000000.00"),
            method: "EFECTIVO".into(),
            reference: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(cash::current(&app, &claims_a1_b2, branch_a2).await.unwrap().unwrap().expected_cash, dec("480000.00"));

    // Fase 5: Conciliación detecta estado sano y también anomalías inyectadas en BD de prueba
    let clean = cash_reconciliation::reconcile(&app, &claims_a1_b2, Some(branch_a2)).await.unwrap();
    assert!(clean.consistent, "esperaba 0 inconsistencias: {:?}", clean.issues);

    // Inyectamos anomalía directa como admin en BD de prueba: pago en efectivo sin cash_movement_id
    sqlx::query("update payable_payments set cash_movement_id = null where payable_id = $1")
        .bind(p_20k)
        .execute(&admin)
        .await
        .unwrap();
    let dirty = cash_reconciliation::reconcile(&app, &claims_a1_b2, Some(branch_a2)).await.unwrap();
    assert!(!dirty.consistent);
    assert!(dirty.issues.iter().any(|i| i.code == "CASH_PAYMENT_WITHOUT_MOVEMENT"));
}
