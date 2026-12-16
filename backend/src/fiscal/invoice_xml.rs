//! Borrador local, solo habilitación. Una línea COP, cantidad 1, IVA 19%, sin descuentos.
use super::{Environment, Invoice, amount, cufe};
use crate::settings::BusinessInfo;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Redondeo entero exacto ROUND_HALF_EVEN de (numerador / 100), sin punto flotante (DIAN FEV 1.9 sec. 13.3).
fn round_half_even_div_100(num: u128) -> u64 {
    let q = num / 100;
    let r = num % 100;
    (if r > 50 || (r == 50 && q % 2 == 1) { q + 1 } else { q }) as u64
}

fn tax_scheme_name(code: &str) -> &'static str {
    match code {
        "01" => "IVA",
        "02" => "IC",
        "03" => "ICA",
        "04" => "INC",
        "22" => "Bolsas",
        _ => "No aplica",
    }
}

fn draft(
    i: &Invoice<'_>,
    issuer: &BusinessInfo,
    detail: &Detail,
    key: &str,
) -> Result<String, &'static str> {
    if !matches!(i.environment, Environment::Test) {
        return Err("Solo habilitación");
    }
    let name = issuer.business_name.as_deref().unwrap_or("").trim();
    if name.is_empty() {
        return Err("Falta la razón social del emisor en Configuración > Negocio");
    }
    if detail.lines.is_empty() {
        return Err("Agrega al menos un producto para generar el borrador");
    }
    if issuer.nit.as_deref() != Some(i.issuer) || i.issuer.is_empty() {
        return Err("Falta el NIT del emisor en Configuración > Negocio");
    }
    if !(5..=15).contains(&i.issuer.len()) || !i.issuer.bytes().all(|b| b.is_ascii_digit()) {
        return Err("El NIT del emisor debe tener entre 5 y 15 dígitos numéricos");
    }
    if issuer.iva_responsible.is_none() {
        return Err("Define si el negocio es responsable de IVA en Configuración > Negocio");
    }
    let dv = crate::procurement::nit_dv(i.issuer).to_string();
    if issuer.dv.as_ref() != Some(&dv) {
        return Err("El dígito de verificación (DV) del NIT no coincide; revisa Configuración > Negocio");
    }
    if i.buyer.is_empty() || !i.buyer.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err("La identificación del comprador debe ser alfanumérica sin espacios");
    }
    if i.number.is_empty() || !i.number.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("El número del documento debe ser alfanumérico sin espacios");
    }
    let date =
        chrono::NaiveDate::parse_from_str(i.date, "%Y-%m-%d").map_err(|_| "Fecha inválida")?;
    let time = chrono::NaiveTime::parse_from_str(
        i.time.strip_suffix("-05:00").ok_or("Zona inválida")?,
        "%H:%M:%S",
    )
    .map_err(|_| "Hora inválida")?;
    if date.to_string() != i.date || format!("{time}-05:00") != i.time {
        return Err("Fecha u hora no canónica");
    }
    if issuer.iva_responsible == Some(false) && i.iva != 0 {
        return Err("Un emisor no responsable de IVA no puede cobrar IVA; usa tarifa 0 % o actualiza el negocio");
    }
    let total_tax = i.iva.checked_add(i.inc).and_then(|t| t.checked_add(i.ica));
    if i.ica != 0
        || total_tax.and_then(|t| i.base.checked_add(t)) != Some(i.total)
        || i.base != detail.base
        || i.iva != detail.iva
        || i.inc != detail.inc
    {
        return Err("Importes no soportados o sin conciliar");
    }
    let hash = cufe(i, key)?;
    let xml = format!(
        r#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"
 xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"
 xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2">
<!-- BORRADOR LOCAL SIN FIRMA NI VALIDEZ FISCAL -->
<cbc:UBLVersionID>UBL 2.1</cbc:UBLVersionID><cbc:ProfileExecutionID>2</cbc:ProfileExecutionID>
<cbc:ID>{number}</cbc:ID><cbc:UUID schemeID="2" schemeName="CUFE-SHA384">{hash}</cbc:UUID>
<cbc:IssueDate>{date}</cbc:IssueDate><cbc:IssueTime>{time}-05:00</cbc:IssueTime>
<cbc:InvoiceTypeCode>01</cbc:InvoiceTypeCode><cbc:DocumentCurrencyCode>COP</cbc:DocumentCurrencyCode>
<cac:AccountingSupplierParty><cac:Party><cac:PartyTaxScheme>
<cbc:RegistrationName>{name}</cbc:RegistrationName><cbc:CompanyID schemeID="{dv}" schemeName="31">{nit}</cbc:CompanyID>
<cac:TaxScheme><cbc:ID>{supplier_scheme}</cbc:ID><cbc:Name>{supplier_scheme_name}</cbc:Name></cac:TaxScheme>
</cac:PartyTaxScheme></cac:Party></cac:AccountingSupplierParty>
<cac:AccountingCustomerParty><cac:Party><cac:PartyIdentification><cbc:ID>{buyer}</cbc:ID></cac:PartyIdentification></cac:Party></cac:AccountingCustomerParty>
<cac:TaxTotal><cbc:TaxAmount currencyID="COP">{tax}</cbc:TaxAmount>{groups}</cac:TaxTotal>
<cac:LegalMonetaryTotal><cbc:LineExtensionAmount currencyID="COP">{base}</cbc:LineExtensionAmount>
<cbc:TaxExclusiveAmount currencyID="COP">{base}</cbc:TaxExclusiveAmount><cbc:TaxInclusiveAmount currencyID="COP">{total}</cbc:TaxInclusiveAmount>
<cbc:PayableAmount currencyID="COP">{total}</cbc:PayableAmount></cac:LegalMonetaryTotal>
{lines}</Invoice>"#,
        number = i.number,
        name = escape(name),
        supplier_scheme = if issuer.iva_responsible == Some(true) { "01" } else { "ZZ" },
        supplier_scheme_name = if issuer.iva_responsible == Some(true) { "IVA" } else { "No aplica" },
        nit = i.issuer,
        buyer = i.buyer,
        tax = amount(detail.tax),
        base = amount(i.base),
        total = amount(i.total),
        lines = detail.lines,
        groups = detail.groups
    );
    roxmltree::Document::parse(&xml).map_err(|_| "XML inválido")?;
    Ok(xml)
}

#[test]
fn invoice_and_guards() {
    let mut i = Invoice {
        number: "SETT1",
        date: "2026-01-15",
        time: "10:30:00-05:00",
        base: 10000,
        iva: 1900,
        inc: 0,
        ica: 0,
        total: 11900,
        issuer: "900123456",
        buyer: "1234567890",
        environment: Environment::Test,
    };
    let mut b = BusinessInfo {
        name: "Tienda".into(),
        business_name: Some("A & B".into()),
        nit: Some(i.issuer.into()),
        dv: Some("8".into()),
        iva_responsible: Some(true),
    };
    let detail = compute(&[line("Papel <A>", 1, 10000, 19)]).unwrap();
    let xml = draft(&i, &b, &detail, "clave-ficticia").unwrap();
    assert!(!xml.contains("clave-ficticia"));
    let doc = roxmltree::Document::parse(&xml).unwrap();
    for (tag, value) in [
        ("Description", "Papel <A>"),
        ("RegistrationName", "A & B"),
        ("PayableAmount", "119.00"),
        ("UUID", cufe(&i, "clave-ficticia").unwrap().as_str()),
    ] {
        assert_eq!(
            doc.descendants()
                .find(|n| n.has_tag_name(tag))
                .unwrap()
                .text(),
            Some(value)
        );
    }
    b.nit = Some("800197268".into());
    assert!(draft(&i, &b, &detail, "k").is_err());
    b.nit = Some(i.issuer.into());
    i.total += 1;
    assert!(draft(&i, &b, &detail, "k").is_err());
    i.total -= 1;
    i.environment = Environment::Production;
    assert!(draft(&i, &b, &detail, "k").is_err());
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::fiscal) struct Preview {
    lines: Vec<Item>,
}

fn default_tax_code() -> String {
    "01".to_string()
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    description: String,
    quantity: u32,
    unit_cents: u64,
    rate: u8,
    #[serde(default = "default_tax_code")]
    tax_code: String,
    #[serde(default)]
    discount_cents: u64,
}

struct Detail {
    base: u64,
    iva: u64,
    inc: u64,
    tax: u64,
    groups: String,
    lines: String,
}

fn subtotal(tax_code: &str, rate: u8, base: u64, tax: u64) -> String {
    let scheme_name = tax_scheme_name(tax_code);
    format!(
        r#"<cac:TaxSubtotal><cbc:TaxableAmount currencyID="COP">{}</cbc:TaxableAmount><cbc:TaxAmount currencyID="COP">{}</cbc:TaxAmount><cac:TaxCategory><cbc:Percent>{rate}</cbc:Percent><cac:TaxScheme><cbc:ID>{tax_code}</cbc:ID><cbc:Name>{scheme_name}</cbc:Name></cac:TaxScheme></cac:TaxCategory></cac:TaxSubtotal>"#,
        amount(base),
        amount(tax)
    )
}

// T-03 + T-16: agrupa por (tributo, tarifa) con aritmética entera exacta y redondeo ROUND_HALF_EVEN.
fn compute(items: &[Item]) -> Result<Detail, &'static str> {
    if !(1..=100).contains(&items.len()) {
        return Err("Se requieren entre 1 y 100 productos");
    }
    let mut groups = std::collections::BTreeMap::<(String, u8), (u64, u64)>::new();
    let mut lines = String::new();
    let mut base: u64 = 0;
    let mut iva_total: u64 = 0;
    let mut inc_total: u64 = 0;
    let mut tax: u64 = 0;
    for (idx, item) in items.iter().enumerate() {
        let name = item.description.trim();
        let code = item.tax_code.trim();
        let valid_code = matches!(code, "01" | "02" | "04" | "22" | "ZZ");
        let valid_rate = match code {
            "01" => matches!(item.rate, 0 | 5 | 19),
            "04" => matches!(item.rate, 0 | 4 | 8 | 16),
            "ZZ" => item.rate == 0,
            _ => item.rate <= 100,
        };
        // Tope: numeric(14,2) de PostgreSQL = 99_999_999_999_999 centavos.
        if name.is_empty()
            || name.chars().count() > 150
            || name.chars().any(char::is_control)
            || !(1..=10000).contains(&item.quantity)
            || item.unit_cents > 99_999_999_999_999
            || !valid_code
            || !valid_rate
        {
            return Err("Revisa descripción, cantidad, precio sin IVA, tributo (01/04/ZZ) y tarifa válida");
        }
        let gross = u64::from(item.quantity)
            .checked_mul(item.unit_cents)
            .ok_or("Importe fuera de rango")?;
        if gross > 99_999_999_999_999 {
            return Err("Importe fuera de rango");
        }
        if item.discount_cents > gross {
            return Err("El descuento de línea no puede superar el valor bruto");
        }
        let net = gross - item.discount_cents;
        let line_tax = round_half_even_div_100(u128::from(net) * u128::from(item.rate));
        base = base.checked_add(net).ok_or("Base gravable fuera de rango")?;
        tax = tax.checked_add(line_tax).ok_or("Impuesto fuera de rango")?;
        if code == "01" {
            iva_total += line_tax;
        } else if code == "04" {
            inc_total += line_tax;
        }
        let group = groups.entry((code.to_string(), item.rate)).or_default();
        group.0 += net;
        group.1 += line_tax;

        let allowance_xml = if item.discount_cents > 0 {
            format!(
                r#"<cac:AllowanceCharge><cbc:ID>1</cbc:ID><cbc:ChargeIndicator>false</cbc:ChargeIndicator><cbc:Amount currencyID="COP">{}</cbc:Amount><cbc:BaseAmount currencyID="COP">{}</cbc:BaseAmount></cac:AllowanceCharge>"#,
                amount(item.discount_cents),
                amount(gross)
            )
        } else {
            String::new()
        };

        lines.push_str(&format!(
            r#"<cac:InvoiceLine><cbc:ID>{}</cbc:ID><cbc:InvoicedQuantity unitCode="EA">{}</cbc:InvoicedQuantity>
<cbc:LineExtensionAmount currencyID="COP">{}</cbc:LineExtensionAmount>{}
<cac:TaxTotal><cbc:TaxAmount currencyID="COP">{}</cbc:TaxAmount>{}</cac:TaxTotal>
<cac:Item><cbc:Description>{}</cbc:Description></cac:Item>
<cac:Price><cbc:PriceAmount currencyID="COP">{}</cbc:PriceAmount></cac:Price></cac:InvoiceLine>
"#,
            idx + 1,
            item.quantity,
            amount(net),
            allowance_xml,
            amount(line_tax),
            subtotal(code, item.rate, net, line_tax),
            escape(name),
            amount(item.unit_cents)
        ));
    }
    Ok(Detail {
        base,
        iva: iva_total,
        inc: inc_total,
        tax,
        lines,
        groups: groups
            .into_iter()
            .map(|((code, rate), (b, t))| subtotal(&code, rate, b, t))
            .collect(),
    })
}

pub(in crate::fiscal) fn preview(
    issuer: &BusinessInfo,
    input: &Preview,
) -> Result<serde_json::Value, &'static str> {
    let detail = compute(&input.lines)?;
    let now = chrono::Utc::now().with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).unwrap());
    let i = Invoice {
        number: "BORRADOR1",
        date: &now.format("%Y-%m-%d").to_string(),
        time: &now.format("%H:%M:%S%:z").to_string(),
        base: detail.base,
        iva: detail.iva,
        inc: detail.inc,
        ica: 0,
        total: detail.base + detail.tax,
        issuer: issuer.nit.as_deref().unwrap_or(""),
        buyer: "222222222222",
        environment: Environment::Test,
    };
    let xml = draft(&i, issuer, &detail, "NEXA-SOLO-BORRADOR")?;
    Ok(
        serde_json::json!({"xml":xml,"base":amount(i.base),"iva":amount(i.iva),"total":amount(i.total),"signed":false,"submitted":false}),
    )
}

#[cfg(test)]
fn line(name: &str, quantity: u32, unit_cents: u64, rate: u8) -> Item {
    Item {
        description: name.into(),
        quantity,
        unit_cents,
        rate,
        tax_code: "01".into(),
        discount_cents: 0,
    }
}

#[test]
fn github_vectors() {
    // dian-kit/examples/basic-invoice.ts
    let a = compute(&[line("A", 10, 15000000, 19), line("B", 1, 250000000, 19)]).unwrap();
    assert_eq!((a.base, a.tax), (400000000, 76000000));
    // facturacion-dian-api/docs/examples/factura-electronica.json
    let b = compute(&[line("C", 100, 50000, 19), line("D", 100, 50000, 19)]).unwrap();
    assert_eq!((b.base, b.tax), (10000000, 1900000));
    assert_eq!(b.groups.matches("<cac:TaxSubtotal>").count(), 1);
}

#[test]
fn mixed_rates_preview() {
    let b = BusinessInfo {
        name: "Nexa".into(),
        business_name: Some("Nexa & Co".into()),
        nit: Some("900123456".into()),
        dv: Some("8".into()),
        iva_responsible: Some(true),
    };
    let result = preview(
        &b,
        &Preview {
            lines: vec![line("A", 2, 10000, 19), line("B", 1, 1010, 5)],
        },
    )
    .unwrap();
    assert_eq!(result["total"], "248.60");
    let xml = result["xml"].as_str().unwrap();
    assert!(!xml.contains("NEXA-SOLO-BORRADOR"));
    assert_eq!(xml.matches("<cac:InvoiceLine>").count(), 2);
    assert_eq!(xml.matches("<cac:TaxSubtotal>").count(), 4);
    assert_eq!(result["submitted"], false);
    assert!(compute(&[]).is_err());
    assert!(compute(&[line("A", 1, u64::MAX, 19)]).is_err());
    assert!(compute(&[line("A", 1, 100, 8)]).is_err());
}

#[test]
fn etapa1_iva0_inc_discounts_and_non_iva_issuer() {
    let b = BusinessInfo {
        name: "Restaurante".into(),
        business_name: Some("Restaurante \"El Sol\" SAS".into()),
        nit: Some("900123456".into()),
        dv: Some("8".into()),
        iva_responsible: Some(false),
    };
    let result = preview(
        &b,
        &Preview {
            lines: vec![
                Item {
                    description: "Agua exenta".into(),
                    quantity: 2,
                    unit_cents: 5000,
                    rate: 0,
                    tax_code: "01".into(),
                    discount_cents: 1000,
                },
                Item {
                    description: "Plato consumo".into(),
                    quantity: 1,
                    unit_cents: 25000,
                    rate: 8,
                    tax_code: "04".into(),
                    discount_cents: 0,
                },
            ],
        },
    )
    .unwrap();
    // Base = (10000 - 1000) + 25000 = 34000 ($340.00); INC 8 % de 25000 = 2000 ($20.00); Total = $360.00
    assert_eq!(result["base"], "340.00");
    assert_eq!(result["iva"], "0.00");
    assert_eq!(result["total"], "360.00");
    let xml = result["xml"].as_str().unwrap();
    assert!(xml.contains("&quot;El Sol&quot;"));
    assert!(xml.contains("<cac:AllowanceCharge>"));
    assert!(xml.contains("<cbc:ID>04</cbc:ID><cbc:Name>INC</cbc:Name>"));
    assert!(xml.contains("<cbc:ID>ZZ</cbc:ID><cbc:Name>No aplica</cbc:Name>"));
    // Un no responsable de IVA no puede cobrar IVA.
    assert!(preview(&b, &Preview { lines: vec![line("Papel", 1, 10000, 19)] }).is_err());
}