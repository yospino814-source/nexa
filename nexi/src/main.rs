mod auth;
mod chat;
mod connector;
mod guardrails;
mod providers;
mod store;
use auth::Identity;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use providers::NexiConfig;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

#[derive(Clone)]
struct App {
    db: PgPool,
    http: reqwest::Client,
    cfg: NexiConfig,
    turns: std::sync::Arc<tokio::sync::Semaphore>,
}
impl App {
    fn new(db: PgPool) -> anyhow::Result<Self> {
        let cfg = NexiConfig::from_env();
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(cfg.timeout)
            .build()?;
        Ok(Self {
            db,
            http,
            cfg,
            turns: std::sync::Arc::new(tokio::sync::Semaphore::new(4)),
        })
    }
}
#[derive(Debug)]
struct Error(StatusCode);
impl From<StatusCode> for Error {
    fn from(s: StatusCode) -> Self {
        Self(s)
    }
}
impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        if matches!(e, sqlx::Error::RowNotFound) {
            return Self(StatusCode::NOT_FOUND);
        }
        eprintln!(
            "Database error {:?}",
            e.as_database_error().and_then(|v| v.code())
        );
        Self(StatusCode::INTERNAL_SERVER_ERROR)
    }
}
impl IntoResponse for Error {
    fn into_response(self) -> Response {
        (
            self.0,
            Json(json!({"error":"nexi_request_failed","message":match self.0{
 StatusCode::TOO_MANY_REQUESTS=>"Se alcanzó el límite diario.",
 StatusCode::SERVICE_UNAVAILABLE=>"No hay proveedores disponibles.",
 _=>"No se pudo completar la consulta."}})),
        )
            .into_response()
    }
}
type Reply = Result<Json<Value>, Error>;

async fn health(State(a): State<App>) -> Reply {
    sqlx::query("select 1").execute(&a.db).await?;
    Ok(Json(json!({"ok":true})))
}
fn router(a: App) -> Router {
    Router::new()
        .route("/v1/conversations", get(store::list).post(store::create))
        .route("/v1/conversations/{id}", get(store::one))
        .route(
            "/v1/conversations/{id}/messages",
            get(store::messages).post(chat::send),
        )
        .route("/v1/conversations/{id}/archive", post(store::archive))
        .route("/v1/chat", post(chat::legacy))
        .route("/v1/graph", get(store::graph).post(store::replace))
        .route("/v1/graph/refresh", post(store::refresh))
        .route("/v1/usage", get(store::usage))
        .route_layer(axum::middleware::from_fn_with_state(
            a.clone(),
            auth::authenticate,
        ))
        .route("/v1/health", get(health))
        .with_state(a)
}
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let db = PgPool::connect(&std::env::var("DATABASE_URL")?).await?;
    sqlx::migrate!().run(&db).await?;
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, name] if cmd == "create-project" => return auth::create(&db, name).await,
        [cmd, id, endpoint] if cmd == "register-tools" => {
            return connector::register(&db, id.parse()?, endpoint).await;
        }
        [] => (),
        _ => {
            anyhow::bail!("create-project NAME | register-tools PROJECT_UUID ENDPOINT < tools.json")
        }
    }
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8090").await?;
    axum::serve(listener, router(App::new(db)?)).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
