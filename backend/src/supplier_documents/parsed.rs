//! Factura leída, venga del XML de la DIAN o de Claude. Es el formato común
//! que después se cruza con el catálogo y se guarda.

use std::str::FromStr;

use chrono::NaiveDate;
use rust_decimal::Decimal;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedLine {
    pub code: Option<String>,
    pub barcode: Option<String>,
    pub description: String,
    /// Cantidad en la presentación de la factura (cajas, pacas…).
    pub qty: Decimal,
    pub unit: Option<String>,
    /// Precio de la presentación sin IVA.
    pub unit_price: Option<Decimal>,
    pub discount: Decimal,
    /// Tarifa en porcentaje: 19, 5, 8, 0.
    pub tax_rate: Option<Decimal>,
    /// Impuesto a los licores o impoconsumo que se suma al costo.
    pub icl_amount: Decimal,
    /// Total de la línea sin impuestos (cantidad × precio − descuento).
    pub line_total: Option<Decimal>,
    /// Unidades por presentación, si la factura lo dice ("CJ X12").
    pub pack_hint: Option<Decimal>,
    /// Campos dudosos: "qty", "unit_cost", "raw_description"…
    pub low_confidence: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedInvoice {
    pub supplier_name: Option<String>,
    pub supplier_nit: Option<String>,
    pub supplier_dv: Option<String>,
    pub invoice_number: Option<String>,
    pub issue_date: Option<NaiveDate>,
    pub cufe: Option<String>,
    pub subtotal: Option<Decimal>,
    pub tax_total: Option<Decimal>,
    pub total: Option<Decimal>,
    pub prices_include_tax: bool,
    pub lines: Vec<ParsedLine>,
    /// Dudas que no son de una línea ("total", "fecha"…).
    pub header_low_confidence: Vec<String>,
    pub unreadable: bool,
}

impl ParsedInvoice {
    /// Deja los precios sin IVA (regla del proyecto) y completa el total de
    /// cada línea cuando no viene.
    pub fn normalize(mut self) -> Self {
        let hundred = Decimal::from(100);
        for l in &mut self.lines {
            if self.prices_include_tax
                && let (Some(p), Some(rate)) = (l.unit_price, l.tax_rate)
                && rate > Decimal::ZERO
            {
                l.unit_price = Some((p / (Decimal::ONE + rate / hundred)).round_dp(4));
                if let Some(t) = l.line_total {
                    l.line_total = Some((t / (Decimal::ONE + rate / hundred)).round_dp(2));
                }
            }
            if l.pack_hint.is_none() {
                l.pack_hint = l.unit.as_deref().and_then(pack_from_unit);
            }
        }
        self.prices_include_tax = false;
        self
    }
}

/// Unidades por presentación escritas en la unidad o la descripción:
/// "CJ X12", "CAJA X 24", "PACA*6", "X12 UND".
pub fn pack_from_unit(text: &str) -> Option<Decimal> {
    let upper = text.to_uppercase();
    let bytes: Vec<char> = upper.chars().collect();
    for (i, c) in bytes.iter().enumerate() {
        if *c == 'X' || *c == '*' {
            // la X tiene que ir sola o pegada a un número: "CJX12" sí, "XL" no.
            let rest: String = bytes[i + 1..]
                .iter()
                .skip_while(|c| c.is_whitespace())
                .take_while(|c| c.is_ascii_digit())
                .collect();
            if !rest.is_empty()
                && let Ok(n) = rest.parse::<u32>()
                && (2..=1000).contains(&n)
            {
                return Some(Decimal::from(n));
            }
        }
    }
    None
}

/// Lee un monto escrito a la colombiana o con punto decimal:
/// "$ 1.234.567,89", "1234567.89", "12.500", "1,5".
pub fn parse_amount(raw: &str) -> Option<Decimal> {
    let cleaned: String = raw
        .chars()
        .filter(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-'))
        .collect();
    if cleaned.is_empty() || !cleaned.chars().any(|c| c.is_ascii_digit()) {
        return None;
    }
    let dots = cleaned.matches('.').count();
    let commas = cleaned.matches(',').count();
    let normalized = match (dots, commas) {
        (0, 0) => cleaned,
        // "1.234.567,89" o "1.234,5"
        (_, 1) if dots > 0 => cleaned.replace('.', "").replace(',', "."),
        // "1,234,567.89" (formato inglés)
        (1, _) if commas > 0 => cleaned.replace(',', ""),
        // "12,5" coma decimal; "1,234,567" miles en inglés
        (0, 1) => {
            let after = cleaned.rsplit(',').next().unwrap_or("");
            if after.len() == 3 {
                cleaned.replace(',', "")
            } else {
                cleaned.replace(',', ".")
            }
        }
        (0, _) => cleaned.replace(',', ""),
        // "12.500" miles (3 dígitos después) o "12.5" decimal
        (1, 0) => {
            let after = cleaned.rsplit('.').next().unwrap_or("");
            if after.len() == 3 {
                cleaned.replace('.', "")
            } else {
                cleaned
            }
        }
        // "1.234.567"
        (_, 0) => cleaned.replace('.', ""),
        _ => return None,
    };
    Decimal::from_str(&normalized).ok()
}

/// Acepta un decimal ya normalizado ("1234.50") y si no, intenta leer el
/// texto tal cual aparece.
pub fn amount_from(value: Option<&str>, raw: Option<&str>) -> Option<Decimal> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .and_then(|v| Decimal::from_str(v).ok())
        .or_else(|| raw.and_then(parse_amount))
}

pub fn clean(s: Option<&str>) -> Option<String> {
    s.map(|v| v.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|v| !v.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn montos_colombianos() {
        assert_eq!(parse_amount("$ 1.234.567,89"), Some(d("1234567.89")));
        assert_eq!(parse_amount("12.500"), Some(d("12500")));
        assert_eq!(parse_amount("12.5"), Some(d("12.5")));
        assert_eq!(parse_amount("1,5"), Some(d("1.5")));
        assert_eq!(parse_amount("1,234,567.89"), Some(d("1234567.89")));
        assert_eq!(parse_amount("1.234.567"), Some(d("1234567")));
        assert_eq!(parse_amount("150000"), Some(d("150000")));
        assert_eq!(parse_amount("—"), None);
        assert_eq!(amount_from(Some("99.90"), Some("99,90")), Some(d("99.90")));
        assert_eq!(amount_from(Some("x"), Some("99,90")), Some(d("99.90")));
        assert_eq!(amount_from(None, None), None);
    }

    #[test]
    fn presentacion_desde_la_unidad() {
        assert_eq!(pack_from_unit("CJ X12"), Some(d("12")));
        assert_eq!(pack_from_unit("caja x 24"), Some(d("24")));
        assert_eq!(pack_from_unit("PACA*6"), Some(d("6")));
        assert_eq!(pack_from_unit("UND"), None);
        assert_eq!(pack_from_unit("XL"), None);
        assert_eq!(pack_from_unit("X1"), None);
    }

    #[test]
    fn normalizar_quita_el_iva_incluido() {
        let inv = ParsedInvoice {
            prices_include_tax: true,
            lines: vec![ParsedLine {
                description: "Gaseosa".into(),
                qty: d("2"),
                unit: Some("PACA X6".into()),
                unit_price: Some(d("11900")),
                tax_rate: Some(d("19")),
                line_total: Some(d("23800")),
                ..Default::default()
            }],
            ..Default::default()
        }
        .normalize();
        let l = &inv.lines[0];
        assert_eq!(l.unit_price, Some(d("10000")));
        assert_eq!(l.line_total, Some(d("20000")));
        assert_eq!(l.pack_hint, Some(d("6")));
        assert!(!inv.prices_include_tax);
    }
}
