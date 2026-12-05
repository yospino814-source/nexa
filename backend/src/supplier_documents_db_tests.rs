//! Captura de facturas contra la BD real: subir XML, cruce, duplicados,
//! confirmar de punta a punta, costos ocultos, RLS y el worker con un
//! servidor falso de Claude. Se salta sin `DATABASE_URL`.

#![allow(clippy::type_complexity)]

use std::str::FromStr;
use std::time::Duration;

use base64::Engine;
use rust_decimal::Decimal;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::error::{ApiError, DomainError};
use crate::supplier_documents::extract::AiConfig;
use crate::supplier_documents::{
    ConfirmLine, ConfirmRequest, ConfirmSupplier, ListQuery, SupplierDocumentDetail, UploadFile,
    UploadRequest, service, worker,
};
use crate::test_support::*;

const LICORES: &str = include_str!("supplier_documents/fixtures/attached_licores.xml");
const DIRECTA: &str = include_str!("supplier_documents/fixtures/invoice_iva.xml");

fn d(s: &str) -> Decimal {
    Decimal::from_str(s).unwrap()
}

fn b64(data: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(data)
}

fn upload_req(branch: Uuid, mime: &str, data: &[u8]) -> UploadRequest {
    UploadRequest {
        id: Uuid::new_v4(),
        branch_id: branch,
        files: vec![UploadFile {
            name: "factura".into(),
            mime: mime.into(),
            data_base64: b64(data),
        }],
    }
}

fn code_of(e: ApiError) -> String {
    match e {
        ApiError::Domain(DomainError::Coded { code, .. }) => code.to_string(),
        ApiError::Domain(DomainError::NotFound) => "not_found".into(),
        ApiError::Domain(DomainError::Forbidden) => "forbidden".into(),
        other => format!("{other:?}"),
    }
}

struct Ctx {
    admin: PgPool,
    app: PgPool,
    tenant: Uuid,
    branch: Uuid,
    owner: Uuid,
    cashier: Uuid,
    supplier_lic: Uuid,
    supplier_dist: Uuid,
    aguardiente: Uuid,
    ron: Uuid,
    arroz: Uuid,
    gaseosa: Uuid,
}

async fn product(
    admin: &PgPool,
    tenant: Uuid,
    branch: Uuid,
    name: &str,
    barcode: Option<&str>,
) -> Uuid {
    let id = seed_product(admin, tenant, name, "UND", None, false).await;
    sqlx::query("update products set barcode = $2 where id = $1")
        .bind(id)
        .bind(barcode)
        .execute(admin)
        .await
        .unwrap();
    seed_branch_product(admin, tenant, branch, id, None, Some("60000")).await;
    id
}

async fn supplier(admin: &PgPool, tenant: Uuid, name: &str, nit: &str) -> Uuid {
    sqlx::query_scalar(
        "insert into suppliers (tenant_id, name, tax_id) values ($1, $2, $3) returning id",
    )
    .bind(tenant)
    .bind(name)
    .bind(nit)
    .fetch_one(admin)
    .await
    .unwrap()
}

/// Licorera con dueño y cajero, dos proveedores y memoria previa:
/// el ron por código (caja × 24) y el arroz por descripción.
async fn setup() -> Option<Ctx> {
    let (Some(admin), Some(app)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin DATABASE_URL: se salta la prueba de captura de facturas");
        return None;
    };
    let tenant = seed_tenant(&admin).await;
    sqlx::query("update tenants set iva_responsible = true where id = $1")
        .bind(tenant)
        .execute(&admin)
        .await
        .unwrap();
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    let cashier = seed_user(&admin).await;
    seed_membership(&admin, tenant, Some(branch), cashier, "CAJERO").await;

    let supplier_lic = supplier(&admin, tenant, "Licores Del Guajiro", "900456789").await;
    let supplier_dist = supplier(&admin, tenant, "Distribuciones La Ventana", "901234567").await;

    let aguardiente = product(
        &admin,
        tenant,
        branch,
        "Aguardiente Antioqueño 750 ml",
        Some("7702049000123"),
    )
    .await;
    let ron = product(&admin, tenant, branch, "Ron Viejo de Caldas 375 ml", None).await;
    let arroz = product(&admin, tenant, branch, "Arroz Blanco Diana 500 g", None).await;
    let gaseosa = product(&admin, tenant, branch, "Gaseosa Manzana 1.5 L", None).await;

    sqlx::query(
        "insert into supplier_products (tenant_id, supplier_id, product_id, supplier_code, pack_factor, times_confirmed)
         values ($1, $2, $3, 'RVC375', 24, 1)",
    )
    .bind(tenant)
    .bind(supplier_lic)
    .bind(ron)
    .execute(&admin)
    .await
    .unwrap();
    sqlx::query(
        "insert into supplier_products (tenant_id, supplier_id, product_id, description_norm, pack_factor, times_confirmed)
         values ($1, $2, $3, 'arroz blanco 500 g', 1, 3)",
    )
    .bind(tenant)
    .bind(supplier_dist)
    .bind(arroz)
    .execute(&admin)
    .await
    .unwrap();

    Some(Ctx {
        admin,
        app,
        tenant,
        branch,
        owner,
        cashier,
        supplier_lic,
        supplier_dist,
        aguardiente,
        ron,
        arroz,
        gaseosa,
    })
}

async fn stock_of(t: &Ctx, product: Uuid) -> (Decimal, Decimal) {
    sqlx::query_as(
        "select coalesce(sum(on_hand), 0), coalesce(max(avg_cost), 0) from stock
          where branch_id = $1 and product_id = $2",
    )
    .bind(t.branch)
    .bind(product)
    .fetch_one(&t.admin)
    .await
    .unwrap()
}

async fn upload_licores(t: &Ctx) -> SupplierDocumentDetail {
    let c = claims(t.owner, Some(t.tenant), None);
    let s = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/xml", LICORES.as_bytes()),
    )
    .await
    .unwrap();
    assert_eq!(s.status, "POR_REVISAR", "{:?}", s.error);
    assert_eq!(s.source, "XML");
    service::get(&t.app, &c, s.id).await.unwrap()
}

#[tokio::test]
async fn xml_queda_por_revisar_con_cruce_por_barras_y_codigo() {
    let Some(t) = setup().await else { return };
    let doc = upload_licores(&t).await;
    assert_eq!(doc.summary.supplier_id, Some(t.supplier_lic));
    assert_eq!(doc.summary.invoice_number.as_deref(), Some("LDG-20871"));
    assert_eq!(doc.summary.total, Some(d("1723800.00")));
    assert!(doc.can_see_costs);
    assert_eq!(doc.checks.nit_valid, Some(true));
    assert_eq!(doc.checks.totals_match, Some(true));
    assert_eq!(doc.checks.lines_sum, Some(d("1723800")));
    assert_eq!(doc.pages, 0);
    assert_eq!(doc.lines.len(), 2);

    let a = &doc.lines[0];
    assert_eq!(a.product_id, Some(t.aguardiente));
    assert_eq!(a.match_method.as_deref(), Some("BARRAS"));
    // Sin memoria: el factor sale de la factura ("CJ X12").
    assert_eq!(a.pack_factor, d("12"));
    assert_eq!(a.units_total, d("24"));
    assert_eq!(a.unit_cost, Some(d("480000.00")));
    let alert = a.cost_alert.as_ref().unwrap();
    // (480.000 + 62.400 / 2) / 12
    assert_eq!(alert.new_unit_cost, d("42600.00"));

    let r = &doc.lines[1];
    assert_eq!(r.product_id, Some(t.ron));
    assert_eq!(r.match_method.as_deref(), Some("CODIGO_PROVEEDOR"));
    assert_eq!(r.pack_factor, d("24"));
    assert_eq!(r.discount, Some(d("12000.00")));

    let list = service::list(
        &t.app,
        &claims(t.owner, Some(t.tenant), None),
        ListQuery {
            branch_id: Some(t.branch),
            status: Some("POR_REVISAR".into()),
        },
    )
    .await
    .unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].line_count, 2);

    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

#[tokio::test]
async fn memoria_por_descripcion_y_sugerencias_por_parecido() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), None);
    let s = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "text/xml", DIRECTA.as_bytes()),
    )
    .await
    .unwrap();
    let doc = service::get(&t.app, &c, s.id).await.unwrap();
    assert_eq!(doc.summary.supplier_id, Some(t.supplier_dist));
    let gaseosa = &doc.lines[0];
    assert_eq!(gaseosa.product_id, None, "el parecido nunca asigna solo");
    assert_eq!(gaseosa.match_method.as_deref(), Some("PARECIDO"));
    assert_eq!(gaseosa.suggestions[0].product_id, t.gaseosa);
    assert_eq!(gaseosa.pack_factor, d("6"));
    let arroz = &doc.lines[1];
    assert_eq!(arroz.product_id, Some(t.arroz));
    assert_eq!(arroz.match_method.as_deref(), Some("MEMORIA"));
    let huevo = &doc.lines[2];
    assert_eq!(huevo.product_id, None);
    assert!(huevo.suggestions.is_empty());
    assert_eq!(huevo.match_method, None);
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

#[tokio::test]
async fn duplicados_por_huella_y_por_cufe() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), None);
    let first = upload_licores(&t).await;

    // Mismo id: el mismo documento, sin duplicate_of.
    let mut again = upload_req(t.branch, "application/xml", LICORES.as_bytes());
    again.id = first.summary.id;
    let same = service::upload(&t.app, &c, again).await.unwrap();
    assert_eq!(same.id, first.summary.id);
    assert_eq!(same.duplicate_of, None);

    // Misma huella con otro id.
    let dup = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/xml", LICORES.as_bytes()),
    )
    .await
    .unwrap();
    assert_eq!(dup.id, first.summary.id);
    assert_eq!(dup.duplicate_of, Some(first.summary.id));

    // Mismo CUFE dentro de un ZIP (otra huella).
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        use std::io::Write;
        let mut w = zip::ZipWriter::new(&mut buf);
        w.start_file("factura.xml", zip::write::SimpleFileOptions::default())
            .unwrap();
        w.write_all(LICORES.as_bytes()).unwrap();
        w.finish().unwrap();
    }
    let by_cufe = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/zip", buf.get_ref()),
    )
    .await
    .unwrap();
    assert_eq!(by_cufe.id, first.summary.id);
    assert_eq!(by_cufe.duplicate_of, Some(first.summary.id));

    let count: i64 =
        sqlx::query_scalar("select count(*) from supplier_documents where tenant_id = $1")
            .bind(t.tenant)
            .fetch_one(&t.admin)
            .await
            .unwrap();
    assert_eq!(count, 1);

    // Descartado: se puede volver a subir.
    service::discard(&t.app, &c, first.summary.id)
        .await
        .unwrap();
    let fresh = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/xml", LICORES.as_bytes()),
    )
    .await
    .unwrap();
    assert_ne!(fresh.id, first.summary.id);
    assert_eq!(fresh.status, "POR_REVISAR");
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

fn line(line_id: Uuid, product: Uuid, qty: &str, pack: &str) -> ConfirmLine {
    ConfirmLine {
        line_id: Some(line_id),
        product_id: Some(product),
        new_product: None,
        qty: d(qty),
        pack_factor: d(pack),
        unit_cost: None,
        lot_code: None,
        expires_at: None,
    }
}

#[tokio::test]
async fn confirmar_sube_stock_costo_y_memoria() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), None);
    let doc = upload_licores(&t).await;
    let purchase_id = Uuid::new_v4();
    let req = ConfirmRequest {
        id: purchase_id,
        supplier: ConfirmSupplier::Existing {
            supplier_id: t.supplier_lic,
        },
        location_id: None,
        lines: vec![
            line(doc.lines[0].id, t.aguardiente, "2", "12"),
            line(doc.lines[1].id, t.ron, "1", "24"),
        ],
    };
    let res = service::confirm(&t.app, &c, doc.summary.id, req.clone())
        .await
        .unwrap();
    assert_eq!(res.purchase_id, purchase_id);
    assert_eq!(res.products_count, 2);
    assert_eq!(res.units_received, d("48"));
    assert_eq!(res.document.summary.status, "CONFIRMADO");
    assert_eq!(res.document.summary.purchase_id, Some(purchase_id));

    // Stock = qty × pack_factor; costo = (caja − descuento + ICL) / factor.
    assert_eq!(stock_of(&t, t.aguardiente).await, (d("24"), d("42600")));
    assert_eq!(stock_of(&t, t.ron).await, (d("24"), d("26000")));

    let status: String = sqlx::query_scalar(
        "select tm.tima_codigo::text from purchase_receipts pr
           join tbl_tipos_maestra tm on tm.tima_id = pr.status_id where pr.id = $1",
    )
    .bind(purchase_id)
    .fetch_one(&t.admin)
    .await
    .unwrap();
    assert_eq!(status, "RECIBIDA");

    let mem: Vec<(Uuid, Option<String>, Option<String>, Decimal, i32)> = sqlx::query_as(
        "select product_id, supplier_code, description_norm, pack_factor, times_confirmed
           from supplier_products where supplier_id = $1 order by supplier_code",
    )
    .bind(t.supplier_lic)
    .fetch_all(&t.admin)
    .await
    .unwrap();
    let ag = mem.iter().find(|m| m.0 == t.aguardiente).unwrap();
    assert_eq!(ag.1.as_deref(), Some("AG750"));
    assert_eq!(
        ag.2.as_deref(),
        Some("aguardiente antioqueno 750 ml cj x12")
    );
    assert_eq!(ag.3, d("12"));
    assert_eq!(ag.4, 1);
    let ron = mem.iter().find(|m| m.0 == t.ron).unwrap();
    assert_eq!(ron.4, 2);

    // Dos veces: 409.
    let again = service::confirm(&t.app, &c, doc.summary.id, req)
        .await
        .err()
        .unwrap();
    assert_eq!(code_of(again), "documento_ya_confirmado");

    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

#[tokio::test]
async fn cajero_no_ve_costos_y_confirma_con_el_costo_leido() {
    let Some(t) = setup().await else { return };
    let c = claims(t.cashier, Some(t.tenant), Some(t.branch));
    let s = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/xml", DIRECTA.as_bytes()),
    )
    .await
    .unwrap();
    assert_eq!(s.total, None);
    let doc = service::get(&t.app, &c, s.id).await.unwrap();
    assert!(!doc.can_see_costs);
    assert_eq!(doc.subtotal, None);
    assert_eq!(doc.tax_total, None);
    assert_eq!(doc.checks.lines_sum, None);
    for l in &doc.lines {
        assert_eq!(l.unit_cost, None);
        assert_eq!(l.discount, None);
        assert_eq!(l.line_total, None);
        assert!(l.cost_alert.is_none());
    }
    // El JSON también: montos en null.
    let v: Value = serde_json::to_value(&doc).unwrap();
    assert_eq!(v["total"], Value::Null);
    assert_eq!(v["lines"][1]["unit_cost"], Value::Null);

    // Confirma: el costo que manda se ignora y se usa el leído (2.000).
    let mut arroz = line(doc.lines[1].id, t.arroz, "10", "1");
    arroz.unit_cost = Some(d("1"));
    let gaseosa = line(doc.lines[0].id, t.gaseosa, "3", "6");
    let res = service::confirm(
        &t.app,
        &c,
        s.id,
        ConfirmRequest {
            id: Uuid::new_v4(),
            supplier: ConfirmSupplier::Existing {
                supplier_id: t.supplier_dist,
            },
            location_id: None,
            lines: vec![gaseosa, arroz],
        },
    )
    .await
    .unwrap();
    assert_eq!(res.units_received, d("28"));
    assert_eq!(res.document.summary.total, None);
    assert_eq!(stock_of(&t, t.arroz).await, (d("10"), d("2000")));
    // 15.000 la paca de 6
    assert_eq!(stock_of(&t, t.gaseosa).await, (d("18"), d("2500")));
    // La línea del huevo se omitió: no entró.
    assert_eq!(res.document.lines[2].product_id, None);
    let gaseosa_line = &res.document.lines[0];
    assert_eq!(gaseosa_line.match_method.as_deref(), Some("MANUAL"));

    // Sin product_id ni producto nuevo: 422.
    let s2 = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "application/xml", LICORES.as_bytes()),
    )
    .await
    .unwrap();
    let doc2 = service::get(&t.app, &c, s2.id).await.unwrap();
    let mut bad = line(doc2.lines[0].id, t.aguardiente, "1", "12");
    bad.product_id = None;
    let err = service::confirm(
        &t.app,
        &c,
        s2.id,
        ConfirmRequest {
            id: Uuid::new_v4(),
            supplier: ConfirmSupplier::Existing {
                supplier_id: t.supplier_lic,
            },
            location_id: None,
            lines: vec![bad],
        },
    )
    .await
    .err()
    .unwrap();
    assert_eq!(code_of(err), "linea_sin_producto");
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

#[tokio::test]
async fn factura_ya_confirmada_del_mismo_proveedor_da_409() {
    let Some(t) = setup().await else { return };
    let c = claims(t.owner, Some(t.tenant), None);
    let doc = upload_licores(&t).await;
    service::confirm(
        &t.app,
        &c,
        doc.summary.id,
        ConfirmRequest {
            id: Uuid::new_v4(),
            supplier: ConfirmSupplier::Existing {
                supplier_id: t.supplier_lic,
            },
            location_id: None,
            lines: vec![line(doc.lines[0].id, t.aguardiente, "2", "12")],
        },
    )
    .await
    .unwrap();
    // Otro documento con el mismo número (foto de la misma factura).
    let other = Uuid::new_v4();
    sqlx::query(
        "insert into supplier_documents
           (id, tenant_id, branch_id, source, status_id, file_sha256, created_by, invoice_number, supplier_id)
         values ($1, $2, $3, 'FOTO', public.tipo_id('DOC_PROVEEDOR', 'POR_REVISAR'), $4, $5, 'LDG-20871', $6)",
    )
    .bind(other)
    .bind(t.tenant)
    .bind(t.branch)
    .bind(format!("{:064x}", 7))
    .bind(t.owner)
    .bind(t.supplier_lic)
    .execute(&t.admin)
    .await
    .unwrap();
    let detail = service::get(&t.app, &c, other).await.unwrap();
    assert!(detail.checks.duplicate_purchase_id.is_some());
    let mut manual = line(Uuid::nil(), t.aguardiente, "1", "1");
    manual.line_id = None;
    let err = service::confirm(
        &t.app,
        &c,
        other,
        ConfirmRequest {
            id: Uuid::new_v4(),
            supplier: ConfirmSupplier::Existing {
                supplier_id: t.supplier_lic,
            },
            location_id: None,
            lines: vec![manual],
        },
    )
    .await
    .err()
    .unwrap();
    assert_eq!(code_of(err), "factura_duplicada");
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

#[tokio::test]
async fn rls_entre_negocios() {
    let Some(t) = setup().await else { return };
    let doc = upload_licores(&t).await;

    let tenant_b = seed_tenant(&t.admin).await;
    let branch_b = seed_branch(&t.admin, tenant_b).await;
    let owner_b = seed_user(&t.admin).await;
    seed_membership(&t.admin, tenant_b, None, owner_b, "DUENO").await;
    let cb = claims(owner_b, Some(tenant_b), None);

    let err = service::get(&t.app, &cb, doc.summary.id)
        .await
        .err()
        .unwrap();
    assert_eq!(code_of(err), "not_found");
    let err = service::file(&t.app, &cb, doc.summary.id, 1)
        .await
        .err()
        .unwrap();
    assert_eq!(code_of(err), "not_found");
    let list = service::list(&t.app, &cb, ListQuery::default())
        .await
        .unwrap();
    assert!(list.is_empty());
    // La sede de otro negocio: 403.
    let err = service::upload(
        &t.app,
        &cb,
        upload_req(t.branch, "application/xml", LICORES.as_bytes()),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(code_of(err), "forbidden");
    // La misma factura en otro negocio no es duplicado.
    let s = service::upload(
        &t.app,
        &cb,
        upload_req(branch_b, "application/xml", LICORES.as_bytes()),
    )
    .await
    .unwrap();
    assert_ne!(s.id, doc.summary.id);
    assert_eq!(s.duplicate_of, None);
    assert_eq!(s.supplier_id, None, "el proveedor de A no se ve en B");

    // Sin permiso: un mesero no recibe compras.
    let waiter = seed_user(&t.admin).await;
    seed_membership(&t.admin, t.tenant, Some(t.branch), waiter, "MESERO").await;
    let err = service::get(
        &t.app,
        &claims(waiter, Some(t.tenant), Some(t.branch)),
        doc.summary.id,
    )
    .await
    .err()
    .unwrap();
    assert_eq!(code_of(err), "forbidden");

    cleanup(&t.admin, tenant_b, &[owner_b]).await;
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier, waiter]).await;
}

#[tokio::test]
async fn foto_sin_llave_responde_ia_no_configurada() {
    let Some(t) = setup().await else { return };
    if AiConfig::is_configured() {
        eprintln!("hay ANTHROPIC_API_KEY: se salta la prueba sin llave");
        cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
        return;
    }
    let c = claims(t.owner, Some(t.tenant), None);
    let err = service::upload(
        &t.app,
        &c,
        upload_req(t.branch, "image/jpeg", &[0xFF, 0xD8, 0xFF, 0xE0, 9]),
    )
    .await
    .err()
    .unwrap();
    assert_eq!(code_of(err), "ia_no_configurada");
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}

// ------------------------------------------------- worker + Claude falso

async fn fake_claude(reply: Value) -> String {
    use axum::Router;
    use axum::routing::post;
    let app = Router::new().route(
        "/v1/messages",
        post(move || {
            let reply = reply.clone();
            async move { axum::Json(reply) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[tokio::test]
async fn worker_lee_la_foto_con_claude_falso() {
    let Some(t) = setup().await else { return };
    let model_out = json!({
        "supplier": { "name": "Licores Del Guajiro", "nit": "900456789", "dv": "4" },
        "invoice_number": "LDG-30001",
        "issue_date": null,
        "cufe": null,
        "subtotal": { "raw": "$ 960.000", "value": "960000" },
        "tax_total": { "raw": null, "value": null },
        "total": { "raw": "$ 960.000", "value": "960000" },
        "prices_include_tax": false,
        "lines": [{
            "code": null, "barcode": "7702049000123", "description": "AGUARDIENTE ANTIOQ 750",
            "quantity": { "raw": "2", "value": "2" }, "unit": "CJ X12",
            "unit_price": { "raw": "480.000", "value": "480000" },
            "discount": { "raw": null, "value": null }, "tax_rate": "0",
            "line_total": { "raw": "960.000", "value": "960000" }, "pack_hint": 12
        }],
        "low_confidence": ["linea 1 quantity"],
        "unreadable": false
    });
    let url = fake_claude(json!({
        "id": "msg_x", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
        "stop_reason": "end_turn",
        "content": [{ "type": "text", "text": model_out.to_string() }]
    }))
    .await;
    let cfg = AiConfig {
        api_key: "llave-de-prueba".into(),
        model: "claude-opus-5-5".into(),
        base_url: url,
        retry_delay: Duration::from_millis(5),
        timeout: Duration::from_secs(5),
    };

    // Foto en PROCESANDO, como la deja el POST cuando hay llave.
    let id = Uuid::new_v4();
    sqlx::query(
        "insert into supplier_documents
           (id, tenant_id, branch_id, source, status_id, file_sha256, created_by, processing_since)
         values ($1, $2, $3, 'FOTO', public.tipo_id('DOC_PROVEEDOR', 'PROCESANDO'), $4, $5, now())",
    )
    .bind(id)
    .bind(t.tenant)
    .bind(t.branch)
    .bind(format!("{:064x}", 99))
    .bind(t.owner)
    .execute(&t.admin)
    .await
    .unwrap();
    sqlx::query(
        "insert into supplier_document_files (document_id, tenant_id, branch_id, page, mime, data)
         values ($1, $2, $3, 1, 'image/jpeg', $4)",
    )
    .bind(id)
    .bind(t.tenant)
    .bind(t.branch)
    .bind(vec![0xFFu8, 0xD8, 0xFF, 0xE0])
    .execute(&t.admin)
    .await
    .unwrap();

    // Otras pruebas pueden tener documentos en cola: se procesa hasta tomar este.
    for _ in 0..5 {
        worker::process_due(&t.app, &cfg, 10).await.unwrap();
        let status: String = sqlx::query_scalar(
            "select tm.tima_codigo::text from supplier_documents d
               join tbl_tipos_maestra tm on tm.tima_id = d.status_id where d.id = $1",
        )
        .bind(id)
        .fetch_one(&t.admin)
        .await
        .unwrap();
        if status != "PROCESANDO" {
            break;
        }
    }
    let c = claims(t.owner, Some(t.tenant), None);
    let doc = service::get(&t.app, &c, id).await.unwrap();
    assert_eq!(doc.summary.status, "POR_REVISAR", "{:?}", doc.summary.error);
    assert_eq!(doc.summary.supplier_id, Some(t.supplier_lic));
    assert_eq!(doc.pages, 1);
    assert_eq!(doc.lines[0].product_id, Some(t.aguardiente));
    assert_eq!(doc.lines[0].pack_factor, d("12"));
    assert_eq!(doc.lines[0].low_confidence, vec!["qty".to_string()]);
    let (mime, data) = service::file(&t.app, &c, id, 1).await.unwrap();
    assert_eq!(mime, "image/jpeg");
    assert_eq!(data.len(), 4);
    let model: Option<String> =
        sqlx::query_scalar("select model from supplier_documents where id = $1")
            .bind(id)
            .fetch_one(&t.admin)
            .await
            .unwrap();
    assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
    cleanup(&t.admin, t.tenant, &[t.owner, t.cashier]).await;
}
