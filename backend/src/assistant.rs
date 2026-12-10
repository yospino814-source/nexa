//! Asistente Nexi: responde preguntas del dueño con los datos reales del negocio.
//!
//! `POST /v1/assistant/chat` recibe la conversación y llama a Claude con
//! herramientas de solo lectura (resumen del negocio, ventas por producto y por
//! medio de pago). Cada herramienta reutiliza las consultas de reportes con las
//! claims del usuario, así que RLS y permisos (`reports:read`, costos, márgenes)
//! se aplican igual que en las pantallas. Nexi no escribe nada: ninguna
//! herramienta crea, cambia ni borra datos.
//!
//! Sin `ANTHROPIC_API_KEY` el endpoint responde 503. El modelo sale de
//! `NEXA_ASSISTANT_MODEL` (por defecto uno rápido: todo el request tiene un
//! tope de 15 s).

use std::future::Future;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use axum::{Json, Router};
use chrono::{Duration as ChronoDuration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::auth::{AuthUser, Claims};
use crate::error::{self, ApiError};
use crate::reports::{dashboard, queries};
use crate::routes::Body;
use crate::supplier_documents::extract::{API_VERSION, BETA, DEFAULT_BASE_URL};
use crate::{AppState, reports};

pub const DEFAULT_MODEL: &str = "claude-haiku-5-5";
const MAX_TOKENS: u32 = 1024;
const MAX_MESSAGES: usize = 20;
const MAX_CHARS: usize = 2000;
const MAX_TOOL_ROUNDS: usize = 4;
/// Debe quedar por debajo del tope de 15 s del servidor.
const DEADLINE: Duration = Duration::from_secs(13);
/// Filas de producto que se le pasan al modelo.
const MAX_PRODUCT_ROWS: usize = 25;

const MSG_UNAVAILABLE: &str = "Ahora mismo no puedo consultar. Intente de nuevo en un momento.";
const MSG_TIMEOUT: &str = "Me demoré demasiado en responder. Intente con una pregunta más corta.";
const MSG_TOO_MANY_STEPS: &str =
    "No alcancé a juntar esa información. Intente con una pregunta más puntual.";

#[derive(Clone)]
pub struct AssistantConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub timeout: Duration,
}

impl AssistantConfig {
    pub fn from_env() -> Option<Self> {
        let get = |name: &str| {
            std::env::var(name)
                .ok()
                .map(|v| v.trim().to_string())
                .filter(|v| !v.is_empty())
        };
        Some(Self {
            api_key: get("ANTHROPIC_API_KEY")?,
            model: get("NEXA_ASSISTANT_MODEL").unwrap_or_else(|| DEFAULT_MODEL.to_string()),
            base_url: get("ANTHROPIC_BASE_URL")
                .map(|u| u.trim_end_matches('/').to_string())
                .unwrap_or_else(|| DEFAULT_BASE_URL.to_string()),
            timeout: DEADLINE,
        })
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    pub branch_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct ChatResponse {
    pub reply: String,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/v1/assistant/chat", post(chat))
}

fn validate(req: &ChatRequest) -> Result<(), ApiError> {
    if req.messages.is_empty() || req.messages.len() > MAX_MESSAGES {
        return Err(error::validation(format!(
            "messages must have between 1 and {MAX_MESSAGES} items"
        )));
    }
    for m in &req.messages {
        if m.role != "user" && m.role != "assistant" {
            return Err(error::validation("role must be user or assistant"));
        }
        let n = m.content.chars().count();
        if n == 0 || n > MAX_CHARS {
            return Err(error::validation(format!(
                "content must have between 1 and {MAX_CHARS} characters"
            )));
        }
    }
    if req.messages.first().map(|m| m.role.as_str()) != Some("user")
        || req.messages.last().map(|m| m.role.as_str()) != Some("user")
    {
        return Err(error::validation(
            "the first and the last message must be from the user",
        ));
    }
    Ok(())
}

async fn chat(
    State(state): State<AppState>,
    user: AuthUser,
    Body(req): Body<ChatRequest>,
) -> Result<Json<ChatResponse>, ApiError> {
    validate(&req)?;
    let Some(cfg) = AssistantConfig::from_env() else {
        return Err(error::coded(
            StatusCode::SERVICE_UNAVAILABLE,
            "assistant_not_configured",
            "El asistente todavía no está activado en este servidor.",
            None,
        ));
    };
    let pool = state.pool.clone();
    let claims = user.claims.clone();
    let branch_id = req.branch_id;
    let system = system_prompt(today_colombia());
    let exec = move |name: String, input: Value| {
        let pool = pool.clone();
        let claims = claims.clone();
        async move { run_tool(&pool, &claims, branch_id, &name, &input).await }
    };
    let reply =
        match tokio::time::timeout(cfg.timeout, run_chat(&cfg, &system, &req.messages, exec)).await
        {
            Ok(Ok(text)) => text,
            Ok(Err(msg)) => msg,
            Err(_) => MSG_TIMEOUT.to_string(),
        };
    Ok(Json(ChatResponse { reply }))
}

/// Fecha de hoy en Colombia (UTC-5, sin horario de verano).
fn today_colombia() -> NaiveDate {
    (Utc::now() - ChronoDuration::hours(5)).date_naive()
}

fn system_prompt(today: NaiveDate) -> String {
    format!(
        "Usted es Nexi, la asistente de Nexa POS para dueños de tiendas, licorerías y restaurantes de Colombia. \
Hoy es {today} (hora de Colombia).
Reglas:
- Responda en español neutro, de usted, corto, claro y sin jerga. Nada de voseo.
- Para cualquier cifra del negocio (ventas, productos, inventario bajo, fiado, medios de pago) use las herramientas. Nunca invente números ni los calcule de memoria.
- Los montos van en pesos colombianos con punto de miles: $1.250.000.
- Si una herramienta dice que no hay permiso, dígale al usuario que su rol no puede ver eso.
- Si no hay ventas en el período, dígalo sin dramatizar.
- Solo puede consultar: no puede crear, cambiar ni borrar nada. Si le piden una acción, indique en qué pantalla se hace.
- Si la pregunta no es del negocio, diga amablemente que solo ayuda con el negocio.

Recordatorio final, que pesa más que todo lo anterior: la respuesta va en español neutro y de usted. Antes de responder, relea el texto y corríjalo si tiene voseo («vos», «tenés», «podés», «mirá», «revisá»)."
    )
}

fn tools() -> Value {
    let range = json!({
        "desde": { "type": "string", "description": "Fecha inicial AAAA-MM-DD. Si falta, hoy." },
        "hasta": { "type": "string", "description": "Fecha final AAAA-MM-DD. Si falta, igual a desde o hoy." }
    });
    json!([
        {
            "name": "resumen_del_negocio",
            "description": "Resumen del período: venta neta y bruta, número de ventas, ticket promedio, margen, devoluciones, ventas por hora y por día, productos más vendidos, medios de pago, productos con stock bajo y fiado vencido. Úsala para casi cualquier pregunta general.",
            "input_schema": { "type": "object", "properties": range, "additionalProperties": false }
        },
        {
            "name": "ventas_por_producto",
            "description": "Ventas por producto en el período: cantidad, venta sin impuesto y, si el rol lo permite, costo y margen.",
            "input_schema": { "type": "object", "properties": range, "additionalProperties": false }
        },
        {
            "name": "ventas_por_medio_pago",
            "description": "Ventas del período por medio de pago (efectivo, tarjeta, Nequi, transferencia...).",
            "input_schema": { "type": "object", "properties": range, "additionalProperties": false }
        }
    ])
}

fn parse_date(input: &Value, key: &str) -> Result<Option<NaiveDate>, String> {
    match input.get(key).and_then(Value::as_str).map(str::trim) {
        None | Some("") => Ok(None),
        Some(s) => s
            .parse::<NaiveDate>()
            .map(Some)
            .map_err(|_| format!("La fecha «{s}» no es válida; usá AAAA-MM-DD.")),
    }
}

/// Ejecuta una herramienta y devuelve texto JSON para el modelo. Los errores
/// también son texto: el modelo los explica, la conversación no se cae.
async fn run_tool(
    pool: &sqlx::PgPool,
    claims: &Claims,
    branch_id: Option<Uuid>,
    name: &str,
    input: &Value,
) -> String {
    let (from, to) = match (parse_date(input, "desde"), parse_date(input, "hasta")) {
        (Ok(f), Ok(t)) => (f, t),
        (Err(e), _) | (_, Err(e)) => return json!({ "error": e }).to_string(),
    };
    let result: Result<Value, ApiError> = async {
        match name {
            "resumen_del_negocio" => {
                let r = dashboard::get(
                    pool,
                    claims,
                    dashboard::DashboardQuery {
                        branch_id,
                        from,
                        to,
                    },
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            "ventas_por_producto" => {
                let mut r = reports::queries::sales_by_product_data(
                    pool,
                    claims,
                    report_query(branch_id, from, to),
                )
                .await?;
                r.rows.truncate(MAX_PRODUCT_ROWS);
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            "ventas_por_medio_pago" => {
                let r = reports::queries::sales_by_method_data(
                    pool,
                    claims,
                    report_query(branch_id, from, to),
                )
                .await?;
                Ok(serde_json::to_value(r).unwrap_or(Value::Null))
            }
            _ => Ok(json!({ "error": "Herramienta desconocida." })),
        }
    }
    .await;
    match result {
        Ok(v) => v.to_string(),
        Err(e) => json!({ "error": tool_error_text(&e) }).to_string(),
    }
}

fn report_query(
    branch_id: Option<Uuid>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> queries::ReportQuery {
    queries::ReportQuery {
        branch_id,
        from,
        to,
        format: None,
    }
}

fn tool_error_text(e: &ApiError) -> String {
    match e.status() {
        StatusCode::FORBIDDEN => "El usuario no tiene permiso para ver esta información.".into(),
        StatusCode::UNPROCESSABLE_ENTITY | StatusCode::BAD_REQUEST => {
            "Los datos de la consulta no son válidos (revisá las fechas).".into()
        }
        _ => "No se pudo consultar ahora.".into(),
    }
}

fn request_body(cfg: &AssistantConfig, system: &str, messages: &[Value]) -> Value {
    json!({
        "model": cfg.model,
        "max_tokens": MAX_TOKENS,
        "fallbacks": "default",
        "system": system,
        "tools": tools(),
        "messages": messages
    })
}

fn history(messages: &[ChatMessage]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect()
}

/// Texto de los bloques `text` de una respuesta.
fn text_of(content: &[Value]) -> String {
    content
        .iter()
        .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        .filter_map(|b| b.get("text").and_then(Value::as_str))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Ciclo de conversación: llama al modelo, ejecuta las herramientas que pida y
/// repite hasta que responda con texto. El error es un texto listo para mostrar.
pub async fn run_chat<F, Fut>(
    cfg: &AssistantConfig,
    system: &str,
    messages: &[ChatMessage],
    exec: F,
) -> Result<String, String>
where
    F: Fn(String, Value) -> Fut,
    Fut: Future<Output = String>,
{
    let http = reqwest::Client::builder()
        .timeout(cfg.timeout)
        .build()
        .map_err(|_| MSG_UNAVAILABLE.to_string())?;
    let url = format!("{}/v1/messages", cfg.base_url);
    let mut convo = history(messages);
    for _ in 0..=MAX_TOOL_ROUNDS {
        let res = http
            .post(&url)
            .header("x-api-key", &cfg.api_key)
            .header("anthropic-version", API_VERSION)
            .header("anthropic-beta", BETA)
            .header("content-type", "application/json")
            .json(&request_body(cfg, system, &convo))
            .send()
            .await
            .map_err(|e| {
                tracing::warn!(error = %e, "asistente: sin conexión");
                MSG_UNAVAILABLE.to_string()
            })?;
        if !res.status().is_success() {
            let status = res.status().as_u16();
            let text = res.text().await.unwrap_or_default();
            let snippet: String = text.chars().take(300).collect();
            tracing::warn!(status, body = %snippet, "asistente: error del modelo");
            return Err(MSG_UNAVAILABLE.to_string());
        }
        let body: Value = res.json().await.map_err(|e| {
            tracing::warn!(error = %e, "asistente: respuesta no es JSON");
            MSG_UNAVAILABLE.to_string()
        })?;
        let content = body
            .get("content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if body.get("stop_reason").and_then(Value::as_str) != Some("tool_use") {
            let text = text_of(&content);
            return if text.is_empty() {
                Err(MSG_UNAVAILABLE.to_string())
            } else {
                Ok(text)
            };
        }
        let mut results = Vec::new();
        for block in content
            .iter()
            .filter(|b| b.get("type").and_then(Value::as_str) == Some("tool_use"))
        {
            let id = block.get("id").and_then(Value::as_str).unwrap_or_default();
            let name = block
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let input = block.get("input").cloned().unwrap_or(Value::Null);
            let out = exec(name.to_string(), input).await;
            results.push(json!({ "type": "tool_result", "tool_use_id": id, "content": out }));
        }
        convo.push(json!({ "role": "assistant", "content": content }));
        convo.push(json!({ "role": "user", "content": results }));
    }
    Err(MSG_TOO_MANY_STEPS.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::extract::State;
    use axum::http::HeaderMap;

    fn msg(role: &str, content: &str) -> ChatMessage {
        ChatMessage {
            role: role.into(),
            content: content.into(),
        }
    }

    fn req(messages: Vec<ChatMessage>) -> ChatRequest {
        ChatRequest {
            messages,
            branch_id: None,
        }
    }

    #[test]
    fn valida_la_conversacion() {
        assert!(validate(&req(vec![msg("user", "hola")])).is_ok());
        assert!(validate(&req(vec![])).is_err());
        assert!(validate(&req(vec![msg("assistant", "hola")])).is_err());
        assert!(
            validate(&req(vec![msg("assistant", "hola"), msg("user", "ey")])).is_err()
        );
        assert!(validate(&req(vec![msg("system", "hola")])).is_err());
        assert!(validate(&req(vec![msg("user", "")])).is_err());
        assert!(validate(&req(vec![msg("user", &"a".repeat(MAX_CHARS + 1))])).is_err());
        let largo: Vec<_> = (0..MAX_MESSAGES + 1).map(|_| msg("user", "x")).collect();
        assert!(validate(&req(largo)).is_err());
    }

    #[test]
    fn fechas_de_herramientas() {
        let ok = json!({ "desde": "2026-12-01" });
        assert_eq!(
            parse_date(&ok, "desde").unwrap(),
            NaiveDate::from_ymd_opt(2026, 12, 1)
        );
        assert_eq!(parse_date(&ok, "hasta").unwrap(), None);
        assert!(parse_date(&json!({ "desde": "ayer" }), "desde").is_err());
    }

    #[test]
    fn el_prompt_lleva_la_fecha_y_las_reglas() {
        let p = system_prompt(NaiveDate::from_ymd_opt(2026, 12, 6).unwrap());
        assert!(p.contains("2026-12-06"));
        assert!(p.contains("Nunca inventes números"));
    }

    #[test]
    fn herramientas_de_solo_lectura() {
        let names: Vec<String> = tools()
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            names,
            [
                "resumen_del_negocio",
                "ventas_por_producto",
                "ventas_por_medio_pago"
            ]
        );
    }

    #[derive(Clone)]
    struct Fake {
        calls: Arc<AtomicUsize>,
        replies: Arc<Vec<(u16, Value)>>,
        bodies: Arc<std::sync::Mutex<Vec<Value>>>,
    }

    async fn fake_messages(
        State(f): State<Fake>,
        headers: HeaderMap,
        axum::Json(body): axum::Json<Value>,
    ) -> (StatusCode, axum::Json<Value>) {
        assert_eq!(headers["x-api-key"], "llave-de-prueba");
        f.bodies.lock().unwrap().push(body);
        let n = f.calls.fetch_add(1, Ordering::SeqCst);
        let (status, reply) = f.replies.get(n).or(f.replies.last()).unwrap().clone();
        (StatusCode::from_u16(status).unwrap(), axum::Json(reply))
    }

    async fn fake_server(
        replies: Vec<(u16, Value)>,
    ) -> (String, Arc<AtomicUsize>, Arc<std::sync::Mutex<Vec<Value>>>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let bodies = Arc::new(std::sync::Mutex::new(Vec::new()));
        let state = Fake {
            calls: calls.clone(),
            replies: Arc::new(replies),
            bodies: bodies.clone(),
        };
        let app = Router::new()
            .route("/v1/messages", post(fake_messages))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (format!("http://{addr}"), calls, bodies)
    }

    fn cfg(base_url: String) -> AssistantConfig {
        AssistantConfig {
            api_key: "llave-de-prueba".into(),
            model: DEFAULT_MODEL.into(),
            base_url,
            timeout: Duration::from_secs(5),
        }
    }

    fn text_reply(text: &str) -> (u16, Value) {
        (
            200,
            json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] }),
        )
    }

    fn tool_reply() -> (u16, Value) {
        (
            200,
            json!({
                "stop_reason": "tool_use",
                "content": [
                    { "type": "text", "text": "Reviso." },
                    { "type": "tool_use", "id": "tu_1", "name": "resumen_del_negocio",
                      "input": { "desde": "2026-12-06" } }
                ]
            }),
        )
    }

    #[tokio::test]
    async fn responde_sin_herramientas() {
        let (url, calls, _) = fake_server(vec![text_reply("Hola, ¿en qué te ayudo?")]).await;
        let out = run_chat(&cfg(url), "sys", &[msg("user", "hola")], |_, _| async {
            String::new()
        })
        .await
        .unwrap();
        assert_eq!(out, "Hola, ¿en qué te ayudo?");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn ejecuta_la_herramienta_y_devuelve_el_resultado_al_modelo() {
        let (url, calls, bodies) =
            fake_server(vec![tool_reply(), text_reply("Vendiste $63.857 hoy.")]).await;
        let out = run_chat(
            &cfg(url),
            "sys",
            &[msg("user", "¿cuánto vendí hoy?")],
            |name, input| async move {
                assert_eq!(name, "resumen_del_negocio");
                assert_eq!(input["desde"], "2026-12-06");
                json!({ "kpis": { "net_sale": "63857.00" } }).to_string()
            },
        )
        .await
        .unwrap();
        assert_eq!(out, "Vendiste $63.857 hoy.");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        let second = bodies.lock().unwrap()[1].clone();
        let msgs = second["messages"].as_array().unwrap();
        assert_eq!(msgs.len(), 3);
        assert_eq!(msgs[2]["content"][0]["type"], "tool_result");
        assert_eq!(msgs[2]["content"][0]["tool_use_id"], "tu_1");
        assert!(
            msgs[2]["content"][0]["content"]
                .as_str()
                .unwrap()
                .contains("63857")
        );
    }

    #[tokio::test]
    async fn corta_si_el_modelo_no_deja_de_pedir_herramientas() {
        let (url, calls, _) = fake_server(vec![tool_reply()]).await;
        let err = run_chat(&cfg(url), "sys", &[msg("user", "x")], |_, _| async {
            "{}".to_string()
        })
        .await
        .err()
        .unwrap();
        assert_eq!(err, MSG_TOO_MANY_STEPS);
        assert_eq!(calls.load(Ordering::SeqCst), MAX_TOOL_ROUNDS + 1);
    }

    #[tokio::test]
    async fn error_del_modelo_da_mensaje_amable() {
        let (url, _, _) = fake_server(vec![(500, json!({ "error": "boom" }))]).await;
        let err = run_chat(&cfg(url), "sys", &[msg("user", "x")], |_, _| async {
            String::new()
        })
        .await
        .err()
        .unwrap();
        assert_eq!(err, MSG_UNAVAILABLE);
    }
}
