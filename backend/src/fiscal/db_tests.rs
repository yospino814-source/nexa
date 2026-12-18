//! Prueba aislada del simulador fiscal.
use rust_decimal::Decimal;
use uuid::Uuid;

use super::*;
use crate::sales::{Checkout, PaymentMethod, SaleItem, SalePayment, SaleRequest};
use crate::test_support::*;

/// Evita que dos tests paralelos sobre la misma BD se roben filas al llamar `fiscal_claim_due`.
static CLAIM_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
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
    let _guard = CLAIM_LOCK.lock().await;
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
    assert_eq!(cude.as_deref().unwrap().len(), 96);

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
    // Verificar que el snapshot de la Nota Crédito congeló issuer, billing_reference y unit_price (Tarea 2).
    let nc_snap: serde_json::Value = sqlx::query_scalar(
        "select snapshot_json from fiscal_documents where order_id = $1 and doc_type = 'NOTA_CREDITO'",
    )
    .bind(order1)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert!(nc_snap["issuer"]["name"].as_str().is_some(), "snapshot NC debe incluir issuer");
    assert_eq!(
        nc_snap["billing_reference"]["invoice_uuid"].as_str(),
        cude.as_deref(),
        "snapshot NC debe referenciar el CUFE/CUDE del POS original"
    );
    assert!(
        nc_snap["lines"][0]["unit_price"].as_str().is_some(),
        "snapshot NC debe incluir unit_price por línea"
    );

    cfg.provider = "NEXA".into();
    assert!(validate(&cfg).is_err());
}

#[tokio::test]
async fn task1_resolutions_sequences_claim_and_artifacts_upsert() {
    let _guard = CLAIM_LOCK.lock().await;
    let (Some(admin), Some(app)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin NEXA_TEST_DATABASE_URL: se salta la prueba de tarea 1 fiscal");
        return;
    };
    let tenant = seed_tenant(&admin).await;
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    let c = claims(owner, Some(tenant), Some(branch));
    let product = seed_product(&admin, tenant, "Café 500g", "UND", Some("IVA19"), false).await;
    set_base_price(&admin, product, "10000").await;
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

    // Activar modo HABILITACION en fiscal_issuers (sin tocar fiscal_settings.enabled).
    sqlx::query(
        "insert into fiscal_issuers (tenant_id, emission_mode) values ($1, 'HABILITACION')",
    )
    .bind(tenant)
    .execute(&admin)
    .await
    .unwrap();

    // 1. Sin resolución DEE_POS_20, la venta de contado debe rechazarse.
    let err = crate::sales::checkout(&app, &c, sale(branch, product, 1, 11900))
        .await
        .unwrap_err();
    assert!(
        format!("{err:?}").contains("DEE_POS_20"),
        "se esperaba error de secuencia DEE_POS_20, llegó: {err:?}"
    );

    // 2. Registrar resolución DEE_POS_20 con rango [500..=501] y sincronizar secuencia.
    let today = chrono::Utc::now()
        .with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).unwrap())
        .date_naive();
    let valid_until = today + chrono::Duration::days(30);
    {
        let (scope, mut tx) = crate::tenancy::begin_in_branch(&app, &c, branch)
            .await
            .unwrap();
        crate::sequences::sync_from_resolution_tx(
            &mut tx,
            &scope,
            branch,
            "DEE_POS_20",
            "EPOS",
            "18764000001",
            500,
            501,
            today,
            valid_until,
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }

    let s1 = match crate::sales::checkout(&app, &c, sale(branch, product, 1, 11900))
        .await
        .unwrap()
    {
        Checkout::Created(s) => s,
        Checkout::Replayed(_) => panic!("venta 1 nueva"),
    };
    let s2 = match crate::sales::checkout(&app, &c, sale(branch, product, 1, 11900))
        .await
        .unwrap()
    {
        Checkout::Created(s) => s,
        Checkout::Replayed(_) => panic!("venta 2 nueva"),
    };
    let doc1: (String, i64, String) = sqlx::query_as(
        "select prefix, number, dian_doc_code from fiscal_documents where order_id = $1 and doc_type = 'POS'",
    )
    .bind(s1.order.id)
    .fetch_one(&admin)
    .await
    .unwrap();
    let doc2: (String, i64, String) = sqlx::query_as(
        "select prefix, number, dian_doc_code from fiscal_documents where order_id = $1 and doc_type = 'POS'",
    )
    .bind(s2.order.id)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(doc1, ("EPOS".to_string(), 500, "20".to_string()));
    assert_eq!(doc2, ("EPOS".to_string(), 501, "20".to_string()));

    // Venta 3 excede range_to=501 y debe fallar.
    let err_range = crate::sales::checkout(&app, &c, sale(branch, product, 1, 11900))
        .await
        .unwrap_err();
    assert!(
        format!("{err_range:?}").contains("range exceeded"),
        "se esperaba error de rango agotado, llegó: {err_range:?}"
    );

    // 3. Resolución con valid_from en el futuro debe rechazar la venta.
    {
        let (scope, mut tx) = crate::tenancy::begin_in_branch(&app, &c, branch)
            .await
            .unwrap();
        crate::sequences::sync_from_resolution_tx(
            &mut tx,
            &scope,
            branch,
            "DEE_POS_20",
            "EPOS2",
            "18764000002",
            1,
            100,
            today + chrono::Duration::days(5),
            today + chrono::Duration::days(60),
        )
        .await
        .unwrap();
        tx.commit().await.unwrap();
    }
    let err_future = crate::sales::checkout(&app, &c, sale(branch, product, 1, 11900))
        .await
        .unwrap_err();
    assert!(
        format!("{err_future:?}").contains("not yet valid"),
        "se esperaba error de vigencia futura, llegó: {err_future:?}"
    );

    // 4. private.fiscal_claim_due reclama los documentos de HABILITACION y activa lease_expires_at.
    let claimed: Vec<(Uuid, Uuid, Uuid)> =
        sqlx::query_as("select id, tenant_id, branch_id from private.fiscal_claim_due($1)")
            .bind(50i32)
            .fetch_all(&app)
            .await
            .unwrap();
    let mine: Vec<Uuid> = claimed
        .into_iter()
        .filter(|(_, t, _)| *t == tenant)
        .map(|(id, _, _)| id)
        .collect();
    assert_eq!(mine.len(), 2, "debe reclamar las 2 ventas pendientes de HABILITACION");

    // Mientras el lease está vigente, una segunda llamada no debe volver a reclamarlos.
    let claimed_again: Vec<(Uuid, Uuid, Uuid)> =
        sqlx::query_as("select id, tenant_id, branch_id from private.fiscal_claim_due($1)")
            .bind(50i32)
            .fetch_all(&app)
            .await
            .unwrap();
    assert!(
        !claimed_again.iter().any(|(_, t, _)| *t == tenant),
        "no debe reclamar documentos con lease activo"
    );

    // 5. UPSERT (ON CONFLICT DO UPDATE) en fiscal_artifacts debe funcionar con el pool authenticated.
    let doc_id = mine[0];
    let sha1 = "a".repeat(64);
    let sha2 = "b".repeat(64);
    {
        let (scope, mut tx) = crate::tenancy::begin_in_branch(&app, &c, branch)
            .await
            .unwrap();
        for sha in [&sha1, &sha2] {
            sqlx::query(
                "insert into fiscal_artifacts (tenant_id, fiscal_document_id, kind, storage_key, sha256, byte_size)
                 values ($1, $2, 'SIGNED_XML', 'test/doc.xml', $3, 123)
                 on conflict (fiscal_document_id, kind) do update
                   set storage_key = excluded.storage_key,
                       sha256 = excluded.sha256,
                       byte_size = excluded.byte_size",
            )
            .bind(scope.tenant)
            .bind(doc_id)
            .bind(sha)
            .execute(&mut *tx)
            .await
            .unwrap();
        }
        tx.commit().await.unwrap();
    }
    let stored_sha: String = sqlx::query_scalar(
        "select sha256 from fiscal_artifacts where fiscal_document_id = $1 and kind = 'SIGNED_XML'",
    )
    .bind(doc_id)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(stored_sha, sha2);

    // 6. retry() debe permitir reencolar cuando emission_mode = HABILITACION y limpiar lease_expires_at.
    retry(&app, &c, doc_id).await.unwrap();
    let (lease_cleared, attempts_after): (bool, i32) = sqlx::query_as(
        "select (lease_expires_at is null), attempts from fiscal_documents where id = $1",
    )
    .bind(doc_id)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert!(lease_cleared, "retry debe limpiar lease_expires_at");
    assert_eq!(attempts_after, 0, "retry debe reiniciar attempts a 0");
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

#[tokio::test]
async fn task5_delivery_queue_and_resend_end_to_end() {
    use std::io::Read;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use axum::{Json, Router, extract::State, http::StatusCode, routing::post};
    use base64::{Engine, engine::general_purpose::STANDARD as B64};
    use tokio::sync::Mutex;

    let _guard = CLAIM_LOCK.lock().await;
    let (Some(admin), Some(app)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin NEXA_TEST_DATABASE_URL: se salta la prueba de tarea 5 fiscal");
        return;
    };

    #[derive(Clone)]
    struct MockMailState {
        fail_500: Arc<AtomicBool>,
        received: Arc<Mutex<Vec<serde_json::Value>>>,
    }

    async fn mock_resend(
        State(st): State<MockMailState>,
        Json(body): Json<serde_json::Value>,
    ) -> (StatusCode, Json<serde_json::Value>) {
        st.received.lock().await.push(body);
        if st.fail_500.load(Ordering::SeqCst) {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "message": "temporary error" })),
            )
        } else {
            (
                StatusCode::OK,
                Json(serde_json::json!({ "id": "email_mock_1" })),
            )
        }
    }

    let mock_state = MockMailState {
        fail_500: Arc::new(AtomicBool::new(true)),
        received: Arc::new(Mutex::new(Vec::new())),
    };
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_router = Router::new()
        .route("/emails", post(mock_resend))
        .with_state(mock_state.clone());
    let server_handle = tokio::spawn(async move {
        let _ = axum::serve(listener, server_router).await;
    });

    let tenant = seed_tenant(&admin).await;
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    let c = claims(owner, Some(tenant), Some(branch));

    let product = seed_product(&admin, tenant, "Café Especial", "UND", Some("IVA19"), false).await;
    set_base_price(&admin, product, "50000").await;
    seed_branch_product(&admin, tenant, branch, product, None, None).await;
    seed_stock(&admin, tenant, branch, product, "10", "0").await;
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

    let s1 = match crate::sales::checkout(&app, &c, sale(branch, product, 1, 59500))
        .await
        .unwrap()
    {
        Checkout::Created(s) => s,
        Checkout::Replayed(_) => panic!("venta nueva"),
    };
    let order_id = s1.order.id;

    let snap = serde_json::json!({
        "issue_date": "2026-12-18",
        "issuer": { "business_name": "NEXA Prueba SAS", "name": "NEXA" },
        "customer": { "name": "Cliente Correo", "email": "cliente@ejemplo.co" },
        "totals": { "fiscal_payable_amount": "59500.00" }
    });
    let doc_id: Uuid = sqlx::query_scalar(
        "update fiscal_documents
            set status_id = public.tipo_id('DOCF', 'ACEPTADO'),
                cude = $2,
                qr_url = 'https://catalogo-vpfe-hab.dian.gov.co/document/searchqr?documentkey=test',
                snapshot_json = $3,
                accepted_at = now()
          where order_id = $1 and doc_type = 'POS'
          returning id",
    )
    .bind(order_id)
    .bind("c".repeat(96))
    .bind(&snap)
    .fetch_one(&admin)
    .await
    .unwrap();

    // Guardar artefactos PDF real + AttachedDocument XML en carpeta temporal aislada.
    let tmp_dir = std::env::temp_dir().join(format!("nexa-task5-{}", Uuid::new_v4()));
    let cude = "c".repeat(96);
    let g_lines = vec![crate::fiscal::representation::GraphicLine {
        code: "CAFE-1".into(),
        description: "Café Especial".into(),
        quantity: "1".into(),
        unit_price: "50000.00".into(),
        discount: "0.00".into(),
        tax_label: "IVA 19%".into(),
        line_total: "59500.00".into(),
    }];
    let g_taxes = vec![crate::fiscal::representation::GraphicTaxBreakdown {
        label: "IVA 19%".into(),
        base: "50000.00".into(),
        amount: "9500.00".into(),
    }];
    let pdf_bytes = crate::fiscal::representation::render_graphic_pdf(
        &crate::fiscal::representation::GraphicDocument {
            title: "Factura Electrónica de Venta",
            number: "POS1",
            issue_date: "2026-12-18",
            issue_time: "10:00:00-05:00",
            issuer_name: "NEXA Prueba SAS",
            issuer_nit: "900123456-8",
            issuer_address: "Cra 7 # 71-21",
            issuer_responsibilities: "O-48",
            issuer_email: "facturacion@nexa.co",
            resolution_legend: None,
            customer_name: "Cliente Correo",
            customer_id: "123456789",
            customer_email: Some("cliente@ejemplo.co"),
            payment_label: "Contado · Efectivo",
            cufe_or_cude_label: "CUDE",
            cufe_or_cude: &cude,
            qr_url: "https://catalogo-vpfe-hab.dian.gov.co/document/searchqr?documentkey=test",
            lines: &g_lines,
            taxes: &g_taxes,
            subtotal: "50000.00",
            tax_total: "9500.00",
            total: "59500.00",
        },
    )
    .unwrap();
    let pdf_art = crate::fiscal::representation::save_artifact_local(
        &tmp_dir,
        tenant,
        doc_id,
        "PDF",
        "pdf",
        &pdf_bytes,
    )
    .unwrap();
    let xml_art = crate::fiscal::representation::save_artifact_local(
        &tmp_dir,
        tenant,
        doc_id,
        "ATTACHED_DOCUMENT",
        "xml",
        b"<AttachedDocument><cbc:ID>POS1</cbc:ID></AttachedDocument>",
    )
    .unwrap();

    for (kind, art) in [("PDF", pdf_art), ("ATTACHED_DOCUMENT", xml_art)] {
        sqlx::query(
            "insert into fiscal_artifacts (tenant_id, fiscal_document_id, kind, storage_key, sha256, byte_size)
             values ($1, $2, $3, $4, $5, $6)",
        )
        .bind(tenant)
        .bind(doc_id)
        .bind(kind)
        .bind(&art.relative_key)
        .bind(&art.sha256)
        .bind(art.byte_size)
        .execute(&admin)
        .await
        .unwrap();
    }

    // 1. Encolado idempotente (segunda llamada no duplica).
    {
        let mut tx = crate::db::begin_system_tx(&app, tenant, None)
            .await
            .unwrap();
        assert!(
            crate::fiscal::delivery::enqueue_delivery_tx(&mut tx, tenant, doc_id, &snap)
                .await
                .unwrap()
        );
        assert!(
            !crate::fiscal::delivery::enqueue_delivery_tx(&mut tx, tenant, doc_id, &snap)
                .await
                .unwrap()
        );
        tx.commit().await.unwrap();
    }

    let mail_cfg = crate::fiscal::delivery::DeliveryMailConfig {
        resend_api_key: Some("re_test_key".into()),
        mail_from: "Nexa <facturacion@nexa.local>".into(),
        api_url: format!("http://{addr}/emails"),
        artifacts_dir: tmp_dir.clone(),
    };

    // 2. Fallo HTTP 500 -> conserva PENDIENTE, attempts=1 y last_error; no altera fiscal_documents.
    let processed_1 = crate::fiscal::delivery::process_due_deliveries_with_config(
        &app,
        20,
        &mail_cfg,
    )
    .await
    .unwrap();
    assert_eq!(processed_1, 1);
    let (st_1, att_1, err_1): (String, i32, Option<String>) = sqlx::query_as(
        "select status, attempts, last_error from fiscal_deliveries where fiscal_document_id = $1",
    )
    .bind(doc_id)
    .fetch_one(&admin)
    .await
    .unwrap();
    assert_eq!(st_1, "PENDIENTE");
    assert_eq!(att_1, 1);
    assert!(err_1.as_deref().unwrap_or("").contains("500"));
    assert_eq!(status_of(&admin, order_id, "POS").await.0, "ACEPTADO");

    // 3. Reintento exitoso (HTTP 200) con PDF + ZIP válidos.
    sqlx::query(
        "update fiscal_deliveries set next_attempt_at = now() - interval '1 second' where fiscal_document_id = $1",
    )
    .bind(doc_id)
    .execute(&admin)
    .await
    .unwrap();
    mock_state.fail_500.store(false, Ordering::SeqCst);

    let processed_2 = crate::fiscal::delivery::process_due_deliveries_with_config(
        &app,
        20,
        &mail_cfg,
    )
    .await
    .unwrap();
    assert_eq!(processed_2, 1);

    let (st_2, att_2, sent_at): (String, i32, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as(
            "select status, attempts, sent_at from fiscal_deliveries where fiscal_document_id = $1",
        )
        .bind(doc_id)
        .fetch_one(&admin)
        .await
        .unwrap();
    assert_eq!(st_2, "ENVIADO");
    assert_eq!(att_2, 2);
    assert!(sent_at.is_some());

    let received = mock_state.received.lock().await;
    let sent_payload = received.last().unwrap();
    assert_eq!(sent_payload["to"][0], "cliente@ejemplo.co");
    let atts = sent_payload["attachments"].as_array().unwrap();
    assert_eq!(atts.len(), 2, "debe adjuntar PDF y ZIP");
    let pdf_decoded = B64
        .decode(atts[0]["content"].as_str().unwrap())
        .unwrap();
    assert!(pdf_decoded.starts_with(b"%PDF-1.4\n"));
    let zip_decoded = B64
        .decode(atts[1]["content"].as_str().unwrap())
        .unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_decoded)).unwrap();
    assert_eq!(archive.len(), 2);
    let mut xml_str = String::new();
    archive.by_index(0).unwrap().read_to_string(&mut xml_str).unwrap();
    assert!(xml_str.contains("<AttachedDocument>"));

    // 4. Reenvío manual a nuevo correo reinicia a PENDIENTE con attempts=0.
    let resent = crate::fiscal::delivery::resend_delivery_core(
        &app,
        &c,
        doc_id,
        Some("contabilidad@ejemplo.co".into()),
    )
    .await
    .unwrap();
    assert_eq!(resent.status, "PENDIENTE");
    assert_eq!(resent.attempts, 0);
    assert_eq!(resent.recipient_email, "contabilidad@ejemplo.co");

    server_handle.abort();
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
