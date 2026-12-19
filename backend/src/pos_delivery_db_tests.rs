//! POS del diseño definitivo contra la BD real: transferencia, observaciones
//! y domicilio que entra al tablero en la misma transacción de la venta.
//! Se salta sin `NEXA_TEST_DATABASE_URL`.

#![allow(clippy::type_complexity)]

use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

use crate::sales::{
    self, Checkout, PaymentMethod, SaleDelivery, SaleItem, SalePayment, SaleRequest,
};
use crate::test_support::*;

fn dec(n: i64) -> Decimal {
    Decimal::from(n)
}

fn line(product: Uuid, qty: i64, note: Option<&str>) -> SaleItem {
    SaleItem {
        product_id: Some(product),
        custom_name: None,
        qty: dec(qty),
        unit_price_override: None,
        discount_pct: None,
        tier_id: None,
        price_override_reason: None,
        custom_tax: None,
        option_ids: vec![],
        note: note.map(str::to_string),
    }
}

fn delivery_line(fee: i64) -> SaleItem {
    SaleItem {
        product_id: None,
        custom_name: Some("Domicilio".into()),
        qty: dec(1),
        unit_price_override: Some(dec(fee)),
        discount_pct: None,
        tier_id: None,
        price_override_reason: None,
        custom_tax: Some("EXENTO".into()),
        option_ids: vec![],
        note: None,
    }
}

struct Ctx {
    admin: PgPool,
    app: PgPool,
    tenant: Uuid,
    branch: Uuid,
    owner: Uuid,
    product: Uuid,
}

/// Sede con un dueño, turno abierto y una cerveza exenta a 3.000.
async fn setup() -> Option<Ctx> {
    let (Some(admin), Some(app)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin NEXA_TEST_DATABASE_URL: se salta la prueba de domicilios del POS");
        return None;
    };
    let tenant = seed_tenant(&admin).await;
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    let product = seed_product(&admin, tenant, "Cerveza Águila 330 ml", "UND", None, false).await;
    set_base_price(&admin, product, "3000").await;
    seed_branch_product(&admin, tenant, branch, product, None, None).await;
    seed_stock(&admin, tenant, branch, product, "50", "0").await;
    let register: Uuid = sqlx::query_scalar(
        "select id from cash_registers where branch_id = $1 and code = 'CAJA-1'",
    )
    .bind(branch)
    .fetch_one(&admin)
    .await
    .unwrap();
    let c = claims(owner, Some(tenant), Some(branch));
    crate::cash::open(&app, &c, branch, register, dec(0))
        .await
        .unwrap();
    Some(Ctx {
        admin,
        app,
        tenant,
        branch,
        owner,
        product,
    })
}

fn created(r: Checkout) -> sales::SaleResponse {
    match r {
        Checkout::Created(s) => s,
        Checkout::Replayed(_) => panic!("se esperaba una venta nueva"),
    }
}

#[tokio::test]
async fn transferencia_y_observaciones_quedan_en_la_venta() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), Some(t.branch));

    let req = SaleRequest {
        id: Uuid::new_v4(),
        branch_id: t.branch,
        items: vec![line(t.product, 2, Some("  bien frías  "))],
        payments: vec![SalePayment {
            method: PaymentMethod::Transferencia,
            amount: dec(6000),
            reference: Some("BANCOL-123".into()),
        }],
        quoted_total: dec(6000),
        note: Some("Pagó con transferencia".into()),
        ..Default::default()
    };
    let s = created(sales::checkout(&t.app, &c, req).await.unwrap());
    assert_eq!(s.payments[0].method, "TRANSFERENCIA");
    assert_eq!(s.change_due, Decimal::ZERO);
    assert_eq!(s.order.note.as_deref(), Some("Pagó con transferencia"));
    assert_eq!(s.items[0].note.as_deref(), Some("bien frías"));
    assert!(s.delivery.is_none());

    // La transferencia no es efectivo: no entra al efectivo esperado del turno.
    let summary = crate::cash::current(&t.app, &c, t.branch)
        .await
        .unwrap()
        .expect("turno abierto");
    assert_eq!(summary.expected_cash, Decimal::ZERO);
    assert!(
        summary
            .by_method
            .iter()
            .any(|m| m.method == "TRANSFERENCIA" && m.amount == dec(6000))
    );

    // El detalle del historial devuelve las observaciones.
    let detail = crate::sales_history::detail(&t.app, &c, s.order.id)
        .await
        .unwrap();
    let json = serde_json::to_value(&detail).unwrap();
    assert_eq!(json["order"]["note"], "Pagó con transferencia");
    assert_eq!(json["items"][0]["note"], "bien frías");
    assert!(json["delivery"].is_null());
}

#[tokio::test]
async fn domicilio_del_pos_entra_al_tablero_una_sola_vez() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), Some(t.branch));

    let req = SaleRequest {
        id: Uuid::new_v4(),
        branch_id: t.branch,
        items: vec![
            line(t.product, 4, Some("sin destapar")),
            delivery_line(5000),
        ],
        payments: vec![SalePayment {
            method: PaymentMethod::Efectivo,
            amount: dec(20000),
            reference: None,
        }],
        quoted_total: dec(17000),
        customer_alias: Some("Doña Marta".into()),
        note: Some("Timbre dañado, llamar".into()),
        delivery: Some(SaleDelivery {
                distance_km: None, zone_id: None,
            address: "  Calle 12 # 8-40, barrio Centro ".into(),
            phone: Some("300 123 4567".into()),
            fee: dec(5000),
        }),
        ..Default::default()
    };
    let s = created(sales::checkout(&t.app, &c, req.clone()).await.unwrap());
    assert_eq!(s.change_due, dec(3000));
    let d = s.delivery.as_ref().expect("la venta trae su domicilio");
    assert_eq!(d.code, "D-0001");
    assert_eq!(d.address.as_deref(), Some("Calle 12 # 8-40, barrio Centro"));
    assert_eq!(d.phone.as_deref(), Some("300 123 4567"));
    assert_eq!(d.fee, dec(5000));
    assert_eq!(d.status, "NUEVO");

    let row: (
        String,
        Option<Uuid>,
        Option<String>,
        Option<String>,
        serde_json::Value,
        Decimal,
        Decimal,
        Decimal,
        String,
        String,
        Option<String>,
        Option<String>,
    ) = sqlx::query_as(
        "select channel, conversation_id, wa_phone, contact_name, items, subtotal, delivery_fee,
                total, payment_method, payment_status, payment_reference, note
           from whatsapp_orders where sale_id = $1",
    )
    .bind(s.order.id)
    .fetch_one(&t.admin)
    .await
    .unwrap();
    assert_eq!(row.0, "POS");
    assert_eq!(row.1, None);
    assert_eq!(row.2, None);
    assert_eq!(row.3.as_deref(), Some("Doña Marta"));
    let items = row.4.as_array().unwrap();
    assert_eq!(items.len(), 1, "la línea Domicilio no va en los ítems");
    assert_eq!(items[0]["name"], "Cerveza Águila 330 ml");
    assert_eq!(items[0]["note"], "sin destapar");
    assert_eq!(row.5, dec(12000));
    assert_eq!(row.6, dec(5000));
    assert_eq!(row.7, dec(17000));
    assert_eq!(row.8, "POS");
    assert_eq!(row.9, "PAGADO");
    assert_eq!(row.10.as_deref(), Some(s.receipt_number.as_str()));
    assert_eq!(row.11.as_deref(), Some("Timbre dañado, llamar"));

    // Reintento con el mismo id: misma venta y sin duplicar el domicilio.
    match sales::checkout(&t.app, &c, req).await.unwrap() {
        Checkout::Replayed(r) => assert_eq!(r.delivery.unwrap().code, "D-0001"),
        Checkout::Created(_) => panic!("el reintento no debe crear otra venta"),
    }
    let count: i64 =
        sqlx::query_scalar("select count(*) from whatsapp_orders where branch_id = $1")
            .bind(t.branch)
            .fetch_one(&t.admin)
            .await
            .unwrap();
    assert_eq!(count, 1);

    // El tablero cambia el estado igual que con WhatsApp (sin bot ni aviso).
    let (order, notice) = crate::whatsapp::change_status(
        &t.app,
        &c,
        d.id,
        crate::whatsapp::StatusBody {
            status: "PREPARANDO".into(),
            courier_name: None,
            sale_id: None,
        },
    )
    .await
    .unwrap();
    assert!(notice.is_none());
    assert_eq!(order.status, "PREPARANDO");
    assert_eq!(order.channel, "POS");
    assert_eq!(order.wa_phone, None);
    assert_eq!(order.note.as_deref(), Some("Timbre dañado, llamar"));

    // El segundo domicilio sigue el consecutivo de la sede.
    let second = SaleRequest {
        id: Uuid::new_v4(),
        branch_id: t.branch,
        items: vec![line(t.product, 1, None), delivery_line(2000)],
        payments: vec![SalePayment {
            method: PaymentMethod::Qr,
            amount: dec(5000),
            reference: Some("NEQUI-1".into()),
        }],
        quoted_total: dec(5000),
        delivery: Some(SaleDelivery {
                distance_km: None, zone_id: None,
            address: "Cra 7 # 15-20".into(),
            phone: None,
            fee: dec(2000),
        }),
        ..Default::default()
    };
    let s2 = created(sales::checkout(&t.app, &c, second).await.unwrap());
    assert_eq!(s2.delivery.unwrap().code, "D-0002");
}

#[tokio::test]
async fn domicilio_que_no_cuadra_no_deja_nada() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), Some(t.branch));

    let req = SaleRequest {
        id: Uuid::new_v4(),
        branch_id: t.branch,
        items: vec![line(t.product, 1, None), delivery_line(4000)],
        payments: vec![SalePayment {
            method: PaymentMethod::Efectivo,
            amount: dec(7000),
            reference: None,
        }],
        quoted_total: dec(7000),
        delivery: Some(SaleDelivery {
                distance_km: None, zone_id: None,
            address: "Calle 1".into(),
            phone: None,
            fee: dec(5000),
        }),
        ..Default::default()
    };
    assert!(sales::checkout(&t.app, &c, req).await.is_err());
    let (orders, deliveries): (i64, i64) = sqlx::query_as(
        "select (select count(*) from orders where branch_id = $1),
                (select count(*) from whatsapp_orders where branch_id = $1)",
    )
    .bind(t.branch)
    .fetch_one(&t.admin)
    .await
    .unwrap();
    assert_eq!((orders, deliveries), (0, 0));
}
