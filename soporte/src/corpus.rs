//! Corpus de conocimiento público: secciones markdown con frontmatter.
//!
//! Se carga completo al arrancar y se inyecta en el prompt del sistema. El corpus
//! es la única fuente de precios y planes que el bot puede citar.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

/// Una sección citable del corpus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub id: String,
    pub title: String,
    pub updated: String,
    pub body: String,
}

#[derive(Debug)]
pub enum CorpusError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    MissingFrontmatter {
        path: PathBuf,
    },
    InvalidField {
        path: PathBuf,
        field: &'static str,
    },
    DuplicateId {
        id: String,
    },
    BudgetExceeded {
        bytes: usize,
        max: usize,
    },
    Empty {
        dir: PathBuf,
    },
}

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(f, "no se pudo leer {}: {source}", path.display())
            }
            Self::MissingFrontmatter { path } => write!(
                f,
                "{} no tiene frontmatter (--- id, titulo, actualizado, publico)",
                path.display()
            ),
            Self::InvalidField { path, field } => {
                write!(
                    f,
                    "{} tiene el campo {field} vacío o inválido",
                    path.display()
                )
            }
            Self::DuplicateId { id } => write!(f, "el id de corpus {id} está repetido"),
            Self::BudgetExceeded { bytes, max } => write!(
                f,
                "el corpus ocupa {bytes} bytes y el tope es {max}; recortá secciones"
            ),
            Self::Empty { dir } => {
                write!(f, "no hay secciones .md en {}", dir.display())
            }
        }
    }
}

impl std::error::Error for CorpusError {}

/// Corpus cargado en memoria, ordenado por id.
#[derive(Debug, Clone)]
pub struct Corpus {
    sections: Vec<Section>,
    bytes: usize,
}

impl Corpus {
    /// Lee todos los `.md` de `dir`, valida el frontmatter y respeta el tope de bytes.
    pub fn load(dir: impl AsRef<Path>, max_bytes: usize) -> Result<Self, CorpusError> {
        let dir = dir.as_ref();
        let mut paths = Vec::new();

        if dir.is_dir() {
            let entries = fs::read_dir(dir).map_err(|source| CorpusError::Read {
                path: dir.to_path_buf(),
                source,
            })?;
            for entry in entries {
                let entry = entry.map_err(|source| CorpusError::Read {
                    path: dir.to_path_buf(),
                    source,
                })?;
                let path = entry.path();
                if path.extension().is_some_and(|ext| ext == "md") {
                    paths.push(path);
                }
            }
        }

        paths.sort();

        if paths.is_empty() {
            return Err(CorpusError::Empty {
                dir: dir.to_path_buf(),
            });
        }

        let mut seen = HashSet::new();
        let mut sections = Vec::with_capacity(paths.len());

        for path in paths {
            let raw = fs::read_to_string(&path).map_err(|source| CorpusError::Read {
                path: path.clone(),
                source,
            })?;
            let section = parse_section(&raw, &path)?;
            if !seen.insert(section.id.clone()) {
                return Err(CorpusError::DuplicateId { id: section.id });
            }
            sections.push(section);
        }

        sections.sort_by(|a, b| a.id.cmp(&b.id));
        let bytes: usize = sections.iter().map(|s| s.body.len()).sum();

        if bytes > max_bytes {
            return Err(CorpusError::BudgetExceeded {
                bytes,
                max: max_bytes,
            });
        }

        Ok(Self { sections, bytes })
    }

    pub fn sections(&self) -> &[Section] {
        &self.sections
    }

    pub fn len(&self) -> usize {
        self.sections.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sections.is_empty()
    }

    /// Bytes de cuerpo, sin frontmatter: lo que realmente se manda al modelo.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

/// Posición del cierre del frontmatter: sólo lo cierra una línea que sea
/// exactamente `---` (se toleran espacios al final). Buscar `"\n---"` truncaba
/// la sección en cuanto una línea empezaba con guiones.
fn fin_del_frontmatter(texto: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    for linea in texto.split_inclusive('\n') {
        let inicio = offset;
        offset += linea.len();
        if linea.trim_end() == "---" {
            return Some((inicio, offset));
        }
    }
    None
}

fn parse_section(raw: &str, path: &Path) -> Result<Section, CorpusError> {
    let text = raw.replace("\r\n", "\n");
    let body_start = text
        .strip_prefix("---\n")
        .ok_or_else(|| CorpusError::MissingFrontmatter {
            path: path.to_path_buf(),
        })?;

    let (cierre, despues) =
        fin_del_frontmatter(body_start).ok_or_else(|| CorpusError::MissingFrontmatter {
            path: path.to_path_buf(),
        })?;

    let frontmatter = &body_start[..cierre];
    let body = body_start[despues..].trim().to_string();

    let mut id = String::new();
    let mut title = String::new();
    let mut updated = String::new();
    let mut publico = false;

    for line in frontmatter.lines() {
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim().trim_matches('"').trim();
        match key.trim() {
            "id" => id = value.to_string(),
            "titulo" => title = value.to_string(),
            "actualizado" => updated = value.to_string(),
            "publico" => publico = value.eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if id.is_empty() || id.contains(char::is_whitespace) {
        return Err(CorpusError::InvalidField {
            path: path.to_path_buf(),
            field: "id",
        });
    }
    if title.is_empty() {
        return Err(CorpusError::InvalidField {
            path: path.to_path_buf(),
            field: "titulo",
        });
    }
    if updated.is_empty() {
        return Err(CorpusError::InvalidField {
            path: path.to_path_buf(),
            field: "actualizado",
        });
    }
    if !publico {
        return Err(CorpusError::InvalidField {
            path: path.to_path_buf(),
            field: "publico",
        });
    }
    if body.is_empty() {
        return Err(CorpusError::InvalidField {
            path: path.to_path_buf(),
            field: "cuerpo",
        });
    }

    Ok(Section {
        id,
        title,
        updated,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir_with(files: &[(&str, &str)]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("corpus-{}", uuid_like()));
        fs::create_dir_all(&dir).expect("crear dir temporal");
        for (name, content) in files {
            fs::write(dir.join(name), content).expect("escribir archivo");
        }
        dir
    }

    fn uuid_like() -> String {
        use std::time::{SystemTime, UNIX_EPOCH};
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("reloj")
            .as_nanos();
        format!("{nanos}-{:?}", std::thread::current().id())
    }

    const VALID: &str = "---\nid: precios\ntitulo: Precios\nactualizado: 2026-12-06\npublico: true\n---\n\nDesde $50.000 al mes.\n";

    #[test]
    fn carga_una_seccion_valida() {
        let dir = dir_with(&[("precios.md", VALID)]);
        let corpus = Corpus::load(&dir, 10_000).expect("corpus válido");

        assert_eq!(corpus.len(), 1);
        let section = &corpus.sections()[0];
        assert_eq!(section.id, "precios");
        assert_eq!(section.title, "Precios");
        assert_eq!(section.updated, "2026-12-06");
        assert_eq!(section.body, "Desde $50.000 al mes.");
        assert_eq!(corpus.bytes(), section.body.len());
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rechaza_id_repetido() {
        let dir = dir_with(&[("a.md", VALID), ("b.md", VALID)]);
        let error = Corpus::load(&dir, 10_000).expect_err("id repetido");

        assert!(matches!(error, CorpusError::DuplicateId { ref id } if id == "precios"));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rechaza_archivo_sin_frontmatter() {
        let dir = dir_with(&[("suelto.md", "Texto sin frontmatter\n")]);
        let error = Corpus::load(&dir, 10_000).expect_err("sin frontmatter");

        assert!(matches!(error, CorpusError::MissingFrontmatter { .. }));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rechaza_seccion_no_publica() {
        let privado = VALID.replace("publico: true", "publico: false");
        let dir = dir_with(&[("precios.md", &privado)]);
        let error = Corpus::load(&dir, 10_000).expect_err("no publico");

        assert!(matches!(
            error,
            CorpusError::InvalidField {
                field: "publico",
                ..
            }
        ));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rechaza_corpus_sobre_el_tope() {
        let dir = dir_with(&[("precios.md", VALID)]);
        let error = Corpus::load(&dir, 5).expect_err("excede el tope");

        assert!(matches!(error, CorpusError::BudgetExceeded { .. }));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn rechaza_directorio_vacio() {
        let dir = dir_with(&[]);
        let error = Corpus::load(&dir, 10_000).expect_err("sin secciones");

        assert!(matches!(error, CorpusError::Empty { .. }));
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn el_cierre_del_frontmatter_tiene_que_ser_una_linea_sola() {
        // Una línea que sólo empieza con `---` no cierra el frontmatter: si no,
        // la sección se trunca en silencio y pierde los campos que vienen después.
        let con_guiones = "---\nid: precios\ntitulo: Precios\nactualizado: 2026-12-06\n---pega\npublico: true\n---\n\nDesde $50.000 al mes.\n";
        let dir = dir_with(&[("precios.md", con_guiones)]);
        let corpus = Corpus::load(&dir, 10_000).expect("corpus válido");

        assert_eq!(corpus.len(), 1);
        assert_eq!(corpus.sections()[0].body, "Desde $50.000 al mes.");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn tolera_espacios_despues_del_cierre() {
        let con_espacios = VALID.replace("publico: true\n---", "publico: true\n---   ");
        let dir = dir_with(&[("precios.md", &con_espacios)]);
        let corpus = Corpus::load(&dir, 10_000).expect("corpus válido");

        assert_eq!(corpus.sections()[0].body, "Desde $50.000 al mes.");
        fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn carga_igual_una_seccion_con_finales_de_linea_windows() {
        let linux = dir_with(&[("precios.md", VALID)]);
        let windows = dir_with(&[("precios.md", &VALID.replace('\n', "\r\n"))]);

        let esperado = Corpus::load(&linux, 10_000).expect("corpus de referencia");
        let con_crlf = Corpus::load(&windows, 10_000).expect("corpus con CRLF");

        assert_eq!(con_crlf.len(), 1);
        assert_eq!(con_crlf.sections(), esperado.sections());
        assert_eq!(con_crlf.sections()[0].body, "Desde $50.000 al mes.");
        fs::remove_dir_all(linux).ok();
        fs::remove_dir_all(windows).ok();
    }

    #[test]
    fn conserva_una_linea_de_guiones_dentro_del_cuerpo() {
        // El frontmatter cierra en el primer `---` solo: una regla markdown en
        // el cuerpo no vuelve a cerrarlo ni se pierde.
        let con_regla = VALID.replace("Desde $50.000 al mes.", "Antes.\n\n---\n\nDespués.");
        let dir = dir_with(&[("precios.md", &con_regla)]);
        let corpus = Corpus::load(&dir, 10_000).expect("corpus válido");

        assert_eq!(corpus.len(), 1);
        assert_eq!(corpus.sections()[0].body, "Antes.\n\n---\n\nDespués.");
        fs::remove_dir_all(dir).ok();
    }
}
