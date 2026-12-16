//! Prueba aislada del simulador fiscal.
use rust_decimal::Decimal;
use uuid::Uuid;

use super::*;
use crate::sales::{Checkout, PaymentMethod, SaleItem, SalePayment, SaleRequest};
use crate::test_support::*;
fn dec(n: i64) -> Decimal {
    Decimal::from(n)
}

fn sale(branch: Uuid, product: Uuid, qty: i64, total: i64) -> SaleRequest {
    SaleRequest {
        id: Uuid::new_v4(),
        branch_id: branch,
        items: vec![SaleItem {
            product_id: Some(product),
            custom_name: None,
            qty: dec(qty),
            unit_price_override: None,
            discount_pct: None,
            tier_id: None,
            price_override_reason: None,
            custom_tax: None,
            option_ids: vec![],
            note: None,
        }],
        payments: vec![SalePayment {
            method: PaymentMethod::Efectivo,
            amount: dec(total),
            reference: None,
        }],
        quoted_total: dec(total),
        ..Default::default()
    }
}

async fn status_of(
    admin: &PgPool,
    order: Uuid,
    doc_type: &str,
) -> (String, Option<String>, Option<String>, Option<String>) {
    sqlx::query_as(
        "select t.tima_codigo, f.cude, f.qr_url, f.last_error from fiscal_documents f
           join tbl_tipos_maestra t on t.tima_id = f.status_id where f.order_id = $1 and f.doc_type = $2",
    )
    .bind(order)
    .bind(doc_type)
    .fetch_one(admin)
    .await
    .unwrap()
}

#[tokio::test]
async fn pos_and_credit_note_end_to_end() {
    let (Some(admin), Some(app)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin NEXA_TEST_DATABASE_URL: se salta la prueba de facturación");
        return;
    };
    let tenant = seed_tenant(&admin).await;
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    let c = claims(owner, Some(tenant), Some(branch));
    let product = seed_product(
        &admin,
        tenant,
        "Aguardiente Antioqueño 750 ml",
        "UND",
        Some("IVA19"),
        false,
    )
    .await;
    set_base_price(&admin, product, "50000").await;
    seed_branch_product(&admin, tenant, branch, product, None, None).await;
    seed_stock(&admin, tenant, branch, product, "20", "0").await;
    let register: Uuid = sqlx::query_scalar(
        "select id from cash_registers where branch_id = $1 and code = 'CAJA-1'",
    )
    .bind(branch)
    .fetch_one(&admin)
    .await
    .unwrap();
    crate::cash::open(&app, &c, branch, register, dec(0))
        .await
        .unwrap();

    // Sin facturación activada, la venta queda PENDIENTE y el proceso no la toca.
    let s1 = match crate::sales::checkout(&app, &c, sale(branch, product, 2, 119000))
        .await
        .unwrap()
    {
        Checkout::Created(s) => s,
        Checkout::Replayed(_) => panic!("venta nueva"),
    };
    let order1 = s1.order.id;
    process_due(&app, 50).await.unwrap();
    assert_eq!(status_of(&admin, order1, "POS").await.0, "PENDIENTE");

    // Modo SIMULADO: acepta con un CUDE de 96 caracteres.
    let mut cfg = settings(&app, &c, branch).await.unwrap();
    cfg.provider = "SIMULADO".into();
    cfg.enabled = true;
    save_settings(&app, &c, &cfg).await.unwrap();
    process_due(&app, 50).await.unwrap();
    let (st, cude, _, _) = status_of(&admin, order1, "POS").await;
    assert_eq!(st, "ACEPTADO");
    assert_eq!(cude.unwrap().len(), 96);

    // Devolución de 1 unidad: nota crédito que referencia el POS aceptado.
    let item: Uuid = sqlx::query_scalar("select id from order_items where order_id = $1")
        .bind(order1)
        .fetch_one(&admin)
        .await
        .unwrap();
    crate::refunds::create(
        &app,
        &c,
        crate::refunds::RefundRequest {
            id: Uuid::new_v4(),
            order_id: order1,
            method: crate::refunds::RefundMethod::Efectivo,
            reason: "Botella rota".into(),
            reversal_reference: None,
            items: vec![crate::refunds::RefundItemInput {
                order_item_id: item,
                qty: dec(1),
                disposition: crate::refunds::Disposition::Reintegrar,
            }],
        },
    )
    .await
    .unwrap();
    process_due(&app, 50).await.unwrap();
    assert_eq!(
        status_of(&admin, order1, "NOTA_CREDITO").await.0,
        "ACEPTADO"
    );

    cfg.provider = "NEXA".into();
    assert!(validate(&cfg).is_err());
}

#[test]
fn direct_issuance_is_locked() {
    let mut cfg = FiscalSettings {
        branch_id: Uuid::nil(), provider: "NEXA".into(), enabled: false,
        pos_address: None, pos: None, credit_notes: None,
    };
    assert!(validate(&cfg).is_ok());
    cfg.enabled = true;
    assert!(validate(&cfg).is_err());
    cfg.enabled = false;
    cfg.provider = "EXTERNO".into();
    assert!(validate(&cfg).is_err());
}
