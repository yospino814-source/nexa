//! Microservicio de soporte de Nexa: responde dudas de visitantes públicos
//! sobre la plataforma usando un LLM y un corpus de conocimiento versionado.
//!
//! Alcance: sólo el bot público de la landing. No hay tenant, no hay JWT y no
//! se consulta la base de ningún negocio.

pub mod chat;
pub mod config;
pub mod corpus;
pub mod limitador;
pub mod llm;

use std::sync::Arc;
use std::time::Duration;

use axum::{Json, Router, extract::State, routing::get, routing::post};
use serde_json::json;

use crate::config::Config;
use crate::corpus::Corpus;
use crate::limitador::Limiter;
use crate::llm::LlmClient;

/// Estado compartido del servicio: configuración, corpus validado, cliente del
/// modelo y los contadores de anti-abuso.
pub struct AppState {
    pub config: Config,
    pub corpus: Arc<Corpus>,
    pub llm: Option<Arc<LlmClient>>,
    pub limiter: Arc<Limiter>,
}

impl AppState {
    pub fn new(config: Config, corpus: Corpus, llm: Option<LlmClient>) -> Self {
        let limiter = Limiter::new(
            config.rate_per_ip,
            Duration::from_secs(config.rate_window_secs),
            config.daily_token_budget,
        );

        Self {
            config,
            corpus: Arc::new(corpus),
            llm: llm.map(Arc::new),
            limiter: Arc::new(limiter),
        }
    }
}

pub fn app(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/v1/health", get(health))
        .route("/v1/soporte/config", get(config_publica))
        .route("/v1/soporte/chat", post(chat::chat))
        .with_state(state)
}

/// Lo mínimo que necesita el widget para hablar con el bot. El secreto de
/// Turnstile no sale nunca de acá; la sitekey es pública.
async fn config_publica(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "turnstile_site_key": state.config.turnstile_site_key,
    }))
}

async fn health(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "llm": state.config.llm_status(),
        "enabled": state.config.enabled,
        "turnstile": state.config.turnstile_secret.is_some(),
        "corpus": {
            "sections": state.corpus.len(),
            "bytes": state.corpus.bytes(),
        },
        "tokens_del_dia": state.limiter.tokens_del_dia(),
    }))
}
