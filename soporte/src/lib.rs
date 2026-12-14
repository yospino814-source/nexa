//! Microservicio de soporte de Nexa: responde dudas de visitantes públicos
//! sobre la plataforma usando un LLM y un corpus de conocimiento versionado.
//!
//! Alcance: sólo el bot público de la landing. No hay tenant, no hay JWT y no
//! se consulta la base de ningún negocio.

pub mod chat;
pub mod config;
pub mod corpus;
pub mod guardrails;
pub mod limitador;
pub mod llm;
mod orientacion;
mod tarifas;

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
        let limiter = Limiter::with_limits(
            config.rate_per_ip,
            Duration::from_secs(config.rate_window_secs),
            config.daily_token_budget,
            config.global_rate_per_window,
            config.session_max_turns,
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
    let router = Router::new()
        .route("/v1/health", get(health))
        .route("/v1/soporte/config", get(config_publica))
        .route("/v1/soporte/chat", post(chat::chat))
        .route("/v1/soporte/conocimiento/{tema}", get(conocimiento))
        .with_state(state);

    // Página de prueba con el chat real, para mirar a mano cómo responde el
    // bot. Va detrás de `debug_assertions`: el binario de release que corre en
    // Docker no la incluye, así que no agrega superficie en producción.
    #[cfg(debug_assertions)]
    let router = router.route("/pruebas/chat", get(chat_de_pruebas));

    router
}

#[cfg(debug_assertions)]
const CHAT_DE_PRUEBAS: &str = include_str!("../pruebas/chat.html");

#[cfg(debug_assertions)]
async fn chat_de_pruebas() -> axum::response::Html<&'static str> {
    axum::response::Html(CHAT_DE_PRUEBAS)
}

/// Lo mínimo que necesita el widget para hablar con el bot. El secreto de
/// Turnstile no sale nunca de acá; la sitekey es pública.
async fn config_publica(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    Json(json!({
        "turnstile_site_key": state.config.turnstile_site_key,
    }))
}

/// Lectura de documentos públicos para herramientas de n8n. No recibe conversaciones.
async fn conocimiento(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(tema): axum::extract::Path<String>,
) -> Result<Json<serde_json::Value>, axum::http::StatusCode> {
    use axum::http::StatusCode;
    if !state.config.enabled {
        return Err(StatusCode::SERVICE_UNAVAILABLE);
    }
    let ids: &[&str] = match tema.as_str() {
        "planes" => &["planes-y-precios"],
        "producto" => &[
            "que-es-nexa",
            "lo-que-todavia-no-esta",
            "primeros-pasos",
            "facturacion-electronica",
            "soporte",
        ],
        _ => return Err(StatusCode::NOT_FOUND),
    };
    let mut fuentes = Vec::new();
    let mut datos = json!({"tema":tema});
    for id in ids {
        let s = state
            .corpus
            .sections()
            .iter()
            .find(|s| s.id == *id)
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        if *id == "planes-y-precios" {
            let tabla = tarifas::tabla(s).ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
            datos["planes"] = json!(
                tabla
                    .into_iter()
                    .map(|(nombre, precio)| {
                        json!({"nombre":nombre,"mensual_cop_sin_iva":precio})
                    })
                    .collect::<Vec<_>>()
            );
        }
        fuentes
            .push(json!({"id":s.id,"titulo":s.title,"actualizado":s.updated,"contenido":s.body}));
    }
    datos["fuentes"] = json!(fuentes);
    Ok(Json(datos))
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

#[cfg(test)]
mod tests {
    use super::*;

    fn config_de_prueba(session_max_turns: u32) -> Config {
        Config {
            port: 8081,
            enabled: true,
            corpus_dir: "corpus".into(),
            corpus_max_bytes: 100_000,
            llm: None,
            turnstile_secret: None,
            turnstile_site_key: None,
            turnstile_url: crate::limitador::TURNSTILE_URL.to_string(),
            daily_token_budget: 1_000,
            rate_per_ip: 8,
            rate_window_secs: 3_600,
            global_rate_per_window: crate::limitador::MAX_GLOBAL,
            session_max_turns,
            trust_proxy: false,
            database_url: None,
        }
    }

    fn corpus_de_prueba() -> Corpus {
        let dir = std::env::temp_dir().join(format!(
            "corpus-lib-{}-{:?}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("reloj")
                .as_nanos(),
            std::thread::current().id()
        ));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("precios.md"),
            "---\nid: planes-y-precios\ntitulo: Planes y precios\nactualizado: 2026-12-06\npublico: true\n---\n\nInicio cuesta $50.000.\n",
        )
        .expect("archivo");
        let corpus = Corpus::load(&dir, 100_000).expect("corpus");
        std::fs::remove_dir_all(dir).ok();
        corpus
    }

    #[test]
    fn el_tope_por_sesion_sale_de_la_configuracion() {
        let state = AppState::new(config_de_prueba(1), corpus_de_prueba(), None);

        // Con el defecto de `Limiter::new` (30) esta segunda llamada pasaría.
        assert!(state.limiter.permitir_sesion("sesion-a"));
        assert!(!state.limiter.permitir_sesion("sesion-a"));
        assert!(state.limiter.permitir_sesion("sesion-b"));
    }
}
