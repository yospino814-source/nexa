//! Cálculo exacto SHA-384 de CUFE (FEV 01), CUDE (NC 91 / ND 92 / DEE POS 20 / NA 94),
//! CUDE de eventos RADIAN (sec. 11.5) y SoftwareSecurityCode (Anexo Técnico FEV 1.9 sec. 11 y 13).
//! Todos los importes se reciben en centavos enteros (`u64`) sin punto flotante.
use sha2::{Digest, Sha384};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Environment {
    Production,
    Test,
}

impl Environment {
    pub(crate) const fn code(self) -> &'static str {
        match self {
            Environment::Production => "1",
            Environment::Test => "2",
        }
    }

    pub(crate) const fn qr_base_url(self) -> &'static str {
        match self {
            Environment::Production => {
                "https://catalogo-vpfe.dian.gov.co/document/searchqr?documentkey="
            }
            Environment::Test => {
                "https://catalogo-vpfe-hab.dian.gov.co/document/searchqr?documentkey="
            }
        }
    }
}

pub(crate) struct Invoice<'a> {
    pub(crate) number: &'a str,
    pub(crate) date: &'a str,
    pub(crate) time: &'a str,
    pub(crate) base: u64,
    pub(crate) iva: u64,
    pub(crate) inc: u64,
    pub(crate) ica: u64,
    pub(crate) total: u64,
    pub(crate) issuer: &'a str,
    pub(crate) buyer: &'a str,
    pub(crate) environment: Environment,
}

pub(crate) fn amount(cents: u64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

fn sha384_hex(parts: &[&str]) -> String {
    let mut hash = Sha384::new();
    for p in parts {
        hash.update(p.as_bytes());
    }
    format!("{:x}", hash.finalize())
}

fn compute_document_key(i: &Invoice<'_>, secret: &str) -> Result<String, &'static str> {
    if [i.number, i.date, i.time, i.issuer, i.buyer, secret]
        .iter()
        .any(|v| v.is_empty() || v.trim() != *v)
    {
        return Err("Campo CUFE/CUDE vacío o con espacios externos");
    }
    let base_s = amount(i.base);
    let iva_s = amount(i.iva);
    let inc_s = amount(i.inc);
    let ica_s = amount(i.ica);
    let total_s = amount(i.total);
    Ok(sha384_hex(&[
        i.number,
        i.date,
        i.time,
        &base_s,
        "01",
        &iva_s,
        "04",
        &inc_s,
        "03",
        &ica_s,
        &total_s,
        i.issuer,
        i.buyer,
        secret,
        i.environment.code(),
    ]))
}

/// CUFE para Factura Electrónica de Venta (`01`): usa `ClTec` (clave técnica de la resolución).
pub(crate) fn cufe(i: &Invoice<'_>, technical_key: &str) -> Result<String, &'static str> {
    compute_document_key(i, technical_key)
}

/// CUDE para Nota Crédito (`91`), Nota Débito (`92`), DEE POS (`20`) y Nota de Ajuste POS (`94`):
/// usa `SoftwarePin` del software registrado en DIAN (Anexo Técnico FEV 1.9 sec. 11.1.4).
pub(crate) fn cude(i: &Invoice<'_>, software_pin: &str) -> Result<String, &'static str> {
    compute_document_key(i, software_pin)
}

/// CUDE para eventos electrónicos RADIAN / acuses (Anexo Técnico FEV 1.9 sec. 11.5):
/// `SHA384(ID + IssueDate + IssueTime + SenderNIT + ReceiverNIT + ResponseCode + DocID + DocType + Pin)`.
#[cfg_attr(not(test), allow(dead_code))] // Eventos RADIAN (usado hoy por tests).
#[allow(clippy::too_many_arguments)]
pub(crate) fn event_cude(
    event_id: &str,
    issue_date: &str,
    issue_time: &str,
    sender_nit: &str,
    receiver_nit: &str,
    response_code: &str,
    referenced_doc_id: &str,
    referenced_doc_type: &str,
    software_pin: &str,
) -> Result<String, &'static str> {
    let fields = [
        event_id,
        issue_date,
        issue_time,
        sender_nit,
        receiver_nit,
        response_code,
        referenced_doc_id,
        referenced_doc_type,
        software_pin,
    ];
    if fields.iter().any(|v| v.is_empty() || v.trim() != *v) {
        return Err("Campo CUDE de evento vacío o con espacios externos");
    }
    Ok(sha384_hex(&fields))
}

/// Código de seguridad del software DIAN (Anexo Técnico FEV 1.9 sec. 13.1.1):
/// `SHA384(SoftwareID + SoftwarePin + NumeroDocumento)`.
pub(crate) fn software_security_code(
    software_id: &str,
    software_pin: &str,
    document_number: &str,
) -> Result<String, &'static str> {
    let fields = [software_id, software_pin, document_number];
    if fields.iter().any(|v| v.is_empty() || v.trim() != *v) {
        return Err("Campo SoftwareSecurityCode vacío o con espacios externos");
    }
    Ok(sha384_hex(&fields))
}

// Valores públicos del anexo FEV 1.9, sección 11.2, página impresa 656.
#[test]
fn dian_reference() {
    let i = Invoice {
        number: "323200000129",
        date: "2019-01-16",
        time: "10:53:10-05:00",
        base: 150000000,
        iva: 28500000,
        inc: 0,
        ica: 0,
        total: 178500000,
        issuer: "700085371",
        buyer: "800199436",
        environment: Environment::Production,
    };
    assert_eq!(
        cufe(&i, "693ff6f2a553c3646a063436fd4dd9ded0311471").unwrap(),
        "8bb918b19ba22a694f1da11c643b5e9de39adf60311cf179179e9b33381030bcd4c3c3f156c506ed5908f9276f5bd9b4"
    );
}

// Datos del ejemplo 6.4 de dian-kit, no código del SDK. El ejemplo termina en 1.
#[test]
fn dian_kit_reference() {
    let mut i = Invoice {
        number: "SETT1",
        date: "2024-01-15",
        time: "10:30:00-05:00",
        base: 10000000,
        iva: 1900000,
        inc: 0,
        ica: 0,
        total: 11900000,
        issuer: "900123456",
        buyer: "1234567890",
        environment: Environment::Production,
    };
    let key = "fc8eac422eba16e22ffd8c6f94b3f9c6e202";
    let hash = cufe(&i, key).unwrap();
    assert_eq!(
        hash,
        "2ecf3f25a7da55c43ac461d85099d55dd120dbf022911fb2017a7ec768714bdbf10acbb2da3684c204ef682d328dcbd6"
    );
    i.environment = Environment::Test;
    assert_ne!(hash, cufe(&i, key).unwrap());
    assert!(cufe(&i, "").is_err());
}

#[test]
fn cude_event_and_software_security_code_vectors() {
    let i = Invoice {
        number: "NC1",
        date: "2026-12-16",
        time: "10:00:00-05:00",
        base: 100000,
        iva: 19000,
        inc: 0,
        ica: 0,
        total: 119000,
        issuer: "900123456",
        buyer: "222222222222",
        environment: Environment::Test,
    };
    let cude_hash = cude(&i, "12345").unwrap();
    assert_eq!(cude_hash.len(), 96);
    // Verificar determinismo exacto contra SHA-384 directo
    let expected_cude = sha384_hex(&[
        "NC12026-12-1610:00:00-05:001000.0001190.00040.00030.001190.00900123456222222222222123452",
    ]);
    assert_eq!(cude_hash, expected_cude);

    let ssc = software_security_code("soft-id-1", "12345", "SETP990000001").unwrap();
    assert_eq!(ssc.len(), 96);
    assert_eq!(ssc, sha384_hex(&["soft-id-112345SETP990000001"]));

    let ev = event_cude(
        "1",
        "2026-12-16",
        "10:05:00-05:00",
        "900123456",
        "800199436",
        "030",
        "SETP990000001",
        "01",
        "12345",
    )
    .unwrap();
    assert_eq!(ev.len(), 96);
    assert_eq!(
        ev,
        sha384_hex(&["12026-12-1610:05:00-05:00900123456800199436030SETP9900000010112345"])
    );
    assert!(software_security_code("", "12345", "SETP1").is_err());
    assert!(event_cude("1", "", "10:05:00-05:00", "900", "800", "030", "A", "01", "1").is_err());
}

#[test]
fn cents_are_exact() {
    assert_eq!(amount(0), "0.00");
    assert_eq!(amount(1), "0.01");
    assert_eq!(amount(1050), "10.50");
}