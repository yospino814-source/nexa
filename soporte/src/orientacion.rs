//! Orientación limitada a fichas públicas cuando no hay modelo configurado.
use crate::chat::{ChatResponse, Source};
use crate::corpus::Corpus;

pub fn consultar(corpus: &Corpus, texto: &str) -> Option<ChatResponse> {
    let normal = texto
        .to_lowercase()
        .replace('á', "a")
        .replace('é', "e")
        .replace('í', "i")
        .replace('ó', "o")
        .replace('ú', "u");
    let palabras: Vec<_> = normal
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    let q = palabras.join(" ");
    let contiene = |fragmento: &str| format!(" {q} ").contains(&format!(" {fragmento} "));
    let alguno = |temas: &[&str]| temas.iter().any(|s| contiene(s));
    let humano = alguno(&[
        "contraseña",
        "asesor",
        "humano",
        "reclamo",
        "mi cuenta",
        "mi factura",
    ]);
    let (id, clave) = if humano {
        ("soporte", "asesor")
    } else if matches!(
        q.as_str(),
        "que puedes hacer" | "que hace nexa" | "en que me puedes ayudar"
    ) {
        ("soporte", "capacidades")
    } else if matches!(
        q.as_str(),
        "hola" | "buenas" | "buenos dias" | "buenas tardes" | "buenas noches" | "quien eres"
    ) {
        ("soporte", "saludo")
    } else if alguno(&[
        "sin internet",
        "offline",
        "sin conexion",
        "bold",
        "recordatorios",
        "recordatorio",
        "por peso",
        "granel",
        "comandas por estacion",
    ]) {
        ("lo-que-todavia-no-esta", "pendientes")
    } else if alguno(&["mesa", "mesas", "restaurante", "restaurantes", "restarante"]) {
        ("planes-y-precios", "restaurante")
    } else if alguno(&["prueba", "probar", "excel", "primeros pasos", "empezar"]) {
        ("primeros-pasos", "inicio")
    } else if alguno(&["inventario", "stock", "vencimientos", "kardex"]) {
        ("que-es-nexa", "inventario")
    } else if alguno(&["pedidos", "domicilios"]) {
        ("que-es-nexa", "pedidos")
    } else if alguno(&["facturacion electronica", "factura electronica"]) {
        ("que-es-nexa", "facturacion")
    } else if alguno(&["efectivo", "medios de pago", "nequi"]) {
        ("que-es-nexa", "pagos")
    } else if alguno(&[
        "minimercado",
        "instalar",
        "navegador",
        "tienda",
        "que es nexa",
    ]) {
        ("que-es-nexa", "producto")
    } else {
        return None;
    };
    let seccion = corpus.sections().iter().find(|s| s.id == id)?;
    let prefijo = format!("> {clave} | ");
    let respuesta = seccion
        .body
        .lines()
        .find_map(|l| l.strip_prefix(&prefijo))?
        .trim();
    if respuesta.is_empty() {
        return None;
    }
    Some(ChatResponse {
        reply: respuesta.into(),
        sources: vec![Source {
            id: id.into(),
            title: seccion.title.clone(),
        }],
        escalate: humano,
    })
}
