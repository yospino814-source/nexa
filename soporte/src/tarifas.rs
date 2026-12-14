use crate::chat::{ChatResponse, Source};
use crate::corpus::Corpus;

/// Solo consultas inequívocas. Las preguntas compuestas requieren contexto.
pub fn consultar(corpus: &Corpus, pregunta: &str) -> Option<ChatResponse> {
    // El último renglón puede ser la pregunta tras agrupar mensajes de WhatsApp.
    let pregunta = pregunta.trim().lines().next_back()?;
    let normal = pregunta.to_lowercase().replace('é', "e").replace('á', "a");
    let palabras: Vec<_> = normal
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect();
    let seccion = corpus
        .sections()
        .iter()
        .find(|s| s.id == "planes-y-precios")?;
    let planes = tabla(seccion)?;
    let consulta = palabras.join(" ");
    let elegido = planes.iter().find(|(nombre, _)| {
        let nombre = nombre.to_lowercase();
        [
            "cuanto cuesta",
            "precio",
            "precio de",
            "precio del plan",
            "cuanto vale",
            "cuanto cuesta el plan",
        ]
        .iter()
        .any(|p| consulta == format!("{p} {nombre}"))
    });
    let reply = if let Some((nombre, precio)) = elegido {
        format!("El plan {nombre} cuesta {precio} al mes sin IVA. El impuesto se suma al precio.")
    } else if matches!(
        consulta.as_str(),
        "precio"
            | "precios"
            | "que precio tiene"
            | "que precio tiene nexa"
            | "cuanto cuesta nexa"
            | "cuanto vale nexa"
            | "que precios manejan"
            | "planes y precios"
            | "precios de nexa"
            | "cuales son los precios"
            | "cuanto cuesta"
            | "cuanto vale"
    ) {
        let lista = planes
            .iter()
            .map(|(n, p)| format!("• {n} {p}"))
            .collect::<Vec<_>>()
            .join("\n");
        format!("Planes mensuales sin IVA (el impuesto se suma al precio)\n{lista}")
    } else {
        return None;
    };
    Some(ChatResponse {
        reply,
        sources: vec![Source {
            id: seccion.id.clone(),
            title: seccion.title.clone(),
        }],
        escalate: false,
    })
}

pub(crate) fn tabla(seccion: &crate::corpus::Section) -> Option<Vec<(&str, &str)>> {
    let (intro, tabla) = seccion
        .body
        .split_once("| Plan | Precio al mes | Sedes | Usuarios |")?;
    if !intro.contains("sin IVA") {
        return None;
    }
    let mut planes = Vec::new();
    for fila in tabla
        .trim()
        .lines()
        .skip(1)
        .take_while(|l| l.starts_with('|'))
    {
        let campos: Vec<_> = fila.trim_matches('|').split('|').map(str::trim).collect();
        let [nombre, precio, _, _] = campos.as_slice() else {
            return None;
        };
        let monto = precio
            .strip_prefix('$')?
            .replace('.', "")
            .parse::<u64>()
            .ok()?;
        if monto == 0 || nombre.is_empty() || planes.iter().any(|(n, _)| n == nombre) {
            return None;
        }
        planes.push((*nombre, *precio));
    }
    if planes.len() != 4 {
        return None;
    }
    Some(planes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn precios_del_corpus_real() {
        let corpus = Corpus::load("corpus", 48_000).unwrap();
        let lista = consultar(&corpus, "¿Qué precio tiene?").unwrap();
        assert_eq!(
            consultar(&corpus, "hola\ntengo un restaurante\nque precio tiene").unwrap(),
            lista
        );
        for (plan, precio) in [
            ("Inicio", "$50.000"),
            ("Negocio", "$70.000"),
            ("Pro", "$90.000"),
            ("Cadena", "$170.000"),
        ] {
            assert!(lista.reply.contains(&format!("{plan} {precio}")));
            let uno = consultar(&corpus, &format!("¿Cuánto cuesta el plan {plan}?")).unwrap();
            assert!(uno.reply.contains(precio) && uno.reply.contains("sin IVA"));
            assert!(!uno.escalate);
        }
        assert!(consultar(&corpus, "¿Cuánto cuesta un usuario extra?").is_none());
    }
}
