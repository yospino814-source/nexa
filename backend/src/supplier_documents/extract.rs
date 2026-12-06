//! Lectura de fotos y PDF con Claude (visión + salida estructurada).
//!
//! Rust no tiene SDK oficial: se llama a `POST /v1/messages` por HTTP con
//! `reqwest`. El esquema JSON es estricto (todos los campos requeridos, sin
//! propiedades extra) y la respuesta se lee con serde, nunca con regex.
//! Antes de leer el contenido se revisa `stop_reason`.

use std::time::Duration;

use base64::Engine;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::{Value, json};

use super::matching::normalize_description;
use super::parsed::{ParsedInvoice, ParsedLine, amount_from, clean, parse_amount};

pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const DEFAULT_BASE_URL: &str = "https://api.anthropic.com";
pub(crate) const API_VERSION: &str = "2026-10-21";
pub(crate) const BETA: &str = "server-side-fallback-2026-07-01";
const MAX_TOKENS: u32 = 16000;
/// Reintentos ante 429, 5xx o 529 (además del primer intento).
const MAX_RETRIES: u32 = 2;

pub const MSG_REFUSAL: &str = "El servicio de lectura no procesó este documento. Revisá que sea una factura o cargala a mano.";
pub const MSG_TOO_LONG: &str =
    "La factura es muy larga para leerla de una vez. Probá con menos páginas.";
pub const MSG_UNAVAILABLE: &str =
    "El servicio de lectura no está disponible en este momento. Probá de nuevo en unos minutos.";
pub const MSG_FAILED: &str = "No se pudo leer la factura. Probá de nuevo o cargala a mano.";
pub const MSG_UNREADABLE: &str =
    "No se alcanza a leer la factura. Tomá la foto de nuevo, derecha y con buena luz.";

/// Configuración de la lectura con IA. Sin llave no hay lectura.
#[derive(Clone)]
pub struct AiConfig {
    pub api_key: String,
    pub model: String,
    pub base_url: String,
    pub retry_delay: Duration,
    pub timeout: Duration,
}

impl AiConfig {
    pub fn from_env() -> Option<Self> {
        let api_key = std::env::var("ANTHROPIC_API_KEY")
            .ok()
            .map(|k| k.trim().to_string())
            .filter(|k| !k.is_empty())?;
        let model = std::env::var("NEXA_INVOICE_MODEL")
            .ok()
            .map(|m| m.trim().to_string())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| DEFAULT_MODEL.to_string());
        let base_url = std::env::var("ANTHROPIC_BASE_URL")
            .ok()
            .map(|u| u.trim().trim_end_matches('/').to_string())
            .filter(|u| !u.is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        Some(Self {
            api_key,
            model,
            base_url,
            retry_delay: Duration::from_secs(2),
            timeout: Duration::from_secs(120),
        })
    }

    pub fn is_configured() -> bool {
        Self::from_env().is_some()
    }
}

/// Código que ya se conoce de este proveedor, para ayudar al modelo.
#[derive(Debug, Clone)]
pub struct KnownCode {
    pub code: String,
    pub product_name: String,
}

pub struct Extraction {
    pub invoice: ParsedInvoice,
    /// JSON que devolvió el modelo, tal cual.
    pub raw: Value,
    pub model: String,
}

const SYSTEM_PROMPT: &str = "Leés facturas de proveedores de tiendas y licoreras de Colombia y devolvés sus datos con el esquema JSON pedido.
Reglas:
- Los montos colombianos usan punto de miles y coma decimal: \"$ 1.234.567,89\". En cada monto poné en \"raw\" el texto tal cual aparece y en \"value\" el número normalizado con punto decimal y sin separador de miles (\"1234567.89\").
- Impuestos: IVA 19 %, 5 % o 0 % (exento o excluido); INC 8 %. En licores puede venir impoconsumo o ICL como valor aparte por línea: no lo sumes al precio.
- \"prices_include_tax\" es true solo si los precios unitarios ya traen el IVA incluido.
- El NIT del proveedor va sin puntos y el dígito de verificación (el que va después del guion) en \"dv\".
- \"pack_hint\" son las unidades por presentación si la factura lo dice (\"CJ X12\" = 12); si no, null.
- La fecha va como AAAA-MM-DD.
- Si un dato no se lee, devolvé null. No inventes nada.
- En \"low_confidence\" listá lo que leíste con duda como \"linea N campo\" con el nombre del campo del esquema (por ejemplo \"linea 2 quantity\") o solo el campo si es de la cabecera (\"total\").
- Si el documento no es una factura o no se puede leer, poné \"unreadable\": true.";

fn amount_schema() -> Value {
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["raw", "value"],
        "properties": {
            "raw": { "type": ["string", "null"] },
            "value": { "type": ["string", "null"] }
        }
    })
}

/// Esquema estricto de la factura.
pub fn invoice_schema() -> Value {
    let nullable = json!({ "type": ["string", "null"] });
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": [
            "supplier", "invoice_number", "issue_date", "cufe", "subtotal", "tax_total",
            "total", "prices_include_tax", "lines", "low_confidence", "unreadable"
        ],
        "properties": {
            "supplier": {
                "type": "object",
                "additionalProperties": false,
                "required": ["name", "nit", "dv"],
                "properties": { "name": nullable, "nit": nullable, "dv": nullable }
            },
            "invoice_number": nullable,
            "issue_date": nullable,
            "cufe": nullable,
            "subtotal": amount_schema(),
            "tax_total": amount_schema(),
            "total": amount_schema(),
            "prices_include_tax": { "type": "boolean" },
            "lines": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": [
                        "code", "barcode", "description", "quantity", "unit", "unit_price",
                        "discount", "tax_rate", "line_total", "pack_hint"
                    ],
                    "properties": {
                        "code": nullable,
                        "barcode": nullable,
                        "description": { "type": "string" },
                        "quantity": amount_schema(),
                        "unit": nullable,
                        "unit_price": amount_schema(),
                        "discount": amount_schema(),
                        "tax_rate": nullable,
                        "line_total": amount_schema(),
                        "pack_hint": { "type": ["integer", "null"] }
                    }
                }
            },
            "low_confidence": { "type": "array", "items": { "type": "string" } },
            "unreadable": { "type": "boolean" }
        }
    })
}

/// Cuerpo de la petición a `/v1/messages`.
pub fn build_request(cfg: &AiConfig, files: &[(String, Vec<u8>)], known: &[KnownCode]) -> Value {
    let b64 = base64::engine::general_purpose::STANDARD;
    let mut content: Vec<Value> = files
        .iter()
        .map(|(mime, data)| {
            if mime == "application/pdf" {
                json!({
                    "type": "document",
                    "source": { "type": "base64", "media_type": mime, "data": b64.encode(data) }
                })
            } else {
                json!({
                    "type": "image",
                    "source": { "type": "base64", "media_type": mime, "data": b64.encode(data) }
                })
            }
        })
        .collect();
    let mut text = String::from(
        "Leé esta factura de proveedor (puede tener varias páginas) y devolvé sus datos con el esquema.",
    );
    if !known.is_empty() {
        text.push_str("\nCódigos que ya conocemos de este proveedor:");
        for k in known.iter().take(100) {
            text.push_str(&format!("\n- {} = {}", k.code, k.product_name));
        }
    }
    content.push(json!({ "type": "text", "text": text }));
    json!({
        "model": cfg.model,
        "max_tokens": MAX_TOKENS,
        "fallbacks": "default",
        "output_config": {
            "effort": "low",
            "format": { "type": "json_schema", "schema": invoice_schema() }
        },
        "system": SYSTEM_PROMPT,
        "messages": [{ "role": "user", "content": content }]
    })
}

#[derive(Deserialize)]
struct Amount {
    raw: Option<String>,
    value: Option<String>,
}

impl Amount {
    fn get(&self) -> Option<Decimal> {
        amount_from(self.value.as_deref(), self.raw.as_deref())
    }
}

#[derive(Deserialize)]
struct OutSupplier {
    name: Option<String>,
    nit: Option<String>,
    dv: Option<String>,
}

#[derive(Deserialize)]
struct OutLine {
    code: Option<String>,
    barcode: Option<String>,
    description: Option<String>,
    quantity: Amount,
    unit: Option<String>,
    unit_price: Amount,
    discount: Amount,
    tax_rate: Option<String>,
    line_total: Amount,
    pack_hint: Option<Decimal>,
}

#[derive(Deserialize)]
struct OutInvoice {
    supplier: OutSupplier,
    invoice_number: Option<String>,
    issue_date: Option<String>,
    cufe: Option<String>,
    subtotal: Amount,
    tax_total: Amount,
    total: Amount,
    prices_include_tax: bool,
    lines: Vec<OutLine>,
    low_confidence: Vec<String>,
    unreadable: bool,
}

/// Nombre del campo del esquema → nombre en la línea del contrato.
fn field_name(schema_field: &str) -> String {
    let f = schema_field.trim();
    let mapped = match f {
        "quantity" | "cantidad" => "qty",
        "unit price" | "unit_price" | "precio" | "precio unitario" => "unit_cost",
        "description" | "descripcion" => "raw_description",
        "code" | "codigo" => "raw_code",
        "barcode" | "codigo de barras" => "raw_barcode",
        "unit" | "unidad" => "unit_raw",
        "discount" | "descuento" => "discount",
        "tax rate" | "tax_rate" | "iva" => "tax_rate",
        "line total" | "line_total" | "total" => "line_total",
        "pack hint" | "pack_hint" => "pack_factor",
        other => other,
    };
    mapped.replace(' ', "_")
}

/// "linea 3 quantity" → (3, "qty"). `None` si es de la cabecera.
pub fn parse_low_confidence(item: &str) -> Option<(usize, String)> {
    let norm = normalize_description(item);
    let mut parts = norm.splitn(3, ' ');
    let first = parts.next()?;
    if !first.starts_with("line") {
        return None;
    }
    let n: usize = parts.next()?.parse().ok()?;
    let field = parts.next().unwrap_or("").to_string();
    Some((n, field_name(&field)))
}

/// Convierte la salida del modelo a la factura común.
fn to_invoice(out: OutInvoice) -> ParsedInvoice {
    let mut lines: Vec<ParsedLine> = out
        .lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| ParsedLine {
            code: clean(l.code.as_deref()),
            barcode: clean(l.barcode.as_deref())
                .map(|b| b.chars().filter(char::is_ascii_digit).collect::<String>())
                .filter(|b| (8..=14).contains(&b.len())),
            description: clean(l.description.as_deref())
                .unwrap_or_else(|| format!("Línea {}", i + 1)),
            qty: l.quantity.get().unwrap_or(Decimal::ZERO),
            unit: clean(l.unit.as_deref()),
            unit_price: l.unit_price.get(),
            discount: l.discount.get().unwrap_or(Decimal::ZERO).abs(),
            tax_rate: l.tax_rate.as_deref().and_then(parse_amount),
            icl_amount: Decimal::ZERO,
            line_total: l.line_total.get(),
            pack_hint: l
                .pack_hint
                .filter(|p| *p >= Decimal::from(2) && *p <= Decimal::from(1000)),
            low_confidence: vec![],
        })
        .collect();
    let mut header_low = Vec::new();
    for item in &out.low_confidence {
        match parse_low_confidence(item) {
            Some((n, field)) if (1..=lines.len()).contains(&n) => {
                let lc = &mut lines[n - 1].low_confidence;
                if !lc.contains(&field) {
                    lc.push(field);
                }
            }
            _ => header_low.push(item.trim().to_string()),
        }
    }
    let nit = clean(out.supplier.nit.as_deref())
        .map(|n| n.split('-').next().unwrap_or("").to_string())
        .map(|n| n.chars().filter(char::is_ascii_digit).collect::<String>())
        .filter(|n| !n.is_empty());
    ParsedInvoice {
        supplier_name: clean(out.supplier.name.as_deref()),
        supplier_nit: nit,
        supplier_dv: clean(out.supplier.dv.as_deref())
            .filter(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_digit())),
        invoice_number: clean(out.invoice_number.as_deref()),
        issue_date: out
            .issue_date
            .as_deref()
            .and_then(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok()),
        cufe: clean(out.cufe.as_deref()).filter(|c| c.len() >= 40),
        subtotal: out.subtotal.get(),
        tax_total: out.tax_total.get(),
        total: out.total.get(),
        prices_include_tax: out.prices_include_tax,
        lines,
        header_low_confidence: header_low,
        unreadable: out.unreadable,
    }
    .normalize()
}

/// Lee la respuesta 200 de `/v1/messages`: primero `stop_reason`, después el
/// bloque de texto con el JSON.
pub fn parse_response(body: &Value) -> Result<(ParsedInvoice, Value, Option<String>), String> {
    let model = body
        .get("model")
        .and_then(Value::as_str)
        .map(str::to_string);
    match body.get("stop_reason").and_then(Value::as_str) {
        Some("end_turn") => {}
        Some("refusal") => return Err(MSG_REFUSAL.into()),
        Some("max_tokens") => return Err(MSG_TOO_LONG.into()),
        other => {
            tracing::warn!(stop_reason = ?other, "lectura de factura: stop_reason inesperado");
            return Err(MSG_FAILED.into());
        }
    }
    let text = body
        .get("content")
        .and_then(Value::as_array)
        .and_then(|blocks| {
            blocks
                .iter()
                .find(|b| b.get("type").and_then(Value::as_str) == Some("text"))
        })
        .and_then(|b| b.get("text"))
        .and_then(Value::as_str)
        .ok_or_else(|| MSG_FAILED.to_string())?;
    let raw: Value = serde_json::from_str(text).map_err(|e| {
        tracing::warn!(error = %e, "lectura de factura: JSON inválido");
        MSG_FAILED.to_string()
    })?;
    let out: OutInvoice = serde_json::from_value(raw.clone()).map_err(|e| {
        tracing::warn!(error = %e, "lectura de factura: JSON fuera del esquema");
        MSG_FAILED.to_string()
    })?;
    let invoice = to_invoice(out);
    if invoice.unreadable || invoice.lines.is_empty() {
        return Err(MSG_UNREADABLE.into());
    }
    Ok((invoice, raw, model))
}

fn transient(status: u16) -> bool {
    status == 429 || status >= 500
}

/// Llama a Claude con reintentos ante 429/5xx/529. El error es un texto
/// listo para mostrar.
pub async fn extract(
    cfg: &AiConfig,
    files: &[(String, Vec<u8>)],
    known: &[KnownCode],
) -> Result<Extraction, String> {
    let http = reqwest::Client::builder()
        .timeout(cfg.timeout)
        .build()
        .map_err(|_| MSG_FAILED.to_string())?;
    let body = build_request(cfg, files, known);
    let url = format!("{}/v1/messages", cfg.base_url);
    let mut attempt = 0;
    loop {
        let res = http
            .post(&url)
            .header("x-api-key", &cfg.api_key)
            .header("anthropic-version", API_VERSION)
            .header("anthropic-beta", BETA)
            .header("content-type", "application/json")
            .json(&body)
            .send()
            .await;
        let retry = match res {
            Ok(r) => {
                let status = r.status().as_u16();
                if r.status().is_success() {
                    let json: Value = r.json().await.map_err(|e| {
                        tracing::warn!(error = %e, "lectura de factura: respuesta no es JSON");
                        MSG_FAILED.to_string()
                    })?;
                    let (invoice, raw, model) = parse_response(&json)?;
                    return Ok(Extraction {
                        invoice,
                        raw,
                        model: model.unwrap_or_else(|| cfg.model.clone()),
                    });
                }
                let text = r.text().await.unwrap_or_default();
                let snippet: String = text.chars().take(500).collect();
                if transient(status) {
                    tracing::warn!(status, body = %snippet, "lectura de factura: error temporal");
                    true
                } else {
                    tracing::error!(status, body = %snippet, "lectura de factura rechazada");
                    return Err(MSG_FAILED.into());
                }
            }
            Err(e) => {
                tracing::warn!(error = %e, "lectura de factura: sin conexión");
                true
            }
        };
        if retry && attempt < MAX_RETRIES {
            attempt += 1;
            tokio::time::sleep(cfg.retry_delay * attempt).await;
            continue;
        }
        return Err(MSG_UNAVAILABLE.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use axum::Router;
    use axum::extract::State;
    use axum::http::{HeaderMap, StatusCode};
    use axum::routing::post;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn model_json() -> Value {
        json!({
            "supplier": { "name": "Distribuidora El Cardón", "nit": "900.456.789-4", "dv": "4" },
            "invoice_number": "POS 4471",
            "issue_date": "2026-12-03",
            "cufe": null,
            "subtotal": { "raw": "$ 150.000", "value": "150000" },
            "tax_total": { "raw": "$ 28.500", "value": "28500" },
            "total": { "raw": "$ 178.500", "value": "178500" },
            "prices_include_tax": false,
            "lines": [
                {
                    "code": "CERV-AG", "barcode": null, "description": "Cerveza Águila lata 330 ml paca x24",
                    "quantity": { "raw": "2", "value": "2" }, "unit": "PACA X24",
                    "unit_price": { "raw": "75.000", "value": "75000" },
                    "discount": { "raw": null, "value": null }, "tax_rate": "19",
                    "line_total": { "raw": "150.000", "value": "150000" }, "pack_hint": 24
                }
            ],
            "low_confidence": ["linea 1 quantity", "total"],
            "unreadable": false
        })
    }

    fn message(stop_reason: &str, text: &str) -> Value {
        json!({
            "id": "msg_prueba",
            "type": "message",
            "role": "assistant",
            "model": "claude-opus-5-5",
            "stop_reason": stop_reason,
            "content": [
                { "type": "thinking", "thinking": "", "signature": "x" },
                { "type": "text", "text": text }
            ]
        })
    }

    #[test]
    fn el_esquema_es_estricto() {
        fn check(v: &Value) {
            if let Some(obj) = v.as_object() {
                if obj.get("type") == Some(&json!("object")) {
                    assert_eq!(obj.get("additionalProperties"), Some(&json!(false)));
                    let props: Vec<&String> =
                        obj["properties"].as_object().unwrap().keys().collect();
                    let req: Vec<&str> = obj["required"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|r| r.as_str().unwrap())
                        .collect();
                    for p in props {
                        assert!(req.contains(&p.as_str()), "falta {p} en required");
                    }
                }
                for k in ["minimum", "maximum", "minLength", "maxLength"] {
                    assert!(!obj.contains_key(k));
                }
                obj.values().for_each(check);
            } else if let Some(arr) = v.as_array() {
                arr.iter().for_each(check);
            }
        }
        check(&invoice_schema());
    }

    #[test]
    fn la_peticion_no_lleva_parametros_prohibidos() {
        let cfg = test_cfg("http://x".into());
        let body = build_request(
            &cfg,
            &[
                ("image/jpeg".into(), vec![0xFF, 0xD8, 0xFF]),
                ("application/pdf".into(), b"%PDF".to_vec()),
            ],
            &[KnownCode {
                code: "AG750".into(),
                product_name: "Aguardiente".into(),
            }],
        );
        assert!(body.get("temperature").is_none());
        assert!(body.get("thinking").is_none());
        assert_eq!(body["fallbacks"], "default");
        assert_eq!(body["output_config"]["effort"], "low");
        assert_eq!(body["output_config"]["format"]["type"], "json_schema");
        let content = body["messages"][0]["content"].as_array().unwrap();
        assert_eq!(content[0]["type"], "image");
        assert_eq!(content[1]["type"], "document");
        assert_eq!(content[1]["source"]["media_type"], "application/pdf");
        assert!(content[2]["text"].as_str().unwrap().contains("AG750"));
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn lee_la_respuesta_del_modelo() {
        let (inv, _raw, model) =
            parse_response(&message("end_turn", &model_json().to_string())).unwrap();
        assert_eq!(model.as_deref(), Some("claude-opus-5-5"));
        assert_eq!(inv.supplier_nit.as_deref(), Some("900456789"));
        assert_eq!(inv.supplier_dv.as_deref(), Some("4"));
        assert_eq!(inv.total, Some(d("178500")));
        let l = &inv.lines[0];
        assert_eq!(l.qty, d("2"));
        assert_eq!(l.unit_price, Some(d("75000")));
        assert_eq!(l.tax_rate, Some(d("19")));
        assert_eq!(l.pack_hint, Some(d("24")));
        assert_eq!(l.low_confidence, vec!["qty".to_string()]);
        assert_eq!(inv.header_low_confidence, vec!["total".to_string()]);
    }

    #[test]
    fn revisa_stop_reason_antes_del_contenido() {
        assert_eq!(
            parse_response(&message("refusal", "")).err().as_deref(),
            Some(MSG_REFUSAL)
        );
        assert_eq!(
            parse_response(&message("max_tokens", "{\"a\":"))
                .err()
                .as_deref(),
            Some(MSG_TOO_LONG)
        );
        assert_eq!(
            parse_response(&message("end_turn", "esto no es json"))
                .err()
                .as_deref(),
            Some(MSG_FAILED)
        );
        let mut unreadable = model_json();
        unreadable["unreadable"] = json!(true);
        assert_eq!(
            parse_response(&message("end_turn", &unreadable.to_string()))
                .err()
                .as_deref(),
            Some(MSG_UNREADABLE)
        );
    }

    #[test]
    fn dudas_por_linea() {
        assert_eq!(
            parse_low_confidence("linea 2 quantity"),
            Some((2, "qty".into()))
        );
        assert_eq!(
            parse_low_confidence("Línea 3 unit_price"),
            Some((3, "unit_cost".into()))
        );
        assert_eq!(parse_low_confidence("total"), None);
    }

    // ---------------------------------------------------- servidor falso

    #[derive(Clone)]
    struct Fake {
        calls: Arc<AtomicUsize>,
        /// Respuestas en orden; la última se repite.
        replies: Arc<Vec<(u16, Value)>>,
    }

    async fn fake_messages(
        State(f): State<Fake>,
        headers: HeaderMap,
        axum::Json(body): axum::Json<Value>,
    ) -> (StatusCode, axum::Json<Value>) {
        assert_eq!(headers["x-api-key"], "llave-de-prueba");
        assert_eq!(headers["anthropic-version"], API_VERSION);
        assert_eq!(headers["anthropic-beta"], BETA);
        assert!(body.get("temperature").is_none());
        let n = f.calls.fetch_add(1, Ordering::SeqCst);
        let (status, reply) = f.replies.get(n).or(f.replies.last()).unwrap().clone();
        (StatusCode::from_u16(status).unwrap(), axum::Json(reply))
    }

    async fn fake_server(replies: Vec<(u16, Value)>) -> (String, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let state = Fake {
            calls: calls.clone(),
            replies: Arc::new(replies),
        };
        let app = Router::new()
            .route("/v1/messages", post(fake_messages))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        (format!("http://{addr}"), calls)
    }

    fn test_cfg(base_url: String) -> AiConfig {
        AiConfig {
            api_key: "llave-de-prueba".into(),
            model: DEFAULT_MODEL.into(),
            base_url,
            retry_delay: Duration::from_millis(5),
            timeout: Duration::from_secs(5),
        }
    }

    fn photo() -> Vec<(String, Vec<u8>)> {
        vec![("image/jpeg".into(), vec![0xFF, 0xD8, 0xFF, 0xE0])]
    }

    #[tokio::test]
    async fn servidor_falso_end_turn() {
        let (url, calls) =
            fake_server(vec![(200, message("end_turn", &model_json().to_string()))]).await;
        let out = extract(&test_cfg(url), &photo(), &[]).await.unwrap();
        assert_eq!(out.invoice.lines.len(), 1);
        assert_eq!(out.invoice.invoice_number.as_deref(), Some("POS 4471"));
        assert_eq!(out.model, "claude-opus-5-5");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn servidor_falso_refusal() {
        let (url, calls) = fake_server(vec![(200, message("refusal", ""))]).await;
        let err = extract(&test_cfg(url), &photo(), &[]).await.err().unwrap();
        assert_eq!(err, MSG_REFUSAL);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn servidor_falso_500_reintenta_dos_veces() {
        let (url, calls) = fake_server(vec![(500, json!({"type": "error"}))]).await;
        let err = extract(&test_cfg(url), &photo(), &[]).await.err().unwrap();
        assert_eq!(err, MSG_UNAVAILABLE);
        assert_eq!(calls.load(Ordering::SeqCst), 3);
    }

    #[tokio::test]
    async fn servidor_falso_529_y_luego_bien() {
        let (url, calls) = fake_server(vec![
            (
                529,
                json!({"type": "error", "error": {"type": "overloaded_error"}}),
            ),
            (200, message("end_turn", &model_json().to_string())),
        ])
        .await;
        assert!(extract(&test_cfg(url), &photo(), &[]).await.is_ok());
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn servidor_falso_400_no_reintenta() {
        let (url, calls) = fake_server(vec![(
            400,
            json!({"type": "error", "error": {"type": "invalid_request_error"}}),
        )])
        .await;
        let err = extract(&test_cfg(url), &photo(), &[]).await.err().unwrap();
        assert_eq!(err, MSG_FAILED);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
