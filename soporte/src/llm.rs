//! Cliente del proveedor de IA con dialecto OpenAI (`/chat/completions`).
//!
//! Se usa DeepSeek por defecto, pero el contrato es el de OpenAI para poder
//! cambiar de proveedor con variables de entorno.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::LlmConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

impl Role {
    fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Assistant => "assistant",
        }
    }
}

/// Un turno de la conversación tal como llega del navegador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatTurn {
    pub role: Role,
    pub content: String,
}

/// Respuesta del modelo, ya sin el sobre del proveedor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub text: String,
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    /// Tokens de entrada que salieron del caché del proveedor: un acierto se
    /// factura mucho más barato que un token de entrada normal.
    pub prompt_cache_hit_tokens: u32,
    /// Tokens de entrada que hubo que procesar de nuevo. El caché del proveedor
    /// es por prefijo: sólo acierta si el arranque del prompt es idéntico desde el
    /// token cero, por eso el corpus va siempre primero y en el mismo orden.
    pub prompt_cache_miss_tokens: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum LlmError {
    #[error("el proveedor no respondió dentro de {0} segundos")]
    Timeout(u64),
    #[error("el proveedor respondió {status}: {body}")]
    Provider { status: u16, body: String },
    #[error("respuesta del proveedor ilegible: {0}")]
    BadResponse(String),
    #[error("no se pudo hablar con el proveedor: {0}")]
    Transport(String),
}

pub struct LlmClient {
    http: reqwest::Client,
    config: LlmConfig,
}

impl LlmClient {
    pub fn new(config: LlmConfig) -> Result<Self, LlmError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(config.timeout_secs))
            .build()
            .map_err(|error| LlmError::Transport(error.to_string()))?;
        Ok(Self { http, config })
    }

    /// Una sola llamada sin herramientas ni streaming.
    pub async fn complete(&self, system: &str, turns: &[ChatTurn]) -> Result<Completion, LlmError> {
        let mut messages = Vec::with_capacity(turns.len() + 1);
        messages.push(OutMessage {
            role: "system",
            content: system,
        });
        messages.extend(turns.iter().map(|turn| OutMessage {
            role: turn.role.as_str(),
            content: &turn.content,
        }));

        let body = ChatRequestBody {
            model: &self.config.model,
            messages,
            max_tokens: self.config.max_tokens,
            temperature: 0.2,
            stream: false,
        };

        let url = format!(
            "{}/chat/completions",
            self.config.base_url.trim_end_matches('/')
        );

        let response = self
            .http
            .post(url)
            .bearer_auth(&self.config.api_key)
            .json(&body)
            .send()
            .await
            .map_err(|error| {
                if error.is_timeout() {
                    LlmError::Timeout(self.config.timeout_secs)
                } else {
                    LlmError::Transport(error.to_string())
                }
            })?;

        let status = response.status();
        let raw = response
            .text()
            .await
            .map_err(|error| LlmError::Transport(error.to_string()))?;

        if !status.is_success() {
            return Err(LlmError::Provider {
                status: status.as_u16(),
                body: recortar(&raw, 300),
            });
        }

        let parsed: ChatResponseBody =
            serde_json::from_str(&raw).map_err(|error| LlmError::BadResponse(error.to_string()))?;

        let text = parsed
            .choices
            .first()
            .and_then(|choice| choice.message.content.as_deref())
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .ok_or_else(|| LlmError::BadResponse("respuesta sin contenido".to_string()))?
            .to_string();

        Ok(Completion {
            text,
            prompt_tokens: parsed.usage.as_ref().map_or(0, |usage| usage.prompt_tokens),
            completion_tokens: parsed
                .usage
                .as_ref()
                .map_or(0, |usage| usage.completion_tokens),
            prompt_cache_hit_tokens: parsed
                .usage
                .as_ref()
                .map_or(0, |usage| usage.prompt_cache_hit_tokens),
            prompt_cache_miss_tokens: parsed
                .usage
                .as_ref()
                .map_or(0, |usage| usage.prompt_cache_miss_tokens),
        })
    }
}

fn recortar(text: &str, max_chars: usize) -> String {
    let mut out: String = text.chars().take(max_chars).collect();
    if text.chars().count() > max_chars {
        out.push('…');
    }
    out
}

#[derive(Debug, Serialize)]
struct ChatRequestBody<'a> {
    model: &'a str,
    messages: Vec<OutMessage<'a>>,
    max_tokens: u32,
    temperature: f32,
    stream: bool,
}

#[derive(Debug, Serialize)]
struct OutMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Deserialize)]
struct ChatResponseBody {
    choices: Vec<Choice>,
    usage: Option<Usage>,
}

#[derive(Debug, Deserialize)]
struct Choice {
    message: InMessage,
}

#[derive(Debug, Deserialize)]
struct InMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Usage {
    #[serde(default)]
    prompt_tokens: u32,
    #[serde(default)]
    completion_tokens: u32,
    // Caché del proveedor: un hit se factura mucho más barato que un token de
    // entrada normal. `default` porque no todos los proveedores compatibles los
    // mandan; si faltan, se reportan en cero y el turno funciona igual.
    #[serde(default)]
    prompt_cache_hit_tokens: u32,
    #[serde(default)]
    prompt_cache_miss_tokens: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    fn config(base_url: String) -> LlmConfig {
        LlmConfig {
            api_key: "sk-prueba".to_string(),
            base_url,
            model: "deepseek-chat".to_string(),
            max_tokens: 700,
            timeout_secs: 5,
        }
    }

    async fn fake_server(status: &'static str, body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        tokio::spawn(async move {
            if let Ok((mut stream, _)) = listener.accept().await {
                let mut buffer = [0u8; 4096];
                let _ = stream.read(&mut buffer).await;
                let response = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
                let _ = stream.flush().await;
            }
        });

        format!("http://{addr}")
    }

    const OK_BODY: &str = r#"{"choices":[{"message":{"content":"El plan Inicio cuesta $50.000 al mes."}}],"usage":{"prompt_tokens":120,"completion_tokens":14}}"#;

    const CACHE_BODY: &str = r#"{"choices":[{"message":{"content":"Desde $50.000 al mes."}}],"usage":{"prompt_tokens":120,"completion_tokens":14,"prompt_cache_hit_tokens":112,"prompt_cache_miss_tokens":8}}"#;

    #[tokio::test]
    async fn devuelve_el_texto_y_los_tokens() {
        let base_url = fake_server("200 OK", OK_BODY).await;
        let client = LlmClient::new(config(base_url)).expect("cliente");

        let completion = client
            .complete(
                "sos el bot de Nexa",
                &[ChatTurn {
                    role: Role::User,
                    content: "¿cuánto cuesta?".to_string(),
                }],
            )
            .await
            .expect("respuesta ok");

        assert_eq!(completion.text, "El plan Inicio cuesta $50.000 al mes.");
        assert_eq!(completion.prompt_tokens, 120);
        assert_eq!(completion.completion_tokens, 14);
        // Sin campos de caché en el sobre, el turno sigue y se reporta cero.
        assert_eq!(completion.prompt_cache_hit_tokens, 0);
        assert_eq!(completion.prompt_cache_miss_tokens, 0);
    }

    #[tokio::test]
    async fn lee_los_tokens_de_cache_del_proveedor() {
        let base_url = fake_server("200 OK", CACHE_BODY).await;
        let client = LlmClient::new(config(base_url)).expect("cliente");

        let completion = client
            .complete("sos el bot de Nexa", &[])
            .await
            .expect("respuesta ok");

        assert_eq!(completion.prompt_tokens, 120);
        assert_eq!(completion.prompt_cache_hit_tokens, 112);
        assert_eq!(completion.prompt_cache_miss_tokens, 8);
        assert_eq!(
            completion.prompt_cache_hit_tokens + completion.prompt_cache_miss_tokens,
            completion.prompt_tokens
        );
    }

    #[tokio::test]
    async fn propaga_el_error_del_proveedor() {
        let base_url = fake_server("500 Internal Server Error", r#"{"error":"boom"}"#).await;
        let client = LlmClient::new(config(base_url)).expect("cliente");

        let error = client
            .complete("sistema", &[])
            .await
            .expect_err("debe fallar");

        assert!(matches!(error, LlmError::Provider { status: 500, .. }));
    }

    #[tokio::test]
    async fn rechaza_respuesta_sin_contenido() {
        let base_url = fake_server("200 OK", r#"{"choices":[]}"#).await;
        let client = LlmClient::new(config(base_url)).expect("cliente");

        let error = client
            .complete("sistema", &[])
            .await
            .expect_err("debe fallar");

        assert!(matches!(error, LlmError::BadResponse(_)));
    }
}
