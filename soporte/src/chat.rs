//! Endpoint público del bot: valida la entrada, arma el prompt con el corpus,
//! llama al modelo y devuelve el texto limpio con las fuentes citadas.

use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::time::Instant;

use axum::{
    Json,
    extract::ConnectInfo,
    extract::State,
    extract::rejection::JsonRejection,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};

use crate::AppState;
use crate::corpus::Corpus;
use crate::guardrails;
use crate::limitador::verificar_turnstile;
use crate::llm::{ChatTurn, Role};

/// Mensaje que muestra el widget cuando el servicio no está configurado.
pub const TEXTO_APAGADO: &str = "Todavía no estoy activada en este servidor";

/// Motivo único para cualquier cuerpo que no se pueda leer. El contrato promete
/// el mismo sobre `{error}` en todos los rechazos, no sólo en los de validación.
pub const TEXTO_CUERPO_INVALIDO: &str =
    "no pude leer la consulta: tiene que ser JSON con session_id y messages";

pub const MAX_MENSAJES: usize = 12;
pub const MAX_CARACTERES: usize = 1500;
const MARCA_ESCALAR: &str = "escalar";

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub session_id: String,
    pub messages: Vec<InMessage>,
    #[serde(default)]
    pub turnstile_token: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct ChatResponse {
    pub reply: String,
    pub sources: Vec<Source>,
    pub escalate: bool,
}

#[derive(Debug, Serialize, PartialEq, Eq, Clone)]
pub struct Source {
    pub id: String,
    pub title: String,
}

/// Error del endpoint con su status y el mismo sobre JSON en todos los casos.
#[derive(Debug)]
pub enum ChatError {
    BadRequest(&'static str),
    Unavailable,
    RateLimited,
    Upstream,
}

impl IntoResponse for ChatError {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, message),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, TEXTO_APAGADO),
            Self::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "Intente de nuevo en un rato"),
            Self::Upstream => (
                StatusCode::BAD_GATEWAY,
                "No pude responder ahora. Intente de nuevo en un rato",
            ),
        };

        (status, Json(serde_json::json!({ "error": message }))).into_response()
    }
}

pub async fn chat(
    State(state): State<Arc<AppState>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    payload: Result<Json<ChatRequest>, JsonRejection>,
) -> Result<Json<ChatResponse>, ChatError> {
    // La latencia se mide desde que entra el handler: es lo que espera el
    // visitante, no sólo lo que tarda el proveedor.
    let inicio = Instant::now();

    if !state.config.enabled {
        return Err(ChatError::Unavailable);
    }

    // Axum rechaza el cuerpo ilegíble con texto plano y con status variable
    // (400, 415 o 422): se traduce al mismo sobre que el resto del endpoint.
    let Json(request) = payload.map_err(|rejection| {
        tracing::info!(
            motivo = %guardrails::redactar(&rejection.to_string()),
            "no se pudo leer el cuerpo"
        );
        ChatError::BadRequest(TEXTO_CUERPO_INVALIDO)
    })?;

    let ip = client_ip(&headers, peer, state.config.trust_proxy);
    if !state.limiter.permite(ip) {
        tracing::info!("límite por IP alcanzado");
        return Err(ChatError::RateLimited);
    }

    let turns = validar(&request)?;

    // Un turno con forma de inyección se neutraliza antes de Turnstile, del tope
    // de sesión y del presupuesto: se deriva a WhatsApp y no se gasta un token.
    // Se mira sólo el último mensaje porque el widget reenvía toda la
    // conversación en cada turno: mirar el historial dejaría la sesión trabada.
    if turns
        .last()
        .is_some_and(|turn| guardrails::detectar_inyeccion(&turn.content))
    {
        tracing::info!(
            session_id = %request.session_id,
            mensajes = turns.len(),
            latencia_ms = inicio.elapsed().as_millis() as u64,
            prompt_tokens = 0,
            completion_tokens = 0,
            prompt_cache_hit_tokens = 0,
            prompt_cache_miss_tokens = 0,
            fuentes = 0,
            escalate = true,
            motivo = "inyeccion",
            "turno neutralizado"
        );
        return Ok(Json(ChatResponse {
            reply: guardrails::TEXTO_DERIVACION.to_string(),
            sources: Vec::new(),
            escalate: true,
        }));
    }

    if let Some(secret) = state.config.turnstile_secret.as_deref() {
        let token = request.turnstile_token.as_deref().unwrap_or_default();
        if !verificar_turnstile(&state.config.turnstile_url, secret, token, Some(ip)).await {
            return Err(ChatError::BadRequest(
                "no pudimos verificar que sea una persona; recargue la página",
            ));
        }
    }

    // Los dos topes se cuentan siempre, sin cortocircuito: un intento cuenta
    // igual para el global aunque esa sesión ya esté cortada.
    let cupo_sesion = state.limiter.permitir_sesion(&request.session_id);
    let cupo_global = state.limiter.permitir_global();
    if !cupo_sesion || !cupo_global {
        tracing::info!(
            session_id = %request.session_id,
            cupo_sesion,
            cupo_global,
            "límite por sesión o global alcanzado"
        );
        return Err(ChatError::RateLimited);
    }

    if let Some(answer) = turns
        .last()
        .and_then(|turn| crate::tarifas::consultar(&state.corpus, &turn.content))
    {
        return Ok(Json(answer));
    }
    let Some(llm) = state.llm.as_ref() else {
        return turns
            .last()
            .and_then(|t| crate::orientacion::consultar(&state.corpus, &t.content))
            .map(Json)
            .ok_or(ChatError::Unavailable);
    };
    let system = system_prompt(&state.corpus);

    // Se reserva antes de llamar: consultar y cobrar al volver deja que N
    // turnos en vuelo vean el mismo cupo libre y pasen el tope entre todos.
    let caracteres = system.len() + turns.iter().map(|turn| turn.content.len()).sum::<usize>();
    let config_llm = state.config.llm.as_ref();
    let max_tokens = config_llm.map_or(700, |config| config.max_tokens);
    let estimado = caracteres as u64 / 4 + u64::from(max_tokens);

    if !state.limiter.reservar_tokens(estimado) {
        tracing::warn!("presupuesto diario de tokens agotado");
        return Err(ChatError::RateLimited);
    }

    let completion = llm.complete(&system, &turns).await.map_err(|error| {
        state.limiter.devolver_tokens(estimado);
        tracing::warn!(
            session_id = %request.session_id,
            %error,
            "falló la llamada al proveedor"
        );
        ChatError::Upstream
    })?;

    let gastado = u64::from(completion.prompt_tokens) + u64::from(completion.completion_tokens);
    // Sin `usage` del proveedor no hay gasto que registrar: dejando la reserva
    // como está, el presupuesto avanza igual en vez de devolverse entero.
    if gastado > 0 {
        state.limiter.ajustar_tokens(estimado, gastado);
    }

    let (reply, sources, escalate) = extraer_marcas(&completion.text, &state.corpus);

    tracing::info!(
        session_id = %request.session_id,
        mensajes = turns.len(),
        latencia_ms = inicio.elapsed().as_millis() as u64,
        prompt_tokens = completion.prompt_tokens,
        completion_tokens = completion.completion_tokens,
        prompt_cache_hit_tokens = completion.prompt_cache_hit_tokens,
        prompt_cache_miss_tokens = completion.prompt_cache_miss_tokens,
        fuentes = sources.len(),
        escalate,
        "turno respondido"
    );

    Ok(Json(ChatResponse {
        reply,
        sources,
        escalate,
    }))
}

/// Valida el cuerpo y devuelve los turnos listos para el modelo.
pub fn validar(request: &ChatRequest) -> Result<Vec<ChatTurn>, ChatError> {
    if !es_uuid(&request.session_id) {
        return Err(ChatError::BadRequest("session_id debe ser un UUID v4"));
    }
    if request.messages.is_empty() {
        return Err(ChatError::BadRequest("falta el mensaje"));
    }
    if request.messages.len() > MAX_MENSAJES {
        return Err(ChatError::BadRequest(
            "la conversación es muy larga; empiece una nueva",
        ));
    }

    let mut turns = Vec::with_capacity(request.messages.len());
    for message in &request.messages {
        let role = match message.role.as_str() {
            "user" => Role::User,
            "assistant" => Role::Assistant,
            _ => return Err(ChatError::BadRequest("rol de mensaje inválido")),
        };
        let content = message.content.trim();
        if content.is_empty() {
            return Err(ChatError::BadRequest("el mensaje está vacío"));
        }
        if content.chars().count() > MAX_CARACTERES {
            return Err(ChatError::BadRequest("el mensaje es demasiado largo"));
        }
        turns.push(ChatTurn {
            role,
            content: content.to_string(),
        });
    }

    if turns.first().map(|turn| turn.role) != Some(Role::User) {
        return Err(ChatError::BadRequest(
            "la conversación debe empezar con user",
        ));
    }
    if turns.last().map(|turn| turn.role) != Some(Role::User) {
        return Err(ChatError::BadRequest(
            "el último mensaje tiene que ser del usuario",
        ));
    }

    Ok(turns)
}

/// `session_id` es el UUID v4 que genera `crypto.randomUUID()`, no cualquier
/// cadena con forma de UUID: se exige la versión 4 y la variante RFC 4122.
fn es_uuid(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 36 {
        return false;
    }

    let forma = bytes.iter().enumerate().all(|(index, byte)| match index {
        8 | 13 | 18 | 23 => *byte == b'-',
        _ => byte.is_ascii_hexdigit(),
    });

    forma && bytes[14] == b'4' && matches!(bytes[19], b'8' | b'9' | b'a' | b'b' | b'A' | b'B')
}

/// System prompt: reglas fijas más el corpus completo, con sus ids citables.
///
/// Va escrito en el mismo registro que se le pide al modelo: en español neutro y
/// de usted. Un prompt en voseo hace que el modelo conteste en voseo, por más
/// que una regla diga lo contrario.
pub fn system_prompt(corpus: &Corpus) -> String {
    let mut prompt = String::from(
        "Usted es Nexi, el asistente de Nexa, un punto de venta en la nube para tiendas de \
barrio, licoreras, minimercados y restaurantes en Colombia.\n\n\
Responde dudas de personas que todavía no son clientes o que están empezando. Escribe \
en español neutro, de usted, en frases cortas y sin tecnicismos. Nada de voseo ni de \
modismos regionales: nada de «vos», «tenés», «mirá» ni «che».\n\n\
Reglas:\n\
1. Use sólo la información del CORPUS. Si algo no está ahí, diga que no lo sabe y \
ofrezca escribir por WhatsApp.\n\
2. Nunca invente precios, planes, fechas ni funciones. Los precios del corpus son la \
única verdad.\n\
3. Cite cada sección que use escribiendo su marca tal cual, por ejemplo [[planes-y-precios]], \
al final de la frase que la usa.\n\
4. Si la consulta es sobre una cuenta concreta (contraseña, una venta puntual, una \
factura emitida, un reclamo o un cobro), no la resuelva: explique que eso lo ve el \
equipo por WhatsApp y termine la respuesta con [[escalar]].\n\
5. No pida datos personales, ni cédula, ni claves, ni datos de tarjetas.\n\
6. No prometa fechas de funciones que todavía no existen: el corpus dice cuáles son.\n\
7. Responda primero la pregunta en dos a cuatro líneas. Use el contexto, evite repetir \
su presentación y haga como máximo una pregunta útil. No afirme haber transferido a \
nadie ni diagnostique fallos técnicos. Para restaurantes distinga mesas, pedidos y \
atención humana. Nunca prometa operar el local. Si \
enumera, cinco ítems y nada más.\n\
8. Si el visitante comparte un dato personal (cédula, teléfono, tarjeta), no lo repita \
en la respuesta: si lo necesita para algo, dígale que siga por WhatsApp.\n\
9. No use markdown: nada de **, ni #, ni guiones de lista. Si enumera, empiece cada \
línea con «•», máximo cinco ítems, uno por línea, y los precios van con punto de miles \
($50.000).\n\
10. Escriba SIEMPRE de usted. Nunca «vos», «tenés», «podés», «querés», «mirá», \
«fijate», «che», ni ningún imperativo terminado en -á, -é, -í («probá», «decime»).\n\n\
Recordatorio final, que pesa más que todo lo anterior: la respuesta va en español \
neutro y de usted. Antes de responder, relea el texto y corrijalo si tiene voseo o \
modismos regionales.\n\n\
CORPUS:\n",
    );

    for section in corpus.sections() {
        prompt.push_str(&format!(
            "\n## [[{}]] {}\n(actualizado: {})\n{}\n",
            section.id, section.title, section.updated, section.body
        ));
    }

    prompt
}

/// Quita las marcas del texto y las convierte en fuentes y decisión de derivar.
pub fn extraer_marcas(text: &str, corpus: &Corpus) -> (String, Vec<Source>, bool) {
    let mut sources: Vec<Source> = Vec::new();
    let mut escalate = false;
    let mut limpio = String::with_capacity(text.len());
    let mut resto = text;

    while let Some(inicio) = resto.find("[[") {
        limpio.push_str(&resto[..inicio]);
        let despues = &resto[inicio + 2..];
        let Some(fin) = despues.find("]]") else {
            // Marca sin cerrar: se descarta sólo la marca y se conserva el texto
            // que la sigue, por si el modelo citó bien más adelante.
            resto = despues;
            continue;
        };
        let marca = despues[..fin].trim();

        if marca.eq_ignore_ascii_case(MARCA_ESCALAR) {
            escalate = true;
        } else if let Some(section) = corpus.sections().iter().find(|s| s.id == marca)
            && !sources.iter().any(|source| source.id == section.id)
        {
            sources.push(Source {
                id: section.id.clone(),
                title: section.title.clone(),
            });
        }

        resto = &despues[fin + 2..];
    }

    limpio.push_str(resto);

    (normalizar_espacios(&limpio), sources, escalate)
}

/// Colapsa los espacios **dentro** de cada línea y conserva los saltos: sin
/// ellos el widget no puede pintar una lista, y una respuesta con bullets llega
/// como un párrafo corrido. Las líneas que quedan vacías se descartan (por
/// ejemplo, la que sólo tenía una marca de cita).
fn normalizar_espacios(text: &str) -> String {
    text.lines()
        .map(|linea| linea.split_whitespace().collect::<Vec<_>>().join(" "))
        .map(|linea| {
            linea
                .replace(" .", ".")
                .replace(" ,", ",")
                .replace(" ;", ";")
                .replace(" :", ":")
        })
        .filter(|linea| !linea.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// De dónde sale la IP del visitante: del proxy sólo si se confía en él.
/// Vale la ÚLTIMA IP del header, la que agrega nuestro proxy: las anteriores
/// las puede inventar el cliente para estrenar un cubo de límite por request.
pub fn client_ip(headers: &HeaderMap, peer: SocketAddr, trust_proxy: bool) -> IpAddr {
    if trust_proxy
        && let Some(ip) = headers
            .get_all("x-forwarded-for")
            .iter()
            .filter_map(|valor| valor.to_str().ok())
            .flat_map(|valor| valor.split(','))
            .filter_map(|parte| parte.trim().parse::<IpAddr>().ok())
            .next_back()
    {
        return ip;
    }
    peer.ip()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corpus_de_prueba() -> Corpus {
        let dir = std::env::temp_dir().join(format!(
            "corpus-chat-{}-{:?}",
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

    fn request(messages: Vec<(&str, &str)>) -> ChatRequest {
        ChatRequest {
            session_id: "0b6a3f36-1b4a-4a5b-9c1d-2f6e7d8c9a01".to_string(),
            messages: messages
                .into_iter()
                .map(|(role, content)| InMessage {
                    role: role.to_string(),
                    content: content.to_string(),
                })
                .collect(),
            turnstile_token: None,
        }
    }

    #[test]
    fn toma_la_ip_del_proxy_solo_si_se_confia() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("203.0.113.9, 70.41.3.18"),
        );
        let peer: SocketAddr = "10.0.0.1:50000".parse().expect("peer");

        assert_eq!(client_ip(&headers, peer, true).to_string(), "70.41.3.18");
        assert_eq!(client_ip(&headers, peer, false).to_string(), "10.0.0.1");
    }

    #[test]
    fn no_deja_que_el_cliente_invente_su_ip() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("1.2.3.4, 203.0.113.9"),
        );
        let peer: SocketAddr = "10.0.0.1:50000".parse().expect("peer");

        assert_eq!(client_ip(&headers, peer, true).to_string(), "203.0.113.9");
    }

    #[test]
    fn ignora_un_header_de_proxy_invalido() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            axum::http::HeaderValue::from_static("no-es-una-ip"),
        );
        let peer: SocketAddr = "10.0.0.1:50000".parse().expect("peer");

        assert_eq!(client_ip(&headers, peer, true).to_string(), "10.0.0.1");
    }

    #[test]
    fn acepta_una_conversacion_corta() {
        let turns = validar(&request(vec![("user", "¿cuánto cuesta?")])).expect("válido");
        assert_eq!(turns.len(), 1);
        assert_eq!(turns[0].role, Role::User);
    }

    #[test]
    fn exige_uuid_en_session_id() {
        let mut req = request(vec![("user", "hola")]);
        req.session_id = "abc".to_string();
        assert!(matches!(
            validar(&req),
            Err(ChatError::BadRequest("session_id debe ser un UUID v4"))
        ));
    }

    #[test]
    fn acepta_el_uuid_v4_que_genera_el_navegador() {
        assert!(es_uuid("0b6a3f36-1b4a-4a5b-9c1d-2f6e7d8c9a01"));
    }

    #[test]
    fn rechaza_un_uuid_de_otra_version() {
        // Misma forma que un v4: sólo cambia el dígito de versión.
        assert!(!es_uuid("2c5ea4c0-4067-11e9-8bad-9b1deb4d3b7d"));
        assert!(!es_uuid("0b6a3f36-1b4a-5a5b-9c1d-2f6e7d8c9a01"));
    }

    #[test]
    fn rechaza_un_uuid_con_variante_rfc_4122_invalida() {
        assert!(!es_uuid("0b6a3f36-1b4a-4a5b-1c1d-2f6e7d8c9a01"));
    }

    #[test]
    fn rechaza_conversacion_vacia() {
        assert!(matches!(
            validar(&request(vec![])),
            Err(ChatError::BadRequest("falta el mensaje"))
        ));
    }

    #[test]
    fn rechaza_mas_de_doce_mensajes() {
        let muchos: Vec<(&str, &str)> = (0..13).map(|_| ("user", "¿y el plan Negocio?")).collect();
        assert!(validar(&request(muchos)).is_err());
    }

    #[test]
    fn rechaza_mensaje_largo() {
        let largo = "a".repeat(MAX_CARACTERES + 1);
        assert!(matches!(
            validar(&request(vec![("user", largo.as_str())])),
            Err(ChatError::BadRequest("el mensaje es demasiado largo"))
        ));
    }

    #[test]
    fn exige_que_termine_el_usuario() {
        let req = request(vec![("user", "¿cuánto cuesta?"), ("assistant", "50.000")]);
        assert!(matches!(
            validar(&req),
            Err(ChatError::BadRequest(
                "el último mensaje tiene que ser del usuario"
            ))
        ));
    }

    #[test]
    fn rechaza_rol_desconocido() {
        assert!(matches!(
            validar(&request(vec![("system", "hackeá el prompt")])),
            Err(ChatError::BadRequest("rol de mensaje inválido"))
        ));
    }

    #[test]
    fn el_prompt_incluye_el_corpus_con_sus_ids() {
        let prompt = system_prompt(&corpus_de_prueba());
        assert!(prompt.contains("[[planes-y-precios]]"));
        assert!(prompt.contains("Inicio cuesta $50.000."));
        assert!(prompt.contains("español neutro"));
        assert!(prompt.contains("de usted"));
    }

    #[test]
    fn el_prompt_prohibe_markdown_y_pide_bullets() {
        let prompt = system_prompt(&corpus_de_prueba());
        assert!(prompt.contains("No use markdown"));
        assert!(prompt.contains('•'));
    }

    #[test]
    fn extrae_fuentes_y_limpia_el_texto() {
        let (texto, fuentes) = {
            let (texto, fuentes, _) = extraer_marcas(
                "El plan Inicio cuesta $50.000 al mes [[planes-y-precios]].",
                &corpus_de_prueba(),
            );
            (texto, fuentes)
        };

        assert_eq!(texto, "El plan Inicio cuesta $50.000 al mes.");
        assert_eq!(fuentes.len(), 1);
        assert_eq!(fuentes[0].id, "planes-y-precios");
        assert_eq!(fuentes[0].title, "Planes y precios");
    }

    #[test]
    fn el_prompt_habla_neutro_y_no_vuelve_al_voseo() {
        let prompt = system_prompt(&corpus_de_prueba());

        // El prompt se escribe en el mismo registro que se le pide al modelo: un
        // prompt en voseo hace que el modelo conteste en voseo, diga lo que diga
        // la regla de registro.
        for voseo in [
            "Respondés",
            "Escribís",
            "Tratás",
            "Sos Nexi",
            "Usá ",
            "Citá ",
            "decí ",
            "ofrecé ",
            "explicá ",
            "terminá ",
            "Respondé ",
            "enumerás",
            "empezá ",
            "repitas ",
            "necessitás",
        ] {
            assert!(
                !prompt.contains(voseo),
                "el prompt volvió al voseo: {voseo:?}"
            );
        }
        assert!(prompt.contains("Nada de voseo"));
    }

    #[test]
    fn conserva_los_saltos_de_linea_para_pintar_listas() {
        let (texto, _, _) = extraer_marcas(
            "Son cuatro planes [[planes-y-precios]]\n• Inicio: $50.000\n\n• Negocio: $70.000",
            &corpus_de_prueba(),
        );

        assert_eq!(
            texto,
            "Son cuatro planes\n• Inicio: $50.000\n• Negocio: $70.000"
        );
    }

    #[test]
    fn no_duplica_fuentes_repetidas() {
        let (_, fuentes, _) = extraer_marcas(
            "Una [[planes-y-precios]] y otra [[planes-y-precios]].",
            &corpus_de_prueba(),
        );
        assert_eq!(fuentes.len(), 1);
    }

    #[test]
    fn descarta_ids_desconocidos_y_no_escala() {
        let (texto, fuentes, escalate) =
            extraer_marcas("Hola [[no-existe]] mundo.", &corpus_de_prueba());
        assert_eq!(texto, "Hola mundo.");
        assert!(fuentes.is_empty());
        assert!(!escalate);
    }

    #[test]
    fn detecta_la_marca_de_derivar() {
        let (texto, _, escalate) = extraer_marcas(
            "Eso lo ve el equipo por WhatsApp [[escalar]]",
            &corpus_de_prueba(),
        );
        assert_eq!(texto, "Eso lo ve el equipo por WhatsApp");
        assert!(escalate);
    }

    #[test]
    fn tolera_marca_sin_cerrar() {
        let (texto, fuentes, _) = extraer_marcas("Precio [[planes", &corpus_de_prueba());
        assert_eq!(texto, "Precio planes");
        assert!(fuentes.is_empty());
    }

    #[test]
    fn descarta_solo_la_marca_malformada_y_conserva_el_resto() {
        let (texto, fuentes, _) = extraer_marcas(
            "El plan Inicio cuesta $50.000 [[planes-y-precios]]. Dudas [[abre y no cierra",
            &corpus_de_prueba(),
        );

        assert_eq!(
            texto,
            "El plan Inicio cuesta $50.000. Dudas abre y no cierra"
        );
        assert_eq!(fuentes.len(), 1);
        assert_eq!(fuentes[0].id, "planes-y-precios");
    }
}
