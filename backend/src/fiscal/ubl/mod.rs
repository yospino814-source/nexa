//! Serializador XML UBL 2.1 completo para la DIAN (Colombia):
//! - Factura Electrónica de Venta (`01` — Anexo Técnico FEV 1.9)
//! - Documento Equivalente Electrónico POS (`20` — Anexo Técnico DEE v1.0, regla DEAN02 contado)
//! - Nota Crédito (`91`) y Nota Débito (`92`)
//! - AttachedDocument UBL 2.1 (contenedor oficial con ApplicationResponse para entrega al adquirente)
//!
//! Todos los importes monetarios se procesan en centavos enteros (`u64`) con redondeo `ROUND_HALF_EVEN`.

pub(crate) mod writer;

use std::collections::BTreeMap;

use crate::fiscal::cufe::{
    Environment, Invoice as KeyInvoice, amount, cude, cufe as compute_cufe,
    software_security_code,
};
use writer::XmlWriter;

/// Identificación del fabricante tecnológico exigida por Art. 11 num. 18 Res. 000165/2023.
pub(crate) const NEXA_SOFTWARE_MANUFACTURER: &str = "NEXA POS";

#[derive(Clone, Debug)]
pub(crate) struct UblIssuer {
    pub(crate) nit: String,
    pub(crate) dv: String,
    pub(crate) registration_name: String,
    pub(crate) commercial_name: String,
    /// `1` Persona Jurídica, `2` Persona Natural.
    pub(crate) person_type_code: String,
    /// Responsabilidades fiscales DIAN Tabla 13.2.6.1 separadas por `;` (ej. `"O-48"` o `"R-99-PN"`).
    pub(crate) fiscal_responsibilities: String,
    pub(crate) iva_responsible: bool,
    pub(crate) municipality_code: String,
    pub(crate) city_name: String,
    pub(crate) department_code: String,
    pub(crate) department_name: String,
    pub(crate) address_line: String,
    pub(crate) email: String,
    pub(crate) commercial_registry: String,
    pub(crate) software_id: String,
    pub(crate) software_pin: String,
}

#[derive(Clone, Debug)]
pub(crate) struct UblCustomer {
    /// `1` Persona Jurídica, `2` Persona Natural.
    pub(crate) person_type_code: String,
    /// Código DIAN Tabla 13.2.1 (`13` CC, `31` NIT, `22` CE, `41` Pasaporte, etc.).
    pub(crate) id_scheme: String,
    pub(crate) id_number: String,
    pub(crate) dv: Option<String>,
    pub(crate) name: String,
    pub(crate) email: Option<String>,
    pub(crate) fiscal_responsibilities: String,
}

impl UblCustomer {
    pub(crate) fn final_consumer() -> Self {
        Self {
            person_type_code: "2".into(),
            id_scheme: "13".into(),
            id_number: "222222222222".into(),
            dv: None,
            name: "Consumidor Final".into(),
            email: None,
            fiscal_responsibilities: "R-99-PN".into(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct UblResolution {
    pub(crate) number: String,
    pub(crate) prefix: String,
    pub(crate) range_from: i64,
    pub(crate) range_to: i64,
    pub(crate) valid_from: String,
    pub(crate) valid_until: String,
    /// Clave técnica (`ClTec`) obligatoria para `FEV (01)`.
    pub(crate) technical_key: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct UblLine {
    pub(crate) code: String,
    pub(crate) description: String,
    pub(crate) quantity: String,
    pub(crate) unit_code: String,
    pub(crate) unit_price_cents: u64,
    pub(crate) gross_cents: u64,
    pub(crate) discount_cents: u64,
    /// Código tributo DIAN Tabla 13.2.2 (`01` IVA, `04` INC, `02` IC, `22` Bolsas, `ZZ` No aplica).
    pub(crate) tax_code: String,
    pub(crate) tax_rate_pct: u8,
}

#[derive(Clone, Debug)]
pub(crate) struct UblPayment {
    /// `1` Contado, `2` Crédito (DEAN02 exige `1` para DEE POS `20`).
    pub(crate) payment_id: String,
    /// Tabla 13.3.4.2 (`10` Efectivo, `48` Tarjeta crédito, `49` Tarjeta débito, `ZZZ` Otro).
    pub(crate) means_code: String,
    pub(crate) due_date: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) struct UblBillingRef {
    pub(crate) invoice_number: String,
    pub(crate) invoice_uuid: String,
    /// `CUFE-SHA384` (FEV 01) o `CUDE-SHA384` (DEE POS 20). Si viene vacío, usa `CUFE-SHA384`.
    pub(crate) invoice_uuid_scheme: String,
    pub(crate) invoice_issue_date: String,
    /// Código de concepto DIAN (`1` Devolución parcial, `2` Anulación, etc.).
    pub(crate) discrepancy_code: String,
    pub(crate) discrepancy_description: String,
}

#[derive(Clone, Debug)]
pub(crate) struct UblDocumentOutput {
    pub(crate) xml: String,
    pub(crate) uuid: String,
    pub(crate) qr_url: String,
    pub(crate) base_cents: u64,
    pub(crate) iva_cents: u64,
    pub(crate) inc_cents: u64,
    pub(crate) total_cents: u64,
}

fn round_half_even_div(num: u128, den: u128) -> u64 {
    let q = num / den;
    let r = num % den;
    let twice_r = r * 2;
    (if twice_r > den || (twice_r == den && q % 2 == 1) {
        q + 1
    } else {
        q
    }) as u64
}

pub(crate) fn round_half_even_div_100(num: u128) -> u64 {
    round_half_even_div(num, 100)
}

fn discount_pct_str(discount_cents: u64, gross_cents: u64) -> String {
    let bp = round_half_even_div(u128::from(discount_cents) * 10_000, u128::from(gross_cents));
    format!("{}.{:02}", bp / 100, bp % 100)
}

pub(crate) fn tax_scheme_name(code: &str) -> &'static str {
    match code {
        "01" => "IVA",
        "02" => "IC",
        "03" => "ICA",
        "04" => "INC",
        "22" => "Bolsas",
        _ => "No aplica",
    }
}

struct ComputedTotals {
    base_cents: u64,
    /// Suma de bases gravables (excluye líneas con código tributario `ZZ` / No aplica).
    taxable_base_cents: u64,
    /// Descuentos globales a nivel de documento (no incluye descuentos de línea ya restados de `base_cents`).
    doc_allowance_cents: u64,
    iva_cents: u64,
    inc_cents: u64,
    ica_cents: u64,
    total_tax_cents: u64,
    payable_cents: u64,
    /// `(tax_code, rate_pct) -> (taxable_base_cents, tax_amount_cents)`
    groups: BTreeMap<(String, u8), (u64, u64)>,
    line_nets: Vec<(u64, u64)>,
}

fn compute_lines(issuer: &UblIssuer, lines: &[UblLine]) -> Result<ComputedTotals, &'static str> {
    if lines.is_empty() || lines.len() > 1000 {
        return Err("El documento debe tener entre 1 y 1000 líneas");
    }
    let mut groups: BTreeMap<(String, u8), (u64, u64)> = BTreeMap::new();
    let mut line_nets = Vec::with_capacity(lines.len());
    let mut base_cents: u64 = 0;
    let mut taxable_base_cents: u64 = 0;
    let mut iva_cents: u64 = 0;
    let mut inc_cents: u64 = 0;
    let mut ica_cents: u64 = 0;
    let mut total_tax_cents: u64 = 0;

    for l in lines {
        if l.description.trim().is_empty() {
            return Err("Descripción de línea vacía");
        }
        if l.discount_cents > l.gross_cents {
            return Err("El descuento no puede superar el valor bruto de la línea");
        }
        let code = l.tax_code.trim();
        if !issuer.iva_responsible && code == "01" && l.tax_rate_pct > 0 {
            return Err("Emisor no responsable de IVA no puede facturar IVA > 0%");
        }
        let net = l.gross_cents - l.discount_cents;
        let is_excluded = code.eq_ignore_ascii_case("ZZ");
        let line_tax = if is_excluded {
            0
        } else {
            round_half_even_div_100(u128::from(net) * u128::from(l.tax_rate_pct))
        };
        base_cents = base_cents.checked_add(net).ok_or("Desbordamiento de base")?;
        if !is_excluded {
            taxable_base_cents = taxable_base_cents
                .checked_add(net)
                .ok_or("Desbordamiento de base gravable")?;
        }
        total_tax_cents = total_tax_cents
            .checked_add(line_tax)
            .ok_or("Desbordamiento de impuestos")?;
        match code {
            "01" => iva_cents += line_tax,
            "04" => inc_cents += line_tax,
            "03" => ica_cents += line_tax,
            _ => {}
        }
        if !is_excluded {
            let g = groups.entry((code.to_string(), l.tax_rate_pct)).or_default();
            g.0 += net;
            g.1 += line_tax;
        }
        line_nets.push((net, line_tax));
    }

    // Verificar tolerancia DIAN FEV 1.9 sec. 13.3: <= $2.00 (200 centavos) por grupo tributario.
    for ((_, rate), (g_base, g_tax)) in &groups {
        let expected = round_half_even_div_100(u128::from(*g_base) * u128::from(*rate));
        if g_tax.abs_diff(expected) > 200 {
            return Err("Diferencia de redondeo tributario supera la tolerancia DIAN de $2.00");
        }
    }

    let payable_cents = base_cents
        .checked_add(total_tax_cents)
        .ok_or("Desbordamiento en total a pagar")?;
    Ok(ComputedTotals {
        base_cents,
        taxable_base_cents,
        doc_allowance_cents: 0,
        iva_cents,
        inc_cents,
        ica_cents,
        total_tax_cents,
        payable_cents,
        groups,
        line_nets,
    })
}

fn write_dian_extensions(
    w: &mut XmlWriter,
    issuer: &UblIssuer,
    resolution: Option<&UblResolution>,
    ssc: &str,
    qr_url: &str,
) {
    w.elem("ext:UBLExtensions", &[], |w| {
        w.elem("ext:UBLExtension", &[], |w| {
            w.elem("ext:ExtensionContent", &[], |w| {
                w.elem("sts:DianExtensions", &[], |w| {
                    if let Some(res) = resolution {
                        w.elem("sts:InvoiceControl", &[], |w| {
                            w.text_elem("sts:InvoiceAuthorization", &[], &res.number);
                            w.elem("sts:AuthorizationPeriod", &[], |w| {
                                w.text_elem("cbc:StartDate", &[], &res.valid_from);
                                w.text_elem("cbc:EndDate", &[], &res.valid_until);
                            });
                            w.elem("sts:AuthorizedInvoices", &[], |w| {
                                w.text_elem("sts:Prefix", &[], &res.prefix);
                                w.text_elem("sts:From", &[], &res.range_from.to_string());
                                w.text_elem("sts:To", &[], &res.range_to.to_string());
                            });
                        });
                    }
                    w.elem("sts:InvoiceSource", &[], |w| {
                        w.text_elem(
                            "cbc:IdentificationCode",
                            &[
                                ("listAgencyID", "6"),
                                ("listAgencyName", "United Nations Economic Commission for Europe"),
                                ("listSchemeURI", "urn:oasis:names:specification:ubl:codelist:gc:CountryIdentificationCode-2.1"),
                            ],
                            "CO",
                        );
                    });
                    w.elem("sts:SoftwareProvider", &[], |w| {
                        w.text_elem(
                            "sts:ProviderID",
                            &[
                                ("schemeAgencyID", "195"),
                                ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                                ("schemeID", &issuer.dv),
                                ("schemeName", "31"),
                            ],
                            &issuer.nit,
                        );
                        w.text_elem(
                            "sts:SoftwareID",
                            &[
                                ("schemeAgencyID", "195"),
                                ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                            ],
                            &issuer.software_id,
                        );
                    });
                    w.text_elem(
                        "sts:SoftwareSecurityCode",
                        &[
                            ("schemeAgencyID", "195"),
                            ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                        ],
                        ssc,
                    );
                    w.elem("sts:AuthorizationProvider", &[], |w| {
                        w.text_elem(
                            "sts:AuthorizationProviderID",
                            &[
                                ("schemeAgencyID", "195"),
                                ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                                ("schemeID", "4"),
                                ("schemeName", "31"),
                            ],
                            "800197268",
                        );
                    });
                    w.text_elem("sts:QRCode", &[], qr_url);
                });
            });
        });
        // Extensión reservada para firma digital XAdES-EPES (Etapa 3 / T-06)
        w.elem("ext:UBLExtension", &[], |w| {
            w.empty_elem("ext:ExtensionContent", &[]);
        });
    });
}

fn write_supplier_party(w: &mut XmlWriter, issuer: &UblIssuer, prefix: &str) {
    let scheme_id = if issuer.iva_responsible { "01" } else { "ZZ" };
    let scheme_name = if issuer.iva_responsible { "IVA" } else { "No aplica" };
    w.elem("cac:AccountingSupplierParty", &[], |w| {
        w.text_elem("cbc:AdditionalAccountID", &[], &issuer.person_type_code);
        w.elem("cac:Party", &[], |w| {
            w.elem("cac:PartyName", &[], |w| {
                w.text_elem("cbc:Name", &[], &issuer.commercial_name);
            });
            w.elem("cac:PhysicalLocation", &[], |w| {
                w.elem("cac:Address", &[], |w| {
                    w.text_elem("cbc:ID", &[], &issuer.municipality_code);
                    w.text_elem("cbc:CityName", &[], &issuer.city_name);
                    w.text_elem("cbc:CountrySubentity", &[], &issuer.department_name);
                    w.text_elem("cbc:CountrySubentityCode", &[], &issuer.department_code);
                    w.elem("cac:AddressLine", &[], |w| {
                        w.text_elem("cbc:Line", &[], &issuer.address_line);
                    });
                    w.elem("cac:Country", &[], |w| {
                        w.text_elem("cbc:IdentificationCode", &[], "CO");
                        w.text_elem("cbc:Name", &[("languageID", "es")], "Colombia");
                    });
                });
            });
            w.elem("cac:PartyTaxScheme", &[], |w| {
                w.text_elem("cbc:RegistrationName", &[], &issuer.registration_name);
                w.text_elem(
                    "cbc:CompanyID",
                    &[
                        ("schemeAgencyID", "195"),
                        ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                        ("schemeID", &issuer.dv),
                        ("schemeName", "31"),
                    ],
                    &issuer.nit,
                );
                w.text_elem("cbc:TaxLevelCode", &[], &issuer.fiscal_responsibilities);
                w.elem("cac:RegistrationAddress", &[], |w| {
                    w.text_elem("cbc:ID", &[], &issuer.municipality_code);
                    w.text_elem("cbc:CityName", &[], &issuer.city_name);
                    w.text_elem("cbc:CountrySubentity", &[], &issuer.department_name);
                    w.text_elem("cbc:CountrySubentityCode", &[], &issuer.department_code);
                    w.elem("cac:AddressLine", &[], |w| {
                        w.text_elem("cbc:Line", &[], &issuer.address_line);
                    });
                    w.elem("cac:Country", &[], |w| {
                        w.text_elem("cbc:IdentificationCode", &[], "CO");
                        w.text_elem("cbc:Name", &[("languageID", "es")], "Colombia");
                    });
                });
                w.elem("cac:TaxScheme", &[], |w| {
                    w.text_elem("cbc:ID", &[], scheme_id);
                    w.text_elem("cbc:Name", &[], scheme_name);
                });
            });
            w.elem("cac:PartyLegalEntity", &[], |w| {
                w.text_elem("cbc:RegistrationName", &[], &issuer.registration_name);
                w.text_elem(
                    "cbc:CompanyID",
                    &[
                        ("schemeAgencyID", "195"),
                        ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                        ("schemeID", &issuer.dv),
                        ("schemeName", "31"),
                    ],
                    &issuer.nit,
                );
                w.elem("cac:CorporateRegistrationScheme", &[], |w| {
                    w.text_elem("cbc:ID", &[], prefix);
                    if !issuer.commercial_registry.trim().is_empty() {
                        w.text_elem("cbc:Name", &[], &issuer.commercial_registry);
                    }
                });
            });
            w.elem("cac:Contact", &[], |w| {
                w.text_elem("cbc:ElectronicMail", &[], &issuer.email);
            });
        });
    });
}

fn write_customer_party(w: &mut XmlWriter, customer: &UblCustomer) {
    w.elem("cac:AccountingCustomerParty", &[], |w| {
        w.text_elem("cbc:AdditionalAccountID", &[], &customer.person_type_code);
        w.elem("cac:Party", &[], |w| {
            w.elem("cac:PartyIdentification", &[], |w| {
                let mut id_attrs = vec![
                    ("schemeAgencyID", "195"),
                    ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                    ("schemeName", customer.id_scheme.as_str()),
                ];
                if let Some(dv) = customer.dv.as_deref() {
                    id_attrs.push(("schemeID", dv));
                }
                w.text_elem("cbc:ID", &id_attrs, &customer.id_number);
            });
            w.elem("cac:PartyName", &[], |w| {
                w.text_elem("cbc:Name", &[], &customer.name);
            });
            w.elem("cac:PartyTaxScheme", &[], |w| {
                w.text_elem("cbc:RegistrationName", &[], &customer.name);
                let mut attrs = vec![
                    ("schemeAgencyID", "195"),
                    ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                    ("schemeName", customer.id_scheme.as_str()),
                ];
                if let Some(dv) = customer.dv.as_deref() {
                    attrs.push(("schemeID", dv));
                }
                w.text_elem("cbc:CompanyID", &attrs, &customer.id_number);
                w.text_elem("cbc:TaxLevelCode", &[], &customer.fiscal_responsibilities);
                w.elem("cac:TaxScheme", &[], |w| {
                    w.text_elem("cbc:ID", &[], "ZZ");
                    w.text_elem("cbc:Name", &[], "No aplica");
                });
            });
            w.elem("cac:PartyLegalEntity", &[], |w| {
                w.text_elem("cbc:RegistrationName", &[], &customer.name);
                let mut legal_attrs = vec![
                    ("schemeAgencyID", "195"),
                    ("schemeAgencyName", "CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"),
                    ("schemeName", customer.id_scheme.as_str()),
                ];
                if let Some(dv) = customer.dv.as_deref() {
                    legal_attrs.push(("schemeID", dv));
                }
                w.text_elem("cbc:CompanyID", &legal_attrs, &customer.id_number);
            });
            if let Some(email) = customer.email.as_deref().filter(|e| !e.trim().is_empty()) {
                w.elem("cac:Contact", &[], |w| {
                    w.text_elem("cbc:ElectronicMail", &[], email.trim());
                });
            }
        });
    });
}

fn write_payment_means(w: &mut XmlWriter, payment: &UblPayment) {
    w.elem("cac:PaymentMeans", &[], |w| {
        w.text_elem("cbc:ID", &[], &payment.payment_id);
        w.text_elem("cbc:PaymentMeansCode", &[], &payment.means_code);
        if let Some(due) = payment.due_date.as_deref().filter(|d| !d.is_empty()) {
            w.text_elem("cbc:PaymentDueDate", &[], due);
        }
    });
}

fn write_tax_totals(w: &mut XmlWriter, groups: &BTreeMap<(String, u8), (u64, u64)>) {
    // Agrupar por código de tributo (un cac:TaxTotal por cada tributo DIAN, con sus TaxSubtotal por tarifa)
    let mut by_code: BTreeMap<&str, Vec<(u8, u64, u64)>> = BTreeMap::new();
    for ((code, rate), (base, tax)) in groups {
        by_code.entry(code.as_str()).or_default().push((*rate, *base, *tax));
    }
    for (code, entries) in by_code {
        let sum_tax: u64 = entries.iter().map(|(_, _, t)| *t).sum();
        let scheme_name = tax_scheme_name(code);
        w.elem("cac:TaxTotal", &[], |w| {
            w.text_elem("cbc:TaxAmount", &[("currencyID", "COP")], &amount(sum_tax));
            for (rate, base, tax) in entries {
                w.elem("cac:TaxSubtotal", &[], |w| {
                    w.text_elem("cbc:TaxableAmount", &[("currencyID", "COP")], &amount(base));
                    w.text_elem("cbc:TaxAmount", &[("currencyID", "COP")], &amount(tax));
                    w.elem("cac:TaxCategory", &[], |w| {
                        w.text_elem("cbc:Percent", &[], &format!("{rate}.00"));
                        w.elem("cac:TaxScheme", &[], |w| {
                            w.text_elem("cbc:ID", &[], code);
                            w.text_elem("cbc:Name", &[], scheme_name);
                        });
                    });
                });
            }
        });
    }
}

fn write_monetary_total(w: &mut XmlWriter, tag: &str, totals: &ComputedTotals) {
    w.elem(tag, &[], |w| {
        w.text_elem("cbc:LineExtensionAmount", &[("currencyID", "COP")], &amount(totals.base_cents));
        w.text_elem("cbc:TaxExclusiveAmount", &[("currencyID", "COP")], &amount(totals.taxable_base_cents));
        w.text_elem("cbc:TaxInclusiveAmount", &[("currencyID", "COP")], &amount(totals.payable_cents));
        // Anexo Técnico DIAN 1.9: AllowanceTotalAmount solo refleja descuentos globales a nivel de documento.
        // Los descuentos de línea ya fueron restados en cada InvoiceLine/LineExtensionAmount.
        if totals.doc_allowance_cents > 0 {
            w.text_elem("cbc:AllowanceTotalAmount", &[("currencyID", "COP")], &amount(totals.doc_allowance_cents));
        }
        w.text_elem("cbc:PayableAmount", &[("currencyID", "COP")], &amount(totals.payable_cents));
    });
}

fn write_doc_lines(
    w: &mut XmlWriter,
    line_tag: &str,
    qty_tag: &str,
    lines: &[UblLine],
    line_nets: &[(u64, u64)],
) {
    for (idx, (l, (net, line_tax))) in lines.iter().zip(line_nets.iter()).enumerate() {
        let code = l.tax_code.trim();
        let scheme_name = tax_scheme_name(code);
        w.elem(line_tag, &[], |w| {
            w.text_elem("cbc:ID", &[], &(idx + 1).to_string());
            w.text_elem(qty_tag, &[("unitCode", &l.unit_code)], &l.quantity);
            w.text_elem("cbc:LineExtensionAmount", &[("currencyID", "COP")], &amount(*net));
            let is_invoice = line_tag == "cac:InvoiceLine";
            let is_debit = line_tag == "cac:DebitNoteLine";
            if *net == 0 {
                // UBL 2.1 XSD: DebitNoteLine no declara cbc:FreeOfChargeIndicator, solo cac:PricingReference
                if !is_debit {
                    w.text_elem("cbc:FreeOfChargeIndicator", &[], "true");
                }
                w.elem("cac:PricingReference", &[], |w| {
                    w.elem("cac:AlternativeConditionPrice", &[], |w| {
                        w.text_elem(
                            "cbc:PriceAmount",
                            &[("currencyID", "COP")],
                            &amount(l.unit_price_cents.max(100)),
                        );
                        w.text_elem("cbc:PriceTypeCode", &[], "01");
                    });
                });
            }
            let write_allowance = |w: &mut XmlWriter| {
                if l.discount_cents > 0 {
                    w.elem("cac:AllowanceCharge", &[], |w| {
                        w.text_elem("cbc:ID", &[], "1");
                        w.text_elem("cbc:ChargeIndicator", &[], "false");
                        w.text_elem("cbc:AllowanceChargeReason", &[], "Descuento comercial");
                        w.text_elem(
                            "cbc:MultiplierFactorNumeric",
                            &[],
                            &discount_pct_str(l.discount_cents, l.gross_cents),
                        );
                        w.text_elem("cbc:Amount", &[("currencyID", "COP")], &amount(l.discount_cents));
                        w.text_elem("cbc:BaseAmount", &[("currencyID", "COP")], &amount(l.gross_cents));
                    });
                }
            };
            let write_tax = |w: &mut XmlWriter| {
                if code.eq_ignore_ascii_case("ZZ") {
                    return;
                }
                w.elem("cac:TaxTotal", &[], |w| {
                    w.text_elem("cbc:TaxAmount", &[("currencyID", "COP")], &amount(*line_tax));
                    w.elem("cac:TaxSubtotal", &[], |w| {
                        w.text_elem("cbc:TaxableAmount", &[("currencyID", "COP")], &amount(*net));
                        w.text_elem("cbc:TaxAmount", &[("currencyID", "COP")], &amount(*line_tax));
                        w.elem("cac:TaxCategory", &[], |w| {
                            w.text_elem("cbc:Percent", &[], &format!("{}.00", l.tax_rate_pct));
                            w.elem("cac:TaxScheme", &[], |w| {
                                w.text_elem("cbc:ID", &[], code);
                                w.text_elem("cbc:Name", &[], scheme_name);
                            });
                        });
                    });
                });
            };
            // UBL 2.1 XSD: InvoiceLine lleva AllowanceCharge antes de TaxTotal; CreditNoteLine/DebitNoteLine al revés.
            if is_invoice {
                write_allowance(w);
                write_tax(w);
            } else {
                write_tax(w);
                write_allowance(w);
            }
            w.elem("cac:Item", &[], |w| {
                w.text_elem("cbc:Description", &[], l.description.trim());
                w.elem("cac:StandardItemIdentification", &[], |w| {
                    w.text_elem("cbc:ID", &[("schemeID", "999")], &l.code);
                });
            });
            w.elem("cac:Price", &[], |w| {
                w.text_elem(
                    "cbc:PriceAmount",
                    &[("currencyID", "COP")],
                    &amount(l.unit_price_cents),
                );
                w.text_elem("cbc:BaseQuantity", &[("unitCode", &l.unit_code)], "1");
            });
        });
    }
}

/// Genera XML UBL 2.1 para Factura Electrónica de Venta (`invoice_type_code = "01"`)
/// o Documento Equivalente Electrónico POS (`invoice_type_code = "20"`, regla DEAN02 contado).
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_invoice_xml(
    env: Environment,
    invoice_type_code: &str,
    number: &str,
    issue_date: &str,
    issue_time: &str,
    issuer: &UblIssuer,
    customer: &UblCustomer,
    resolution: &UblResolution,
    payment: &UblPayment,
    lines: &[UblLine],
) -> Result<UblDocumentOutput, &'static str> {
    let is_pos_dee = invoice_type_code == "20";
    if is_pos_dee && payment.payment_id != "1" {
        return Err("Regla DIAN DEAN02: el Documento Equivalente POS (20) solo admite pago de contado");
    }
    let totals = compute_lines(issuer, lines)?;
    let key_input = KeyInvoice {
        number,
        date: issue_date,
        time: issue_time,
        base: totals.base_cents,
        iva: totals.iva_cents,
        inc: totals.inc_cents,
        ica: totals.ica_cents,
        total: totals.payable_cents,
        issuer: &issuer.nit,
        buyer: &customer.id_number,
        environment: env,
    };
    let (uuid, uuid_scheme) = if is_pos_dee {
        (cude(&key_input, &issuer.software_pin)?, "CUDE-SHA384")
    } else {
        let cl_tec = resolution
            .technical_key
            .as_deref()
            .filter(|k| !k.trim().is_empty())
            .ok_or("La resolución de FEV (01) requiere clave técnica (ClTec)")?;
        (compute_cufe(&key_input, cl_tec)?, "CUFE-SHA384")
    };
    let ssc = software_security_code(&issuer.software_id, &issuer.software_pin, number)?;
    let qr_url = format!("{}{}", env.qr_base_url(), uuid);

    let profile_id = if is_pos_dee {
        "DIAN 2.1: Documento Equivalente Electrónico del tiquete de máquina registradora con sistema P.O.S."
    } else {
        "DIAN 2.1: Factura Electrónica de Venta"
    };
    let customization_id = if is_pos_dee { "20" } else { "10" };

    let mut w = XmlWriter::new();
    w.elem(
        "Invoice",
        &[
            ("xmlns", "urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"),
            ("xmlns:cac", "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"),
            ("xmlns:cbc", "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"),
            ("xmlns:ds", "http://www.w3.org/2000/09/xmldsig#"),
            ("xmlns:ext", "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2"),
            ("xmlns:sts", "dian:gov:co:facturaelectronica:Structures-2-1"),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ],
        |w| {
            write_dian_extensions(w, issuer, Some(resolution), &ssc, &qr_url);
            w.text_elem("cbc:UBLVersionID", &[], "UBL 2.1");
            w.text_elem("cbc:CustomizationID", &[], customization_id);
            w.text_elem("cbc:ProfileID", &[], profile_id);
            w.text_elem("cbc:ProfileExecutionID", &[], env.code());
            w.text_elem("cbc:ID", &[], number);
            w.text_elem(
                "cbc:UUID",
                &[("schemeID", env.code()), ("schemeName", uuid_scheme)],
                &uuid,
            );
            w.text_elem("cbc:IssueDate", &[], issue_date);
            w.text_elem("cbc:IssueTime", &[], issue_time);
            w.text_elem("cbc:InvoiceTypeCode", &[], invoice_type_code);
            w.text_elem("cbc:Note", &[], &format!("Fabricante tecnológico: {NEXA_SOFTWARE_MANUFACTURER}"));
            w.text_elem("cbc:DocumentCurrencyCode", &[], "COP");
            w.text_elem("cbc:LineCountNumeric", &[], &lines.len().to_string());
            write_supplier_party(w, issuer, &resolution.prefix);
            write_customer_party(w, customer);
            write_payment_means(w, payment);
            write_tax_totals(w, &totals.groups);
            write_monetary_total(w, "cac:LegalMonetaryTotal", &totals);
            write_doc_lines(w, "cac:InvoiceLine", "cbc:InvoicedQuantity", lines, &totals.line_nets);
        },
    );
    let xml = w.into_string();
    roxmltree::Document::parse(&xml).map_err(|_| "XML Invoice mal formado")?;
    Ok(UblDocumentOutput {
        xml,
        uuid,
        qr_url,
        base_cents: totals.base_cents,
        iva_cents: totals.iva_cents,
        inc_cents: totals.inc_cents,
        total_cents: totals.payable_cents,
    })
}

/// Genera XML UBL 2.1 para Nota Crédito (`91`) con CUDE, `DiscrepancyResponse` y `BillingReference`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_credit_note_xml(
    env: Environment,
    prefix: &str,
    number: &str,
    issue_date: &str,
    issue_time: &str,
    issuer: &UblIssuer,
    customer: &UblCustomer,
    billing_ref: &UblBillingRef,
    payment: &UblPayment,
    lines: &[UblLine],
) -> Result<UblDocumentOutput, &'static str> {
    let totals = compute_lines(issuer, lines)?;
    let key_input = KeyInvoice {
        number,
        date: issue_date,
        time: issue_time,
        base: totals.base_cents,
        iva: totals.iva_cents,
        inc: totals.inc_cents,
        ica: totals.ica_cents,
        total: totals.payable_cents,
        issuer: &issuer.nit,
        buyer: &customer.id_number,
        environment: env,
    };
    let uuid = cude(&key_input, &issuer.software_pin)?;
    let ssc = software_security_code(&issuer.software_id, &issuer.software_pin, number)?;
    let qr_url = format!("{}{}", env.qr_base_url(), uuid);

    let mut w = XmlWriter::new();
    w.elem(
        "CreditNote",
        &[
            ("xmlns", "urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2"),
            ("xmlns:cac", "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"),
            ("xmlns:cbc", "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"),
            ("xmlns:ds", "http://www.w3.org/2000/09/xmldsig#"),
            ("xmlns:ext", "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2"),
            ("xmlns:sts", "dian:gov:co:facturaelectronica:Structures-2-1"),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ],
        |w| {
            write_dian_extensions(w, issuer, None, &ssc, &qr_url);
            w.text_elem("cbc:UBLVersionID", &[], "UBL 2.1");
            w.text_elem("cbc:CustomizationID", &[], "20");
            w.text_elem("cbc:ProfileID", &[], "DIAN 2.1: Nota Crédito de Factura Electrónica de Venta");
            w.text_elem("cbc:ProfileExecutionID", &[], env.code());
            w.text_elem("cbc:ID", &[], number);
            w.text_elem(
                "cbc:UUID",
                &[("schemeID", env.code()), ("schemeName", "CUDE-SHA384")],
                &uuid,
            );
            w.text_elem("cbc:IssueDate", &[], issue_date);
            w.text_elem("cbc:IssueTime", &[], issue_time);
            w.text_elem("cbc:CreditNoteTypeCode", &[], "91");
            w.text_elem("cbc:Note", &[], &format!("Fabricante tecnológico: {NEXA_SOFTWARE_MANUFACTURER}"));
            w.text_elem("cbc:DocumentCurrencyCode", &[], "COP");
            w.text_elem("cbc:LineCountNumeric", &[], &lines.len().to_string());
            w.elem("cac:DiscrepancyResponse", &[], |w| {
                w.text_elem("cbc:ReferenceID", &[], &billing_ref.invoice_number);
                w.text_elem("cbc:ResponseCode", &[], &billing_ref.discrepancy_code);
                w.text_elem("cbc:Description", &[], &billing_ref.discrepancy_description);
            });
            w.elem("cac:BillingReference", &[], |w| {
                w.elem("cac:InvoiceDocumentReference", &[], |w| {
                    w.text_elem("cbc:ID", &[], &billing_ref.invoice_number);
                    let ref_scheme = if billing_ref.invoice_uuid_scheme.trim().is_empty() {
                        "CUFE-SHA384"
                    } else {
                        billing_ref.invoice_uuid_scheme.trim()
                    };
                    w.text_elem(
                        "cbc:UUID",
                        &[("schemeName", ref_scheme)],
                        &billing_ref.invoice_uuid,
                    );
                    w.text_elem("cbc:IssueDate", &[], &billing_ref.invoice_issue_date);
                });
            });
            write_supplier_party(w, issuer, prefix);
            write_customer_party(w, customer);
            write_payment_means(w, payment);
            write_tax_totals(w, &totals.groups);
            write_monetary_total(w, "cac:LegalMonetaryTotal", &totals);
            write_doc_lines(w, "cac:CreditNoteLine", "cbc:CreditedQuantity", lines, &totals.line_nets);
        },
    );
    let xml = w.into_string();
    roxmltree::Document::parse(&xml).map_err(|_| "XML CreditNote mal formado")?;
    Ok(UblDocumentOutput {
        xml,
        uuid,
        qr_url,
        base_cents: totals.base_cents,
        iva_cents: totals.iva_cents,
        inc_cents: totals.inc_cents,
        total_cents: totals.payable_cents,
    })
}

/// Genera XML UBL 2.1 para Nota Débito (`92`) con CUDE, `DiscrepancyResponse` y `BillingReference`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_debit_note_xml(
    env: Environment,
    prefix: &str,
    number: &str,
    issue_date: &str,
    issue_time: &str,
    issuer: &UblIssuer,
    customer: &UblCustomer,
    billing_ref: &UblBillingRef,
    payment: &UblPayment,
    lines: &[UblLine],
) -> Result<UblDocumentOutput, &'static str> {
    let totals = compute_lines(issuer, lines)?;
    let key_input = KeyInvoice {
        number,
        date: issue_date,
        time: issue_time,
        base: totals.base_cents,
        iva: totals.iva_cents,
        inc: totals.inc_cents,
        ica: totals.ica_cents,
        total: totals.payable_cents,
        issuer: &issuer.nit,
        buyer: &customer.id_number,
        environment: env,
    };
    let uuid = cude(&key_input, &issuer.software_pin)?;
    let ssc = software_security_code(&issuer.software_id, &issuer.software_pin, number)?;
    let qr_url = format!("{}{}", env.qr_base_url(), uuid);

    let mut w = XmlWriter::new();
    w.elem(
        "DebitNote",
        &[
            ("xmlns", "urn:oasis:names:specification:ubl:schema:xsd:DebitNote-2"),
            ("xmlns:cac", "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"),
            ("xmlns:cbc", "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"),
            ("xmlns:ds", "http://www.w3.org/2000/09/xmldsig#"),
            ("xmlns:ext", "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2"),
            ("xmlns:sts", "dian:gov:co:facturaelectronica:Structures-2-1"),
            ("xmlns:xsi", "http://www.w3.org/2001/XMLSchema-instance"),
        ],
        |w| {
            write_dian_extensions(w, issuer, None, &ssc, &qr_url);
            w.text_elem("cbc:UBLVersionID", &[], "UBL 2.1");
            w.text_elem("cbc:CustomizationID", &[], "30");
            w.text_elem("cbc:ProfileID", &[], "DIAN 2.1: Nota Débito de Factura Electrónica de Venta");
            w.text_elem("cbc:ProfileExecutionID", &[], env.code());
            w.text_elem("cbc:ID", &[], number);
            w.text_elem(
                "cbc:UUID",
                &[("schemeID", env.code()), ("schemeName", "CUDE-SHA384")],
                &uuid,
            );
            w.text_elem("cbc:IssueDate", &[], issue_date);
            w.text_elem("cbc:IssueTime", &[], issue_time);
            w.text_elem("cbc:Note", &[], &format!("Fabricante tecnológico: {NEXA_SOFTWARE_MANUFACTURER}"));
            w.text_elem("cbc:DocumentCurrencyCode", &[], "COP");
            w.text_elem("cbc:LineCountNumeric", &[], &lines.len().to_string());
            w.elem("cac:DiscrepancyResponse", &[], |w| {
                w.text_elem("cbc:ReferenceID", &[], &billing_ref.invoice_number);
                w.text_elem("cbc:ResponseCode", &[], &billing_ref.discrepancy_code);
                w.text_elem("cbc:Description", &[], &billing_ref.discrepancy_description);
            });
            w.elem("cac:BillingReference", &[], |w| {
                w.elem("cac:InvoiceDocumentReference", &[], |w| {
                    w.text_elem("cbc:ID", &[], &billing_ref.invoice_number);
                    let ref_scheme = if billing_ref.invoice_uuid_scheme.trim().is_empty() {
                        "CUFE-SHA384"
                    } else {
                        billing_ref.invoice_uuid_scheme.trim()
                    };
                    w.text_elem(
                        "cbc:UUID",
                        &[("schemeName", ref_scheme)],
                        &billing_ref.invoice_uuid,
                    );
                    w.text_elem("cbc:IssueDate", &[], &billing_ref.invoice_issue_date);
                });
            });
            write_supplier_party(w, issuer, prefix);
            write_customer_party(w, customer);
            write_payment_means(w, payment);
            write_tax_totals(w, &totals.groups);
            write_monetary_total(w, "cac:RequestedMonetaryTotal", &totals);
            write_doc_lines(w, "cac:DebitNoteLine", "cbc:DebitedQuantity", lines, &totals.line_nets);
        },
    );
    let xml = w.into_string();
    roxmltree::Document::parse(&xml).map_err(|_| "XML DebitNote mal formado")?;
    Ok(UblDocumentOutput {
        xml,
        uuid,
        qr_url,
        base_cents: totals.base_cents,
        iva_cents: totals.iva_cents,
        inc_cents: totals.inc_cents,
        total_cents: totals.payable_cents,
    })
}

/// Genera el contenedor oficial `AttachedDocument` UBL 2.1 (T-09) que embebe el documento firmado
/// y el `ApplicationResponse` devuelto por la DIAN para entrega al adquirente y conservación legal.
#[allow(clippy::too_many_arguments)]
pub(crate) fn build_attached_document_xml(
    env: Environment,
    doc_number: &str,
    issue_date: &str,
    issue_time: &str,
    issuer: &UblIssuer,
    customer: &UblCustomer,
    signed_document_xml: &str,
    application_response_xml: &str,
) -> Result<String, &'static str> {
    let mut w = XmlWriter::new();
    w.elem(
        "AttachedDocument",
        &[
            ("xmlns", "urn:oasis:names:specification:ubl:schema:xsd:AttachedDocument-2"),
            ("xmlns:cac", "urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2"),
            ("xmlns:cbc", "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2"),
            ("xmlns:ccts", "urn:un:unece:uncefact:data:specification:CoreComponentTypeSchemaModule:2"),
            ("xmlns:ext", "urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2"),
        ],
        |w| {
            w.text_elem("cbc:UBLVersionID", &[], "UBL 2.1");
            w.text_elem("cbc:CustomizationID", &[], "Documentos adjuntos");
            w.text_elem("cbc:ProfileID", &[], "Factura Electrónica de Venta");
            w.text_elem("cbc:ProfileExecutionID", &[], env.code());
            w.text_elem("cbc:ID", &[], doc_number);
            w.text_elem("cbc:IssueDate", &[], issue_date);
            w.text_elem("cbc:IssueTime", &[], issue_time);
            w.text_elem("cbc:DocumentType", &[], "Contenedor de Factura Electrónica");
            w.text_elem("cbc:ParentDocumentID", &[], doc_number);
            w.elem("cac:SenderParty", &[], |w| {
                w.elem("cac:PartyTaxScheme", &[], |w| {
                    w.text_elem("cbc:RegistrationName", &[], &issuer.registration_name);
                    w.text_elem(
                        "cbc:CompanyID",
                        &[
                            ("schemeAgencyID", "195"),
                            ("schemeID", &issuer.dv),
                            ("schemeName", "31"),
                        ],
                        &issuer.nit,
                    );
                    w.text_elem("cbc:TaxLevelCode", &[], &issuer.fiscal_responsibilities);
                    w.elem("cac:TaxScheme", &[], |w| {
                        w.text_elem("cbc:ID", &[], if issuer.iva_responsible { "01" } else { "ZZ" });
                        w.text_elem("cbc:Name", &[], if issuer.iva_responsible { "IVA" } else { "No aplica" });
                    });
                });
            });
            w.elem("cac:ReceiverParty", &[], |w| {
                w.elem("cac:PartyTaxScheme", &[], |w| {
                    w.text_elem("cbc:RegistrationName", &[], &customer.name);
                    w.text_elem("cbc:CompanyID", &[("schemeName", &customer.id_scheme)], &customer.id_number);
                    w.text_elem("cbc:TaxLevelCode", &[], &customer.fiscal_responsibilities);
                    w.elem("cac:TaxScheme", &[], |w| {
                        w.text_elem("cbc:ID", &[], "ZZ");
                        w.text_elem("cbc:Name", &[], "No aplica");
                    });
                });
            });
            w.elem("cac:Attachment", &[], |w| {
                w.elem("cac:ExternalReference", &[], |w| {
                    w.text_elem("cbc:MimeCode", &[], "text/xml");
                    w.text_elem("cbc:EncodingCode", &[], "UTF-8");
                    w.cdata_elem("cbc:Description", &[], signed_document_xml);
                });
            });
            w.elem("cac:ParentDocumentLineReference", &[], |w| {
                w.text_elem("cbc:LineID", &[], "1");
                w.elem("cac:DocumentReference", &[], |w| {
                    w.text_elem("cbc:ID", &[], doc_number);
                    w.text_elem("cbc:DocumentType", &[], "ApplicationResponse");
                    w.elem("cac:Attachment", &[], |w| {
                        w.elem("cac:ExternalReference", &[], |w| {
                            w.text_elem("cbc:MimeCode", &[], "text/xml");
                            w.text_elem("cbc:EncodingCode", &[], "UTF-8");
                            w.cdata_elem("cbc:Description", &[], application_response_xml);
                        });
                    });
                });
            });
        },
    );
    let xml = w.into_string();
    roxmltree::Document::parse(&xml).map_err(|_| "XML AttachedDocument mal formado")?;
    Ok(xml)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_issuer() -> UblIssuer {
        UblIssuer {
            nit: "900123456".into(),
            dv: "8".into(),
            registration_name: "NEXA COMERCIAL S.A.S.".into(),
            commercial_name: "NEXA Tienda".into(),
            person_type_code: "1".into(),
            fiscal_responsibilities: "O-48".into(),
            iva_responsible: true,
            municipality_code: "11001".into(),
            city_name: "Bogotá, D.C.".into(),
            department_code: "11".into(),
            department_name: "Bogotá".into(),
            address_line: "Cra 7 # 71-21".into(),
            email: "facturacion@nexa.local".into(),
            commercial_registry: "00012345".into(),
            software_id: "11111111-2222-3333-4444-555555555555".into(),
            software_pin: "12345".into(),
        }
    }

    fn sample_resolution() -> UblResolution {
        UblResolution {
            number: "18760000001".into(),
            prefix: "SETP".into(),
            range_from: 990000000,
            range_to: 995000000,
            valid_from: "2026-01-01".into(),
            valid_until: "2030-01-01".into(),
            technical_key: Some("fc8eac422eba16e22ffd8c6f94b3f9c6e202".into()),
        }
    }

    fn sample_lines() -> Vec<UblLine> {
        vec![
            UblLine {
                code: "SKU-001".into(),
                description: "Café Especial 500g".into(),
                quantity: "2".into(),
                unit_code: "94".into(),
                unit_price_cents: 25000,
                gross_cents: 50000,
                discount_cents: 5000,
                tax_code: "01".into(),
                tax_rate_pct: 19,
            },
            UblLine {
                code: "SKU-FREE".into(),
                description: "Muestra gratis".into(),
                quantity: "1".into(),
                unit_code: "94".into(),
                unit_price_cents: 0,
                gross_cents: 0,
                discount_cents: 0,
                tax_code: "01".into(),
                tax_rate_pct: 0,
            },
        ]
    }

    #[test]
    fn builds_fev_pos_credit_debit_and_attached_document() {
        let issuer = sample_issuer();
        let customer = UblCustomer::final_consumer();
        let res = sample_resolution();
        let cash = UblPayment {
            payment_id: "1".into(),
            means_code: "10".into(),
            due_date: None,
        };
        let lines = sample_lines();

        // 1. FEV (01)
        let fev = build_invoice_xml(
            Environment::Test,
            "01",
            "SETP990000001",
            "2026-12-16",
            "10:30:00-05:00",
            &issuer,
            &customer,
            &res,
            &cash,
            &lines,
        )
        .unwrap();
        assert_eq!(fev.uuid.len(), 96);
        assert!(fev.xml.contains("sts:DianExtensions"));
        assert!(fev.xml.contains("sts:SoftwareSecurityCode"));
        assert!(fev.xml.contains("cac:PaymentMeans"));
        assert!(fev.xml.contains("NEXA POS"));
        assert!(fev.xml.contains("<cbc:FreeOfChargeIndicator>true</cbc:FreeOfChargeIndicator>"));

        // 2. DEE POS (20) contado OK, crédito rechazado por regla DEAN02
        let pos = build_invoice_xml(
            Environment::Test,
            "20",
            "POS1",
            "2026-12-16",
            "10:31:00-05:00",
            &issuer,
            &customer,
            &res,
            &cash,
            &lines,
        )
        .unwrap();
        assert!(pos.xml.contains("CUDE-SHA384"));
        let credit = UblPayment {
            payment_id: "2".into(),
            means_code: "48".into(),
            due_date: Some("2027-01-16".into()),
        };
        assert!(build_invoice_xml(
            Environment::Test,
            "20",
            "POS2",
            "2026-12-16",
            "10:31:00-05:00",
            &issuer,
            &customer,
            &res,
            &credit,
            &lines,
        )
        .is_err());

        // 3. Nota Crédito (91) y Nota Débito (92)
        let bref = UblBillingRef {
            invoice_number: "SETP990000001".into(),
            invoice_uuid: fev.uuid.clone(),
            invoice_uuid_scheme: "CUFE-SHA384".into(),
            invoice_issue_date: "2026-12-16".into(),
            discrepancy_code: "1".into(),
            discrepancy_description: "Devolución parcial".into(),
        };
        let nc = build_credit_note_xml(
            Environment::Test,
            "NC",
            "NC1",
            "2026-12-16",
            "11:00:00-05:00",
            &issuer,
            &customer,
            &bref,
            &cash,
            &lines,
        )
        .unwrap();
        assert!(nc.xml.contains("<CreditNote "));
        assert!(nc.xml.contains("cac:BillingReference"));

        let nd = build_debit_note_xml(
            Environment::Test,
            "ND",
            "ND1",
            "2026-12-16",
            "11:05:00-05:00",
            &issuer,
            &customer,
            &bref,
            &cash,
            &lines,
        )
        .unwrap();
        assert!(nd.xml.contains("<DebitNote "));
        assert!(nd.xml.contains("cac:RequestedMonetaryTotal"));

        // 4. AttachedDocument
        let attached = build_attached_document_xml(
            Environment::Test,
            "SETP990000001",
            "2026-12-16",
            "10:30:05-05:00",
            &issuer,
            &customer,
            &fev.xml,
            "<ApplicationResponse/>",
        )
        .unwrap();
        assert!(attached.contains("<AttachedDocument "));
        assert!(attached.contains("ApplicationResponse"));
        if let Ok(dir) = std::env::var("NEXA_DUMP_UBL_DIR") {
            let d = std::path::Path::new(&dir);
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("fev.xml"), &fev.xml).unwrap();
            std::fs::write(d.join("pos.xml"), &pos.xml).unwrap();
            std::fs::write(d.join("nc.xml"), &nc.xml).unwrap();
            std::fs::write(d.join("nd.xml"), &nd.xml).unwrap();
            std::fs::write(d.join("attached.xml"), &attached).unwrap();
        }
    }

    fn preview_line(name: &str, quantity: u32, unit_cents: u64, rate: u8) -> PreviewItem {
        PreviewItem {
            description: name.into(),
            quantity,
            unit_cents,
            rate,
            tax_code: "01".into(),
            discount_cents: 0,
        }
    }

    #[test]
    fn preview_mixed_rates_and_guards() {
        let mut b = crate::settings::BusinessInfo {
            name: "Nexa".into(),
            business_name: Some("Nexa & Co".into()),
            nit: Some("900123456".into()),
            dv: Some("8".into()),
            iva_responsible: Some(true),
        };
        let result = preview(
            &b,
            &Preview {
                lines: vec![
                    preview_line("A", 2, 10000, 19),
                    preview_line("B", 1, 1010, 5),
                ],
            },
        )
        .unwrap();
        assert_eq!(result["total"], "248.60");
        assert_eq!(result["signed"], false);
        assert_eq!(result["submitted"], false);
        let xml = result["xml"].as_str().unwrap();
        assert!(!xml.contains("NEXA-SOLO-BORRADOR"));
        assert_eq!(xml.matches("<cac:InvoiceLine>").count(), 2);
        assert!(xml.contains("Nexa &amp; Co"));
        assert!(roxmltree::Document::parse(xml).is_ok());

        // Validaciones de entrada y emisor
        assert!(preview(&b, &Preview { lines: vec![] }).is_err());
        assert!(preview(&b, &Preview { lines: vec![preview_line("A", 1, u64::MAX, 19)] }).is_err());
        assert!(preview(&b, &Preview { lines: vec![preview_line("A", 1, 100, 8)] }).is_err());
        b.nit = Some("800197268".into());
        assert!(preview(&b, &Preview { lines: vec![preview_line("A", 1, 10000, 19)] }).is_err());
    }

    #[test]
    fn preview_iva0_inc_discounts_and_non_iva_issuer() {
        let b = crate::settings::BusinessInfo {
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
                    PreviewItem {
                        description: "Agua exenta".into(),
                        quantity: 2,
                        unit_cents: 5000,
                        rate: 0,
                        tax_code: "01".into(),
                        discount_cents: 1000,
                    },
                    PreviewItem {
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
        assert_eq!(result["base"], "340.00");
        assert_eq!(result["iva"], "0.00");
        assert_eq!(result["total"], "360.00");
        let xml = result["xml"].as_str().unwrap();
        assert!(xml.contains("<cac:AllowanceCharge>"));
        assert!(xml.contains("<cbc:MultiplierFactorNumeric>10.00</cbc:MultiplierFactorNumeric>"));
        assert!(xml.contains("<cbc:Amount currencyID=\"COP\">10.00</cbc:Amount>"));
        assert!(xml.contains("<cbc:BaseAmount currencyID=\"COP\">100.00</cbc:BaseAmount>"));
        // Descuento de línea NO debe duplicarse en AllowanceTotalAmount del LegalMonetaryTotal
        assert!(!xml.contains("cbc:AllowanceTotalAmount"));
        assert!(xml.contains("<cbc:LineExtensionAmount currencyID=\"COP\">340.00</cbc:LineExtensionAmount>"));
        assert!(xml.contains("<cbc:TaxInclusiveAmount currencyID=\"COP\">360.00</cbc:TaxInclusiveAmount>"));
        assert!(xml.contains("<cbc:PayableAmount currencyID=\"COP\">360.00</cbc:PayableAmount>"));
        assert!(xml.contains("<cac:RegistrationAddress>"));
        assert!(!xml.contains("listName=\"48\""));
        assert!(xml.contains("<cbc:ID>04</cbc:ID>"));
        assert!(xml.contains("<cbc:Name>INC</cbc:Name>"));
        assert!(xml.contains("<cbc:ID>ZZ</cbc:ID>"));
        assert!(preview(&b, &Preview { lines: vec![preview_line("Papel", 1, 10000, 19)] }).is_err());
    }

    #[test]
    fn excluded_zz_items_omitted_from_tax_total_and_tax_exclusive() {
        let b = crate::settings::BusinessInfo {
            name: "Tienda".into(),
            business_name: Some("Tienda Demo SAS".into()),
            nit: Some("900123456".into()),
            dv: Some("8".into()),
            iva_responsible: Some(true),
        };
        let result = preview(
            &b,
            &Preview {
                lines: vec![
                    PreviewItem {
                        description: "Gravado 19%".into(),
                        quantity: 1,
                        unit_cents: 10000,
                        rate: 19,
                        tax_code: "01".into(),
                        discount_cents: 0,
                    },
                    PreviewItem {
                        description: "Excluido ZZ".into(),
                        quantity: 1,
                        unit_cents: 5000,
                        rate: 0,
                        tax_code: "ZZ".into(),
                        discount_cents: 0,
                    },
                ],
            },
        )
        .unwrap();
        let xml = result["xml"].as_str().unwrap();
        // LineExtensionAmount = 150.00 (100 + 50), pero TaxExclusiveAmount solo incluye la base gravable (100.00)
        assert!(xml.contains("<cbc:LineExtensionAmount currencyID=\"COP\">150.00</cbc:LineExtensionAmount>"));
        assert!(xml.contains("<cbc:TaxExclusiveAmount currencyID=\"COP\">100.00</cbc:TaxExclusiveAmount>"));
        assert!(xml.contains("<cbc:TaxInclusiveAmount currencyID=\"COP\">169.00</cbc:TaxInclusiveAmount>"));
        assert!(xml.contains("<cbc:PayableAmount currencyID=\"COP\">169.00</cbc:PayableAmount>"));
        // Solo la línea gravada y el resumen de IVA 01 deben tener TaxTotal (2 en total, ninguno con ZZ)
        assert_eq!(xml.matches("<cac:TaxTotal>").count(), 2);
    }
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::fiscal) struct Preview {
    lines: Vec<PreviewItem>,
}

fn default_preview_tax_code() -> String {
    "01".to_string()
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PreviewItem {
    description: String,
    quantity: u32,
    unit_cents: u64,
    rate: u8,
    #[serde(default = "default_preview_tax_code")]
    tax_code: String,
    #[serde(default)]
    discount_cents: u64,
}

/// Genera un borrador local UBL 2.1 (habilitación, sin firma ni envío a DIAN)
/// reutilizando el serializador oficial `build_invoice_xml`.
pub(in crate::fiscal) fn preview(
    issuer: &crate::settings::BusinessInfo,
    input: &Preview,
) -> Result<serde_json::Value, &'static str> {
    if !(1..=100).contains(&input.lines.len()) {
        return Err("Se requieren entre 1 y 100 productos");
    }
    let name = issuer.business_name.as_deref().unwrap_or("").trim();
    if name.is_empty() {
        return Err("Falta la razón social del emisor en Configuración > Negocio");
    }
    let nit = issuer.nit.as_deref().unwrap_or("").trim();
    if nit.is_empty() {
        return Err("Falta el NIT del emisor en Configuración > Negocio");
    }
    if !(5..=15).contains(&nit.len()) || !nit.bytes().all(|b| b.is_ascii_digit()) {
        return Err("El NIT del emisor debe tener entre 5 y 15 dígitos numéricos");
    }
    let iva_responsible = issuer
        .iva_responsible
        .ok_or("Define si el negocio es responsable de IVA en Configuración > Negocio")?;
    let expected_dv = crate::procurement::nit_dv(nit).to_string();
    if issuer.dv.as_deref() != Some(expected_dv.as_str()) {
        return Err("El dígito de verificación (DV) del NIT no coincide; revisa Configuración > Negocio");
    }

    let mut ubl_lines = Vec::with_capacity(input.lines.len());
    for (idx, item) in input.lines.iter().enumerate() {
        let desc = item.description.trim();
        let code = item.tax_code.trim();
        let valid_code = matches!(code, "01" | "02" | "04" | "22" | "ZZ");
        let valid_rate = match code {
            "01" => matches!(item.rate, 0 | 5 | 19),
            "04" => matches!(item.rate, 0 | 4 | 8 | 16),
            "ZZ" => item.rate == 0,
            _ => item.rate <= 100,
        };
        if desc.is_empty()
            || desc.chars().count() > 150
            || desc.chars().any(char::is_control)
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
        ubl_lines.push(UblLine {
            code: format!("ITEM-{}", idx + 1),
            description: desc.to_string(),
            quantity: item.quantity.to_string(),
            unit_code: "EA".into(),
            unit_price_cents: item.unit_cents,
            gross_cents: gross,
            discount_cents: item.discount_cents,
            tax_code: code.to_string(),
            tax_rate_pct: item.rate,
        });
    }

    let now = chrono::Utc::now().with_timezone(&chrono::FixedOffset::west_opt(5 * 3600).unwrap());
    let issue_date = now.format("%Y-%m-%d").to_string();
    let issue_time = now.format("%H:%M:%S-05:00").to_string();
    let ubl_issuer = UblIssuer {
        nit: nit.to_string(),
        dv: expected_dv,
        registration_name: name.to_string(),
        commercial_name: issuer.name.trim().to_string(),
        person_type_code: "1".into(),
        fiscal_responsibilities: if iva_responsible { "O-48" } else { "R-99-PN" }.into(),
        iva_responsible,
        municipality_code: "11001".into(),
        city_name: "Bogotá, D.C.".into(),
        department_code: "11".into(),
        department_name: "Bogotá".into(),
        address_line: "Sin dirección registrada".into(),
        email: "borrador@nexa.local".into(),
        commercial_registry: "0000000-00".into(),
        software_id: "00000000-0000-0000-0000-000000000000".into(),
        software_pin: "00000".into(),
    };
    let resolution = UblResolution {
        number: "18760000001".into(),
        prefix: "BORRADOR".into(),
        range_from: 1,
        range_to: 999_999,
        valid_from: issue_date.clone(),
        valid_until: issue_date.clone(),
        technical_key: Some("NEXA-SOLO-BORRADOR".into()),
    };
    let payment = UblPayment {
        payment_id: "1".into(),
        means_code: "10".into(),
        due_date: None,
    };

    let doc = build_invoice_xml(
        Environment::Test,
        "01",
        "BORRADOR1",
        &issue_date,
        &issue_time,
        &ubl_issuer,
        &UblCustomer::final_consumer(),
        &resolution,
        &payment,
        &ubl_lines,
    )?;

    Ok(serde_json::json!({
        "xml": doc.xml,
        "base": amount(doc.base_cents),
        "iva": amount(doc.iva_cents),
        "total": amount(doc.total_cents),
        "signed": false,
        "submitted": false,
    }))
}