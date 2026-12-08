use std::env;

/// Error de configuración: siempre nombra la variable que falló.
#[derive(thiserror::Error)]
pub enum ConfigError {
    #[error("la variable {name} debe ser un número entero (valor recibido: {value})")]
    NotANumber { name: &'static str, value: String },
    #[error(
        "la variable {name} debe ser true o false (acepta sí/no, 1/0, on/off; valor recibido: {value})"
    )]
    NotABool { name: &'static str, value: String },
}

/// `main` devuelve el error de configuración y Rust lo imprime con `Debug`: se
/// escribe como el mensaje, que es lo que el operador necesita leer al arrancar.
impl std::fmt::Debug for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(self, f)
    }
}

/// Parámetros del proveedor de IA. Sin clave el servicio queda apagado.
#[derive(Debug, Clone)]
pub struct LlmConfig {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub max_tokens: u32,
    pub timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub port: u16,
    /// Interruptor de corte: con false el chat responde 503.
    pub enabled: bool,
    pub corpus_dir: String,
    pub corpus_max_bytes: usize,
    pub llm: Option<LlmConfig>,
    pub turnstile_secret: Option<String>,
    /// Sitekey pública de Turnstile: la necesita el widget, no es secreta.
    pub turnstile_site_key: Option<String>,
    pub turnstile_url: String,
    pub daily_token_budget: u64,
    pub rate_per_ip: u32,
    pub rate_window_secs: u64,
    /// Turnos por ventana en todo el servicio, sumando todas las IPs.
    pub global_rate_per_window: u32,
    /// Turnos por sesión del navegador en la ventana.
    pub session_max_turns: u32,
    pub trust_proxy: bool,
    pub database_url: Option<String>,
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let llm_api_key = non_empty(env::var("SUPPORT_LLM_API_KEY").ok());

        let max_tokens: u32 = parse_num("SUPPORT_MAX_TOKENS", 700)?;
        let timeout_secs: u64 = parse_num("SUPPORT_TIMEOUT_SECS", 12)?;

        let llm = llm_api_key.map(|api_key| LlmConfig {
            api_key,
            base_url: env::var("SUPPORT_LLM_BASE_URL")
                .unwrap_or_else(|_| "https://api.deepseek.com".to_string()),
            model: env::var("SUPPORT_LLM_MODEL").unwrap_or_else(|_| "deepseek-chat".to_string()),
            max_tokens,
            timeout_secs,
        });

        Ok(Self {
            port: parse_num("PORT", 8081)?,
            enabled: parse_bool("SUPPORT_ENABLED", true)?,
            corpus_dir: env::var("SUPPORT_CORPUS_DIR").unwrap_or_else(|_| "corpus".to_string()),
            corpus_max_bytes: parse_num("SUPPORT_CORPUS_MAX_BYTES", 48_000)?,
            llm,
            turnstile_secret: non_empty(env::var("SUPPORT_TURNSTILE_SECRET").ok()),
            turnstile_site_key: non_empty(env::var("SUPPORT_TURNSTILE_SITE_KEY").ok()),
            turnstile_url: env::var("SUPPORT_TURNSTILE_URL")
                .unwrap_or_else(|_| crate::limitador::TURNSTILE_URL.to_string()),
            daily_token_budget: parse_num("SUPPORT_DAILY_TOKEN_BUDGET", 400_000)?,
            rate_per_ip: parse_num("SUPPORT_RATE_PER_IP", 8)?,
            rate_window_secs: parse_num("SUPPORT_RATE_WINDOW_SECS", 3_600)?,
            global_rate_per_window: parse_num("SUPPORT_GLOBAL_RATE_PER_WINDOW", 200)?,
            session_max_turns: parse_num("SUPPORT_SESSION_MAX_TURNS", 30)?,
            trust_proxy: parse_bool("SUPPORT_TRUST_PROXY", false)?,
            database_url: non_empty(env::var("DATABASE_URL").ok()),
        })
    }

    /// Con el secreto de Turnstile configurado y sin sitekey, el widget no puede
    /// pedir token y cada consulta respondería 400: mejor no arrancar.
    pub fn turnstile_mal_configurado(&self) -> bool {
        self.turnstile_secret.is_some() && self.turnstile_site_key.is_none()
    }

    /// El nombre público del estado del proveedor, sin filtrar la clave.
    pub fn llm_status(&self) -> &'static str {
        if self.llm.is_some() {
            "configured"
        } else {
            "disabled"
        }
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

fn parse_num<T: std::str::FromStr>(name: &'static str, default: T) -> Result<T, ConfigError> {
    match env::var(name) {
        Ok(raw) if !raw.trim().is_empty() => raw
            .trim()
            .parse()
            .map_err(|_| ConfigError::NotANumber { name, value: raw }),
        _ => Ok(default),
    }
}

fn parse_bool(name: &'static str, default: bool) -> Result<bool, ConfigError> {
    match env::var(name) {
        Ok(raw) => interpretar_bool(name, &raw, default),
        Err(_) => Ok(default),
    }
}

/// Un valor desconocido no cae al defecto en silencio: con `SUPPORT_ENABLED=flase`
/// el chat arrancaría encendido creyendo que está apagado.
fn interpretar_bool(name: &'static str, raw: &str, default: bool) -> Result<bool, ConfigError> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" => Ok(default),
        "1" | "true" | "si" | "sí" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(ConfigError::NotABool {
            name,
            value: raw.to_string(),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detecta_turnstile_sin_sitekey() {
        let mut config = Config {
            port: 8081,
            enabled: true,
            corpus_dir: "corpus".into(),
            corpus_max_bytes: 1,
            llm: None,
            turnstile_secret: Some("secreto".into()),
            turnstile_site_key: None,
            turnstile_url: crate::limitador::TURNSTILE_URL.to_string(),
            daily_token_budget: 1,
            rate_per_ip: 8,
            rate_window_secs: 3_600,
            global_rate_per_window: 200,
            session_max_turns: 30,
            trust_proxy: false,
            database_url: None,
        };

        assert!(config.turnstile_mal_configurado());

        config.turnstile_site_key = Some("0xclave".into());
        assert!(!config.turnstile_mal_configurado());

        config.turnstile_secret = None;
        config.turnstile_site_key = None;
        assert!(!config.turnstile_mal_configurado());
    }

    #[test]
    fn llm_status_no_filtra_la_clave() {
        let config = Config {
            port: 8081,
            enabled: true,
            corpus_dir: "corpus".into(),
            corpus_max_bytes: 1,
            llm: Some(LlmConfig {
                api_key: "sk-secreto".into(),
                base_url: "https://api.deepseek.com".into(),
                model: "deepseek-chat".into(),
                max_tokens: 700,
                timeout_secs: 12,
            }),
            turnstile_secret: None,
            turnstile_site_key: None,
            turnstile_url: crate::limitador::TURNSTILE_URL.to_string(),
            daily_token_budget: 1,
            rate_per_ip: 8,
            rate_window_secs: 3_600,
            global_rate_per_window: 200,
            session_max_turns: 30,
            trust_proxy: false,
            database_url: None,
        };

        assert_eq!(config.llm_status(), "configured");
        assert!(!config.llm_status().contains("secreto"));
    }

    #[test]
    fn un_booleano_desconocido_falla_nombrando_la_variable_y_el_valor() {
        // SAFETY: ninguna otra prueba lee esta variable de entorno.
        unsafe { env::set_var("SUPPORT_ENABLED", "flase") };
        let resultado = Config::from_env();
        unsafe { env::remove_var("SUPPORT_ENABLED") };

        let error = resultado.expect_err("flase no es un booleano").to_string();
        assert!(error.contains("SUPPORT_ENABLED"), "{error}");
        assert!(error.contains("flase"), "{error}");
    }
}
