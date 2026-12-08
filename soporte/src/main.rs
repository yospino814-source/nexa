use std::net::SocketAddr;
use std::sync::Arc;

use nexa_soporte::{AppState, app, config::Config, corpus::Corpus, llm::LlmClient};
use tracing::{info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Config::from_env()?;
    let corpus = Corpus::load(&config.corpus_dir, config.corpus_max_bytes)?;

    info!(
        corpus_sections = corpus.len(),
        corpus_bytes = corpus.bytes(),
        llm = config.llm_status(),
        enabled = config.enabled,
        "soporte arrancando"
    );

    if config.llm.is_none() {
        warn!("SUPPORT_LLM_API_KEY vacía: /v1/soporte/chat va a responder 503");
    }
    if config.turnstile_secret.is_none() {
        warn!("SUPPORT_TURNSTILE_SECRET vacía: verificación anti-bots desactivada");
    }
    if config.turnstile_mal_configurado() {
        return Err(
            "SUPPORT_TURNSTILE_SECRET configurado sin SUPPORT_TURNSTILE_SITE_KEY: el widget no puede pedir el token y el chat respondería 400 en todas las consultas".into(),
        );
    }
    if config.database_url.is_none() {
        warn!("DATABASE_URL vacía: no se guarda ninguna conversación");
    }

    let llm = match config.llm.clone() {
        Some(llm_config) => Some(LlmClient::new(llm_config)?),
        None => None,
    };

    let port = config.port;
    let state = Arc::new(AppState::new(config, corpus, llm));

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", port)).await?;
    info!(port, "escuchando");

    axum::serve(
        listener,
        app(state).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await?;

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn shutdown_signal() {
    let interrumpir = async {
        if tokio::signal::ctrl_c().await.is_ok() {
            info!("cortando por SIGINT");
        }
    };

    // Docker corta con SIGTERM, no con SIGINT: sin escucharlo, el contenedor
    // espera el `stop_grace_period` y mata el proceso sin cerrar en orden.
    #[cfg(unix)]
    let terminar = async {
        use tokio::signal::unix::{SignalKind, signal};

        match signal(SignalKind::terminate()) {
            Ok(mut senal) => {
                senal.recv().await;
                info!("cortando por SIGTERM");
            }
            Err(error) => {
                warn!(%error, "no se pudo escuchar SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    #[cfg(not(unix))]
    let terminar = std::future::pending::<()>();

    tokio::select! {
        _ = interrumpir => {}
        _ = terminar => {}
    }
}
