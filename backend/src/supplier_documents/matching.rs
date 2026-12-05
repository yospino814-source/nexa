//! Cruce de cada línea con el catálogo, en el orden del diseño:
//! código de barras exacto → código del proveedor → descripción guardada →
//! parecido por nombre (solo sugiere, nunca asigna) → nada.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

type Tx<'a> = Transaction<'a, Postgres>;

/// Descripción para comparar: minúsculas, sin tildes, sin signos y sin
/// espacios dobles.
pub fn normalize_description(s: &str) -> String {
    let folded: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Un código que parece de barras (EAN-8, UPC, EAN-13, GTIN-14).
pub fn looks_like_barcode(code: &str) -> bool {
    code.chars().all(|c| c.is_ascii_digit()) && matches!(code.len(), 8 | 12 | 13 | 14)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProductSuggestion {
    pub product_id: Uuid,
    pub name: String,
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub score: Decimal,
}

#[derive(Debug, Clone, Default)]
pub struct LineMatch {
    pub product_id: Option<Uuid>,
    pub method: Option<&'static str>,
    pub score: Option<Decimal>,
    pub pack_factor: Option<Decimal>,
    pub suggestions: Vec<ProductSuggestion>,
}

/// Umbral de parecido (el de pg_trgm por defecto).
pub const SIMILARITY_THRESHOLD: f32 = 0.3;

/// Busca el producto de una línea. `supplier_id` es el proveedor reconocido.
pub async fn match_line(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    supplier_id: Option<Uuid>,
    code: Option<&str>,
    barcode: Option<&str>,
    description: &str,
    pack_hint: Option<Decimal>,
) -> Result<LineMatch, sqlx::Error> {
    let mut found: Option<(Uuid, &'static str, Option<Decimal>)> = None;

    // 1. Código de barras (el de la factura o un código del proveedor que
    //    tenga forma de código de barras).
    let mut barcodes: Vec<&str> = barcode.into_iter().collect();
    if let Some(c) = code
        && looks_like_barcode(c)
    {
        barcodes.push(c);
    }
    for b in barcodes {
        let id: Option<Uuid> = sqlx::query_scalar(
            "select id from products
              where tenant_id = $1 and barcode = $2 and archived_at is null
              limit 1",
        )
        .bind(tenant)
        .bind(b)
        .fetch_optional(&mut **tx)
        .await?;
        if let Some(id) = id {
            found = Some((id, "BARRAS", None));
            break;
        }
    }

    if let Some(sid) = supplier_id {
        // 2. Memoria por código del proveedor.
        if found.is_none()
            && let Some(c) = code
        {
            let row: Option<(Uuid, Decimal)> = sqlx::query_as(
                "select sp.product_id, sp.pack_factor
                   from supplier_products sp
                   join products p on p.id = sp.product_id and p.archived_at is null
                  where sp.supplier_id = $1 and sp.supplier_code = $2
                  order by sp.times_confirmed desc
                  limit 1",
            )
            .bind(sid)
            .bind(c)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some((id, f)) = row {
                found = Some((id, "CODIGO_PROVEEDOR", Some(f)));
            }
        }
        // 3. Memoria por descripción normalizada.
        let norm = normalize_description(description);
        if found.is_none() && !norm.is_empty() {
            let row: Option<(Uuid, Decimal)> = sqlx::query_as(
                "select sp.product_id, sp.pack_factor
                   from supplier_products sp
                   join products p on p.id = sp.product_id and p.archived_at is null
                  where sp.supplier_id = $1 and sp.description_norm = $2
                  order by sp.times_confirmed desc
                  limit 1",
            )
            .bind(sid)
            .bind(&norm)
            .fetch_optional(&mut **tx)
            .await?;
            if let Some((id, f)) = row {
                found = Some((id, "MEMORIA", Some(f)));
            }
        }
    }

    if let Some((product_id, method, memory_factor)) = found {
        let pack_factor = match memory_factor {
            Some(f) => f,
            None => remembered_factor(tx, supplier_id, product_id, pack_hint).await?,
        };
        return Ok(LineMatch {
            product_id: Some(product_id),
            method: Some(method),
            score: Some(Decimal::ONE),
            pack_factor: Some(pack_factor),
            suggestions: vec![],
        });
    }

    // 4. Parecido por nombre: solo sugerencias.
    let suggestions = similar_products(tx, tenant, description).await?;
    let top = suggestions.first().map(|s| s.score);
    Ok(LineMatch {
        product_id: None,
        method: if suggestions.is_empty() {
            None
        } else {
            Some("PARECIDO")
        },
        score: top,
        pack_factor: pack_hint,
        suggestions,
    })
}

/// Factor de la presentación: memoria del proveedor; si no, el factor de
/// compra del producto (cuando no es el 1 por defecto); si no, lo que diga
/// la factura ("CJ X12"); si no, 1.
pub async fn remembered_factor(
    tx: &mut Tx<'_>,
    supplier_id: Option<Uuid>,
    product_id: Uuid,
    pack_hint: Option<Decimal>,
) -> Result<Decimal, sqlx::Error> {
    let f: Option<Decimal> = sqlx::query_scalar(
        "select coalesce(
           (select sp.pack_factor from supplier_products sp
             where sp.supplier_id = $1 and sp.product_id = $2 and sp.times_confirmed > 0),
           (select nullif(p.purchase_factor, 1) from products p where p.id = $2),
           $3,
           1)",
    )
    .bind(supplier_id)
    .bind(product_id)
    .bind(pack_hint)
    .fetch_one(&mut **tx)
    .await?;
    Ok(f.unwrap_or(Decimal::ONE))
}

type SuggestionRow = (Uuid, String, Option<String>, Option<String>, Decimal);

async fn similar_products(
    tx: &mut Tx<'_>,
    tenant: Uuid,
    description: &str,
) -> Result<Vec<ProductSuggestion>, sqlx::Error> {
    let text = description.trim();
    if text.chars().count() < 3 {
        return Ok(vec![]);
    }
    let rows: Vec<SuggestionRow> = sqlx::query_as(
        "select p.id, p.name, p.sku, p.barcode,
                round(extensions.similarity(p.name, $2)::numeric, 2) as score
           from products p
          where p.tenant_id = $1 and p.archived_at is null
            and p.name operator(extensions.%) $2
            and extensions.similarity(p.name, $2) >= $3
            and not exists (select 1 from products v where v.parent_id = p.id)
          order by score desc, p.name
          limit 3",
    )
    .bind(tenant)
    .bind(text)
    .bind(SIMILARITY_THRESHOLD)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows
        .into_iter()
        .map(
            |(product_id, name, sku, barcode, score)| ProductSuggestion {
                product_id,
                name,
                sku,
                barcode,
                score: score.round_dp(2),
            },
        )
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normaliza_descripciones() {
        assert_eq!(
            normalize_description("  AGUARDIENTE  Antioqueño 750ml  "),
            "aguardiente antioqueno 750ml"
        );
        assert_eq!(
            normalize_description("Ron (Añejo) x24-und."),
            "ron anejo x24 und"
        );
        assert_eq!(normalize_description("CAFÉ ÁGUILA"), "cafe aguila");
        assert_eq!(normalize_description("   "), "");
    }

    #[test]
    fn reconoce_codigos_de_barras() {
        assert!(looks_like_barcode("7702049000123"));
        assert!(looks_like_barcode("12345678"));
        assert!(!looks_like_barcode("AG750"));
        assert!(!looks_like_barcode("12345"));
    }
}
