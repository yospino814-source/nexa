pub mod accounts;
pub mod assistant;
mod audit;
pub mod auth;
pub mod authn;
mod cash;
pub mod cash_reconciliation;
mod catalog;
pub mod coupons;
pub mod credit;
pub mod csv_import;
pub mod customers;
mod db;
pub mod delivery;
mod error;
pub mod expenses;
pub mod fiscal;
mod inventory;
pub mod invitations;
pub mod locations;
pub mod money;
pub mod onboarding;
pub mod options;
mod orders;
pub mod outbox;
pub mod payables;
pub mod permissions;
pub mod pin;
pub mod pricing;
mod procurement;
pub mod product_images;
pub mod products;
pub mod promotions;
pub mod receivables;
pub mod refunds;
pub mod registers;
pub mod reports;
pub mod routes;
mod sales;
pub mod sales_history;
pub mod security;
pub mod sequences;
pub mod settings;
pub mod supplier_documents;
mod tenancy;
pub mod tiers;
pub mod users;
pub mod whatsapp;

#[cfg(test)]
mod cash_payables_db_tests;
#[cfg(test)]
mod db_tests;
#[cfg(test)]
mod pos_delivery_db_tests;
#[cfg(test)]
mod supplier_documents_db_tests;
#[cfg(test)]
mod test_support;

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use sqlx::PgPool;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

use crate::auth::JwtValidator;
use crate::authn::AuthnConfig;

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub jwt: JwtValidator,
    pub authn: Arc<AuthnConfig>,
}

/// Tiempo maximo de un request antes de responder 408.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

fn app(state: AppState) -> Router {
    routes::router()
        .layer(
            tower_governor::GovernorLayer::new(security::api_limiter())
                .error_handler(security::too_many),
        )
        .layer(security::header_layers())
        .layer(TimeoutLayer::with_status_code(
            StatusCode::REQUEST_TIMEOUT,
            REQUEST_TIMEOUT,
        ))
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("nexi-tools") {
        println!("{}", assistant::remote::catalog());
        return Ok(());
    }
    dotenvy::dotenv().ok();
    auth::init_crypto();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nexa_backend=info,tower_http=info".into()),
        )
        .init();

    let database_url = std::env::var("DATABASE_URL")?;
    let jwt_secret = std::env::var("AUTH_JWT_SECRET")
        .map_err(|_| anyhow::anyhow!("falta AUTH_JWT_SECRET (mínimo 32 caracteres)"))?;
    let port: u16 = match std::env::var("PORT") {
        Ok(p) => p.parse()?,
        Err(_) => 8080,
    };
    let max_connections: u32 = match std::env::var("DB_MAX_CONNECTIONS") {
        Ok(n) => n.parse()?,
        Err(_) => 5,
    };

    let pool = db::connect(&database_url, max_connections).await?;
    fiscal::spawn_worker(pool.clone());
    supplier_documents::worker::spawn_worker(pool.clone());
    let jwt = JwtValidator::new(&jwt_secret)?;
    let authn = Arc::new(AuthnConfig::from_env());

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("listening on {addr}");
    axum::serve(
        listener,
        app(AppState { pool, jwt, authn }).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;
    Ok(())
}

/// Termina de atender los requests en curso al recibir Ctrl+C / SIGTERM.
async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c().await.ok();
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutting down");
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    fn test_router() -> Router {
        auth::init_crypto();
        // Pool perezoso: no abre conexion, solo sirve para construir el router.
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://user:pass@localhost:5432/db")
            .expect("lazy pool");
        let jwt = JwtValidator::for_tests();
        let authn = Arc::new(AuthnConfig::for_tests());
        app(AppState { pool, jwt, authn })
    }

    #[tokio::test]
    async fn health_returns_ok() {
        let response = test_router()
            .oneshot(
                Request::builder()
                    .uri("/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(json["status"], "ok");
    }

    #[tokio::test]
    async fn context_without_token_is_unauthorized() {
        let response = test_router()
            .oneshot(
                Request::builder()
                    .uri("/v1/context")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn context_with_malformed_token_is_unauthorized() {
        let response = test_router()
            .oneshot(
                Request::builder()
                    .uri("/v1/context")
                    .header("authorization", "Bearer not.a.jwt")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    #[tokio::test]
    async fn login_attempt_without_token_is_not_unauthorized() {
        let response = test_router()
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/v1/auth/login-attempt")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"email":""}"#))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[tokio::test]
    async fn responses_carry_security_headers() {
        let response = test_router()
            .oneshot(
                Request::builder()
                    .uri("/v1/health")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let h = response.headers();
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["x-frame-options"], "DENY");
        assert_eq!(h["cache-control"], "no-store");
    }

    #[tokio::test]
    async fn login_attempt_is_rate_limited_with_json_429() {
        let router = test_router();
        let mut last = StatusCode::OK;
        for _ in 0..6 {
            let response = router
                .clone()
                .oneshot(
                    Request::builder()
                        .method("POST")
                        .uri("/v1/auth/login-attempt")
                        .header("content-type", "application/json")
                        .body(Body::from(r#"{"email":""}"#))
                        .unwrap(),
                )
                .await
                .unwrap();
            last = response.status();
            if last == StatusCode::TOO_MANY_REQUESTS {
                assert!(response.headers().contains_key("retry-after"));
                let body = response.into_body().collect().await.unwrap().to_bytes();
                let v: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert!(v["error"].as_str().unwrap().contains("demasiadas"));
                break;
            }
        }
        assert_eq!(last, StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn protected_routes_require_token_and_answer_json() {
        for (method, uri) in [
            ("POST", "/v1/sales"),
            ("POST", "/v1/cash-sessions"),
            (
                "GET",
                "/v1/cash-sessions/current?branch_id=00000000-0000-0000-0000-000000000000",
            ),
            ("POST", "/v1/orders"),
            (
                "GET",
                "/v1/inventory/movements?branch_id=00000000-0000-0000-0000-000000000000",
            ),
            ("GET", "/v1/suppliers"),
            ("POST", "/v1/suppliers"),
            ("GET", "/v1/purchases"),
            ("POST", "/v1/purchases"),
            ("GET", "/v1/permissions"),
            (
                "GET",
                "/v1/settings?branch_id=00000000-0000-0000-0000-000000000000",
            ),
            ("GET", "/v1/audit"),
            ("GET", "/v1/reports/dashboard"),
            ("GET", "/v1/reports/sales-by-day"),
            ("GET", "/v1/reports/sales-by-product"),
            ("GET", "/v1/reports/sales-by-category"),
            ("GET", "/v1/reports/sales-by-cashier"),
            ("GET", "/v1/reports/sales-by-method"),
            ("GET", "/v1/reports/sales-heatmap"),
            ("GET", "/v1/reports/inventory-valuation"),
            ("GET", "/v1/reports/inventory-rotation"),
            ("GET", "/v1/reports/purchases-by-supplier"),
            ("GET", "/v1/users"),
        ] {
            let response = test_router()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri(uri)
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(
                response.status(),
                StatusCode::UNAUTHORIZED,
                "{method} {uri}"
            );
            let body = response.into_body().collect().await.unwrap().to_bytes();
            let json: serde_json::Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(json["error"], "unauthorized");
        }
    }
}
