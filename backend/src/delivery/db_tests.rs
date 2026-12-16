//! Pruebas de Domicilios P0: máquina de estados + ciclo completo HTTP/BD real
//! (zonas, tarifa server-side, domiciliarios, turnos, recomendación, asignación,
//! portal repartidor, recaudo COD y cierre de liquidación).

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use super::{JobStatus, can_transition};
use crate::AppState;
use crate::auth::JwtValidator;
use crate::authn::AuthnConfig;
use crate::test_support::*;

#[test]
fn state_machine_enforces_valid_and_terminal_transitions() {
    use JobStatus::*;
    assert!(can_transition(WaitingForAssignment, Assigned));
    assert!(can_transition(Assigned, Accepted));
    assert!(can_transition(Assigned, WaitingForAssignment)); // rechazo
    assert!(can_transition(Accepted, PickedUp));
    assert!(can_transition(PickedUp, InTransit));
    assert!(can_transition(PickedUp, Delivered));
    assert!(can_transition(InTransit, Arrived));
    assert!(can_transition(Arrived, Delivered));
    assert!(can_transition(InTransit, DeliveryFailed));
    assert!(can_transition(DeliveryFailed, Returning));
    assert!(can_transition(Returning, ReturnedToStore));

    // Terminales no admiten más cambios (evita doble cierre).
    assert!(!can_transition(Delivered, Cancelled));
    assert!(!can_transition(Delivered, Delivered));
    assert!(!can_transition(Cancelled, Assigned));
    assert!(!can_transition(ReturnedToStore, WaitingForAssignment));
    // No se puede saltar directo de WAITING_FOR_ASSIGNMENT a DELIVERED.
    assert!(!can_transition(WaitingForAssignment, Delivered));
}

async fn req_json(
    app: &axum::Router,
    method: Method,
    uri: &str,
    token: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder()
        .method(method)
        .uri(uri)
        .header("authorization", format!("Bearer {token}"));
    let body = if let Some(b) = body {
        builder = builder.header("content-type", "application/json");
        Body::from(b.to_string())
    } else {
        Body::empty()
    };
    let resp = app
        .clone()
        .oneshot(builder.body(body).unwrap())
        .await
        .unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let json = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, json)
}

#[tokio::test]
async fn delivery_p0_end_to_end() {
    let (Some(admin), Some(app_pool)) = (admin_pool().await, app_pool().await) else {
        eprintln!("sin NEXA_TEST_DATABASE_URL: se salta delivery_p0_end_to_end");
        return;
    };

    let tenant = seed_tenant(&admin).await;
    let branch = seed_branch(&admin, tenant).await;
    let owner = seed_user(&admin).await;
    let driver_user = seed_user(&admin).await;
    seed_membership(&admin, tenant, None, owner, "DUENO").await;
    seed_membership(&admin, tenant, Some(branch), driver_user, "DOMICILIARIO").await;

    let jwt = JwtValidator::for_tests();
    let owner_token = jwt.issue(owner).unwrap();
    let driver_token = jwt.issue(driver_user).unwrap();

    let register: Uuid = sqlx::query_scalar("select id from cash_registers where branch_id = $1 and code = 'CAJA-1'")
        .bind(branch).fetch_one(&admin).await.unwrap();
    crate::cash::open(&app_pool, &claims(owner, Some(tenant), Some(branch)), branch, register, rust_decimal::Decimal::ZERO)
        .await.unwrap();
    let state = AppState {
        pool: app_pool,
        jwt,
        authn: Arc::new(AuthnConfig::for_tests()),
    };
    let app = crate::app(state);

    // 1. Configuración y zona con envío gratis desde 50.000
    let (st, zone) = req_json(
        &app,
        Method::POST,
        "/v1/delivery/zones",
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "name": "Centro",
            "fee": "5000",
            "min_order": "10000",
            "free_from": "50000",
            "eta_min": 15,
            "eta_max": 35,
            "neighborhoods": ["Centro", "La Candelaria"]
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "crear zona: {zone}");
    let zone_id = zone["id"].as_str().unwrap();

    // 2. Crear domiciliario vinculado al usuario DOMICILIARIO y abrir turno
    let (st, courier) = req_json(
        &app,
        Method::POST,
        "/v1/delivery/couriers",
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "user_id": driver_user,
            "display_name": "Carlos Moto",
            "phone": "3001234567",
            "vehicle_type": "MOTORCYCLE",
            "vehicle_plate": "ABC12D",
            "commission_fixed": "2500"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "crear domiciliario: {courier}");
    let courier_id = courier["id"].as_str().unwrap();

    let (st, shift) = req_json(
        &app,
        Method::POST,
        &format!("/v1/delivery/couriers/{courier_id}/shift"),
        &driver_token,
        Some(json!({ "branch_id": branch, "action": "START" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "abrir turno como domiciliario: {shift}");
    assert_eq!(shift["status"], "ACTIVE");

    // 3. Recomendación de despacho debe listar al domiciliario activo
    let (st, recs) = req_json(
        &app,
        Method::GET,
        &format!("/v1/delivery/dispatch/recommendations?branch_id={branch}"),
        &owner_token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(recs.as_array().unwrap().len(), 1);
    assert_eq!(recs[0]["available"], true);

    // 4. Crear entrega con idempotency_key y verificar tarifa calculada por el servidor (5.000)
    let idem = Uuid::new_v4().to_string();
    let (st, job) = req_json(
        &app,
        Method::POST,
        "/v1/delivery/jobs",
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "source_channel": "WHATSAPP",
            "customer_name": "Laura Gómez",
            "customer_phone": "3105550000",
            "address_text": "Cra 7 # 12-34",
            "neighborhood": "Centro",
            "zone_id": zone_id,
            "order_total": "25000",
            "cod_expected": "30000",
            "idempotency_key": idem
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "crear entrega: {job}");
    assert_eq!(job["delivery_fee"], "5000.00");
    assert_eq!(job["status"], "WAITING_FOR_ASSIGNMENT");
    let job_id = job["id"].as_str().unwrap();

    // Repetir con la misma idempotency_key devuelve la misma entrega (200 OK)
    let (st, job_dup) = req_json(
        &app,
        Method::POST,
        "/v1/delivery/jobs",
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "customer_name": "Laura Gómez",
            "address_text": "Cra 7 # 12-34",
            "zone_id": zone_id,
            "order_total": "25000",
            "cod_expected": "30000",
            "idempotency_key": idem
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(job_dup["id"], job["id"]);

    // 5. Asignar domiciliario
    let (st, assigned) = req_json(
        &app,
        Method::POST,
        &format!("/v1/delivery/jobs/{job_id}/assign"),
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "courier_id": courier_id,
            "mode": "SUGGESTED",
            "expected_version": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "asignar: {assigned}");
    assert_eq!(assigned["status"], "ASSIGNED");
    assert_eq!(assigned["version"], 2);

    // 6. Portal repartidor ve su entrega asignada
    let (st, my_jobs) = req_json(
        &app,
        Method::GET,
        &format!("/v1/delivery/courier/me/jobs?branch_id={branch}"),
        &driver_token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mis entregas: {my_jobs}");
    assert_eq!(my_jobs["jobs"].as_array().unwrap().len(), 1);

    // 7. Flujo repartidor: ACCEPTED -> PICKED_UP -> DELIVERED con recaudo COD + propina
    for next in ["ACCEPTED", "PICKED_UP"] {
        let (st, res) = req_json(
            &app,
            Method::POST,
            &format!("/v1/delivery/jobs/{job_id}/transition"),
            &driver_token,
            Some(json!({ "branch_id": branch, "to_status": next })),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "transición {next}: {res}");
    }

    let (st, _) = req_json(
        &app, Method::POST, &format!("/v1/delivery/jobs/{job_id}/transition"), &driver_token,
        Some(json!({"branch_id": branch, "to_status": "DELIVERED", "proof_note": "Entrega", "cash_collected": "30000", "change_given": "1", "tip_collected": "2000"})),
    ).await;
    assert!(st.is_client_error(), "Se aceptó un faltante: {st}");

    let (st, delivered) = req_json(
        &app,
        Method::POST,
        &format!("/v1/delivery/jobs/{job_id}/transition"),
        &driver_token,
        Some(json!({
            "branch_id": branch,
            "to_status": "DELIVERED",
            "proof_note": "Recibió Laura en portería",
            "cash_collected": "35000",
            "change_given": "5000",
            "tip_collected": "2000"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "entregar: {delivered}");
    assert_eq!(delivered["status"], "DELIVERED");

    // No se puede volver a cerrar ni cancelar
    let (st, _) = req_json(
        &app,
        Method::POST,
        &format!("/v1/delivery/jobs/{job_id}/transition"),
        &owner_token,
        Some(json!({ "branch_id": branch, "to_status": "CANCELLED", "note": "doble cierre" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 8. Previsualización y cierre de liquidación COD
    let sale_path = format!("/v1/delivery/jobs/{job_id}/sale");
    let sale_body = json!({"branch_id": branch, "order_tax": "EXENTO", "fee_tax": "EXENTO"});
    for expected in [StatusCode::OK, StatusCode::CONFLICT] {
        let (st, result) = req_json(&app, Method::POST, &sale_path, &owner_token, Some(sale_body.clone())).await;
        assert_eq!(st, expected, "Venta de domicilio: {result}");
    }
    let count: i64 = sqlx::query_scalar("select count(*) from orders o join delivery_jobs j on j.source_order_id=o.id where j.id=$1 and o.paid_amount=30000")
        .bind(Uuid::parse_str(job_id).unwrap()).fetch_one(&admin).await.unwrap();
    assert_eq!(count, 1);

    for (fixed, expected) in [("0", "5000.00"), ("2500", "2500.00")] {
        let (st, _) = req_json(&app, Method::PUT, &format!("/v1/delivery/couriers/{courier_id}"),
            &owner_token, Some(json!({"branch_id": branch, "commission_fixed": fixed, "document_last4": "0123"}))).await;
        assert_eq!(st, StatusCode::OK);
        let (st, totals) = req_json(&app, Method::GET,
            &format!("/v1/delivery/couriers/{courier_id}/settlement-preview?branch_id={branch}"),
            &owner_token, None).await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(totals["commission_total"], expected);
    }
    let (st, preview) = req_json(
        &app,
        Method::GET,
        &format!("/v1/delivery/couriers/{courier_id}/settlement-preview?branch_id={branch}"),
        &owner_token,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "preview: {preview}");
    assert_eq!(preview["jobs_delivered"], 1);
    assert_eq!(preview["expected_cash"], "30000.00");
    assert_eq!(preview["tips_total"], "2000.00");
    assert_eq!(preview["commission_total"], "2500.00");

    let (st, settlement) = req_json(
        &app,
        Method::POST,
        "/v1/delivery/settlements",
        &owner_token,
        Some(json!({
            "branch_id": branch,
            "courier_id": courier_id,
            "counted_cash": "30000",
            "note": "Cuadre perfecto",
            "close_shift": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "liquidación: {settlement}");
    assert_eq!(
        settlement["difference"]
            .as_str()
            .unwrap()
            .parse::<rust_decimal::Decimal>()
            .unwrap(),
        rust_decimal::Decimal::ZERO
    );
}
