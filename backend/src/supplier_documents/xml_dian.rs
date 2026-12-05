//! Lectura del XML de la factura electrónica DIAN (UBL 2.1).
//!
//! Llega de dos formas: el `AttachedDocument` que mandan los proveedores
//! (la factura va escapada o como CDATA dentro de
//! `cac:Attachment/cac:ExternalReference/cbc:Description`) o el `Invoice`
//! directo. También puede venir dentro de un ZIP junto con el PDF.
//! No usa IA: lo que dice el XML es exacto.

use std::io::{Cursor, Read};
use std::str::FromStr;

use chrono::NaiveDate;
use roxmltree::{Document, Node};
use rust_decimal::Decimal;

use super::parsed::{ParsedInvoice, ParsedLine, clean, pack_from_unit};

/// Máximo que se descomprime de cada archivo del ZIP.
const MAX_ZIP_ENTRY: u64 = 8 * 1024 * 1024;

pub const NOT_INVOICE: &str = "El XML no es una factura electrónica que se pueda leer.";

/// Archivos útiles que trae un ZIP de factura.
#[derive(Debug, Default)]
pub struct ZipContents {
    pub xml: Option<Vec<u8>>,
    pub pdf: Option<Vec<u8>>,
}

/// Saca el primer XML y el primer PDF de un ZIP. Cada archivo se lee con
/// tope de tamaño para no caer en un ZIP bomba.
pub fn unzip(bytes: &[u8]) -> Result<ZipContents, String> {
    let mut archive =
        zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| "El ZIP no se pudo abrir.")?;
    let mut out = ZipContents::default();
    for i in 0..archive.len().min(50) {
        let Ok(file) = archive.by_index(i) else {
            continue;
        };
        if file.is_dir() {
            continue;
        }
        let name = file.name().to_lowercase();
        let is_xml = name.ends_with(".xml");
        let is_pdf = name.ends_with(".pdf");
        if (is_xml && out.xml.is_some()) || (is_pdf && out.pdf.is_some()) || !(is_xml || is_pdf) {
            continue;
        }
        let mut data = Vec::new();
        file.take(MAX_ZIP_ENTRY + 1)
            .read_to_end(&mut data)
            .map_err(|_| "El ZIP está dañado.")?;
        if data.len() as u64 > MAX_ZIP_ENTRY {
            return Err("Un archivo del ZIP pesa más de 8 MB.".into());
        }
        if is_xml {
            out.xml = Some(data);
        } else {
            out.pdf = Some(data);
        }
    }
    Ok(out)
}

/// Lee una factura UBL (directa o dentro de un AttachedDocument).
pub fn parse_invoice_xml(bytes: &[u8]) -> Result<ParsedInvoice, String> {
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim_start_matches('\u{feff}');
    let doc = Document::parse(text).map_err(|_| NOT_INVOICE.to_string())?;
    let root = doc.root_element();
    match root.tag_name().name() {
        "Invoice" => parse_ubl(root),
        "AttachedDocument" => {
            // Puede haber varias descripciones (la factura y la respuesta de
            // la DIAN): sirve la que tenga adentro un Invoice.
            for d in root
                .descendants()
                .filter(|n| n.is_element() && n.tag_name().name() == "Description")
                .filter(|n| has_ancestor(*n, "Attachment"))
            {
                let inner = all_text(d);
                if inner.contains("Invoice") {
                    let inner_doc =
                        Document::parse(inner.trim()).map_err(|_| NOT_INVOICE.to_string())?;
                    let inner_root = inner_doc.root_element();
                    if inner_root.tag_name().name() == "Invoice" {
                        return parse_ubl(inner_root);
                    }
                }
            }
            Err(NOT_INVOICE.into())
        }
        _ => Err(NOT_INVOICE.into()),
    }
}

fn has_ancestor(node: Node, name: &str) -> bool {
    node.ancestors()
        .skip(1)
        .any(|a| a.is_element() && a.tag_name().name() == name)
}

/// Texto de un elemento, juntando texto y CDATA.
fn all_text(node: Node) -> String {
    node.children()
        .filter(|c| c.is_text())
        .filter_map(|c| c.text())
        .collect()
}

fn child<'a, 'i>(node: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|c| c.is_element() && c.tag_name().name() == name)
}

fn children<'a, 'i>(node: Node<'a, 'i>, name: &'static str) -> impl Iterator<Item = Node<'a, 'i>> {
    node.children()
        .filter(move |c| c.is_element() && c.tag_name().name() == name)
}

fn path<'a, 'i>(node: Node<'a, 'i>, names: &[&str]) -> Option<Node<'a, 'i>> {
    names.iter().try_fold(node, |n, name| child(n, name))
}

fn text_of(node: Option<Node>) -> Option<String> {
    node.and_then(|n| clean(Some(&all_text(n))))
}

fn dec_of(node: Option<Node>) -> Option<Decimal> {
    text_of(node).and_then(|t| Decimal::from_str(t.trim()).ok())
}

fn parse_ubl(inv: Node) -> Result<ParsedInvoice, String> {
    let party = path(inv, &["AccountingSupplierParty", "Party"]);
    let tax_scheme = party.and_then(|p| child(p, "PartyTaxScheme"));
    let company_id = tax_scheme
        .and_then(|t| child(t, "CompanyID"))
        .or_else(|| party.and_then(|p| path(p, &["PartyLegalEntity", "CompanyID"])));
    let supplier_nit =
        text_of(company_id).map(|n| n.chars().filter(char::is_ascii_digit).collect());
    let supplier_dv = company_id
        .and_then(|c| c.attribute("schemeID"))
        .map(str::trim)
        .filter(|d| d.len() == 1 && d.chars().all(|c| c.is_ascii_digit()))
        .map(str::to_string);
    let supplier_name = text_of(tax_scheme.and_then(|t| child(t, "RegistrationName")))
        .or_else(|| text_of(party.and_then(|p| path(p, &["PartyName", "Name"]))))
        .or_else(|| {
            text_of(party.and_then(|p| path(p, &["PartyLegalEntity", "RegistrationName"])))
        });

    let totals = child(inv, "LegalMonetaryTotal");
    let subtotal = dec_of(totals.and_then(|t| child(t, "LineExtensionAmount")));
    let tax_exclusive = dec_of(totals.and_then(|t| child(t, "TaxExclusiveAmount")));
    let tax_inclusive = dec_of(totals.and_then(|t| child(t, "TaxInclusiveAmount")));
    let total = dec_of(totals.and_then(|t| child(t, "PayableAmount"))).or(tax_inclusive);
    let header_taxes: Vec<Decimal> = children(inv, "TaxTotal")
        .filter_map(|t| dec_of(child(t, "TaxAmount")))
        .collect();
    let tax_total = if header_taxes.is_empty() {
        match (tax_inclusive, tax_exclusive) {
            (Some(i), Some(e)) => Some(i - e),
            _ => None,
        }
    } else {
        Some(header_taxes.iter().copied().sum())
    };

    let mut lines = Vec::new();
    for (idx, line) in children(inv, "InvoiceLine").enumerate() {
        lines.push(parse_line(line, idx));
    }
    if lines.is_empty() {
        return Err(NOT_INVOICE.into());
    }

    Ok(ParsedInvoice {
        supplier_name,
        supplier_nit: supplier_nit.filter(|n: &String| !n.is_empty()),
        supplier_dv,
        invoice_number: text_of(child(inv, "ID")),
        issue_date: text_of(child(inv, "IssueDate"))
            .and_then(|d| NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok()),
        cufe: text_of(child(inv, "UUID")),
        subtotal,
        tax_total,
        total,
        prices_include_tax: false,
        lines,
        header_low_confidence: vec![],
        unreadable: false,
    })
}

fn parse_line(line: Node, idx: usize) -> ParsedLine {
    let qty_node = child(line, "InvoicedQuantity");
    let qty = dec_of(qty_node).unwrap_or(Decimal::ZERO);
    let unit = qty_node
        .and_then(|q| q.attribute("unitCode"))
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty());
    let item = child(line, "Item");
    let description = text_of(item.and_then(|i| child(i, "Description")))
        .or_else(|| text_of(item.and_then(|i| child(i, "Name"))))
        .unwrap_or_else(|| format!("Línea {}", idx + 1));
    let code = text_of(item.and_then(|i| path(i, &["SellersItemIdentification", "ID"])));
    let barcode = text_of(item.and_then(|i| path(i, &["StandardItemIdentification", "ID"])))
        .filter(|b| b.chars().all(|c| c.is_ascii_digit()) && (8..=14).contains(&b.len()));

    // Precio por la cantidad base (casi siempre 1).
    let price = child(line, "Price");
    let price_amount = dec_of(price.and_then(|p| child(p, "PriceAmount")));
    let base_qty = dec_of(price.and_then(|p| child(p, "BaseQuantity")))
        .filter(|b| *b > Decimal::ZERO)
        .unwrap_or(Decimal::ONE);
    let unit_price = price_amount.map(|p| (p / base_qty).round_dp(4));

    // Descuentos (ChargeIndicator=false) restan; cargos suman.
    let mut discount = Decimal::ZERO;
    for ac in children(line, "AllowanceCharge") {
        let amount = dec_of(child(ac, "Amount")).unwrap_or(Decimal::ZERO);
        let is_charge =
            text_of(child(ac, "ChargeIndicator")).is_some_and(|c| c.eq_ignore_ascii_case("true"));
        if is_charge {
            discount -= amount;
        } else {
            discount += amount;
        }
    }

    // Impuestos: IVA (01) e INC (04) dan la tarifa; el impuesto al consumo de
    // licores (02, 08) y los demás nominales se suman al costo.
    let mut iva_rate: Option<Decimal> = None;
    let mut inc_rate: Option<Decimal> = None;
    let mut icl_amount = Decimal::ZERO;
    for tt in children(line, "TaxTotal") {
        for sub in children(tt, "TaxSubtotal") {
            let category = child(sub, "TaxCategory");
            let scheme =
                text_of(category.and_then(|c| path(c, &["TaxScheme", "ID"]))).unwrap_or_default();
            let percent = dec_of(category.and_then(|c| child(c, "Percent")))
                .or_else(|| dec_of(child(sub, "Percent")));
            let amount = dec_of(child(sub, "TaxAmount")).unwrap_or(Decimal::ZERO);
            match scheme.as_str() {
                "01" => iva_rate = percent.or(iva_rate),
                "04" => inc_rate = percent.or(inc_rate),
                "02" | "08" | "35" => icl_amount += amount,
                _ => {}
            }
        }
    }
    if iva_rate.is_none() && inc_rate.is_none() && children(line, "TaxTotal").next().is_none() {
        iva_rate = Some(Decimal::ZERO);
    }

    let pack_hint = unit
        .as_deref()
        .and_then(pack_from_unit)
        .or_else(|| pack_from_unit(&description).filter(|n| *n <= Decimal::from(100)));

    ParsedLine {
        code,
        barcode,
        description,
        qty,
        unit,
        unit_price,
        discount,
        tax_rate: iva_rate.or(inc_rate),
        icl_amount,
        line_total: dec_of(child(line, "LineExtensionAmount")),
        pack_hint,
        low_confidence: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    const LICORES: &str = include_str!("fixtures/attached_licores.xml");
    const DIRECTA: &str = include_str!("fixtures/invoice_iva.xml");

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    #[test]
    fn lee_attached_document_de_licores() {
        let inv = parse_invoice_xml(LICORES.as_bytes()).unwrap();
        assert_eq!(inv.invoice_number.as_deref(), Some("LDG-20871"));
        assert_eq!(inv.supplier_nit.as_deref(), Some("900456789"));
        assert_eq!(inv.supplier_dv.as_deref(), Some("4"));
        assert_eq!(
            inv.supplier_name.as_deref(),
            Some("Licores Del Guajiro S.A.S.")
        );
        assert_eq!(inv.issue_date, NaiveDate::from_ymd_opt(2026, 12, 1));
        assert!(inv.cufe.as_deref().unwrap().starts_with("a1b2"));
        assert_eq!(inv.lines.len(), 2);
        let a = &inv.lines[0];
        assert_eq!(a.description, "Aguardiente Antioqueño 750 ml CJ X12");
        assert_eq!(a.code.as_deref(), Some("AG750"));
        assert_eq!(a.barcode.as_deref(), Some("7702049000123"));
        assert_eq!(a.qty, d("2"));
        assert_eq!(a.unit_price, Some(d("480000")));
        assert_eq!(a.tax_rate, Some(d("5")));
        assert_eq!(a.icl_amount, d("62400"));
        assert_eq!(a.pack_hint, Some(d("12")));
        assert_eq!(a.line_total, Some(d("960000")));
        let r = &inv.lines[1];
        assert_eq!(r.discount, d("12000"));
        assert_eq!(r.line_total, Some(d("588000")));
        assert_eq!(inv.subtotal, Some(d("1548000")));
        assert_eq!(inv.tax_total, Some(d("175800")));
        assert_eq!(inv.total, Some(d("1723800")));
    }

    #[test]
    fn lee_invoice_directo_con_iva_19_y_5() {
        let inv = parse_invoice_xml(DIRECTA.as_bytes()).unwrap();
        assert_eq!(inv.invoice_number.as_deref(), Some("FV-3301"));
        assert_eq!(inv.supplier_nit.as_deref(), Some("901234567"));
        assert_eq!(inv.supplier_dv.as_deref(), Some("7"));
        assert_eq!(inv.lines.len(), 3);
        assert_eq!(inv.lines[0].tax_rate, Some(d("19")));
        assert_eq!(inv.lines[1].tax_rate, Some(d("5")));
        assert_eq!(inv.lines[2].tax_rate, Some(d("0")));
        assert_eq!(inv.lines[1].barcode, None);
        assert_eq!(inv.lines[1].code.as_deref(), Some("ARR-500"));
        // Precio por base de 2 unidades.
        assert_eq!(inv.lines[2].unit_price, Some(d("1500")));
        assert_eq!(inv.tax_total, Some(d("9550")));
        assert_eq!(inv.total, Some(d("80550")));
        assert_eq!(inv.lines[0].pack_hint, Some(d("6")));
    }

    #[test]
    fn rechaza_lo_que_no_es_factura() {
        assert!(parse_invoice_xml(b"<html><body/></html>").is_err());
        assert!(parse_invoice_xml(b"no es xml").is_err());
        assert!(
            parse_invoice_xml(
                br#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"/>"#
            )
            .is_err()
        );
        // Sin DTD: evita entidades externas.
        assert!(
            parse_invoice_xml(
                br#"<!DOCTYPE x [<!ENTITY e SYSTEM "file:///etc/passwd">]><Invoice>&e;</Invoice>"#
            )
            .is_err()
        );
    }

    #[test]
    fn saca_xml_y_pdf_del_zip() {
        let mut buf = Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut buf);
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default();
            w.start_file("ad09001234560002600000123.xml", opts).unwrap();
            w.write_all(LICORES.as_bytes()).unwrap();
            w.start_file("factura.pdf", opts).unwrap();
            w.write_all(b"%PDF-1.4 falso").unwrap();
            w.start_file("leame.txt", opts).unwrap();
            w.write_all(b"hola").unwrap();
            w.finish().unwrap();
        }
        let z = unzip(buf.get_ref()).unwrap();
        assert!(parse_invoice_xml(&z.xml.unwrap()).is_ok());
        assert!(z.pdf.unwrap().starts_with(b"%PDF"));
        assert!(unzip(b"PK no es zip").is_err());
    }
}
