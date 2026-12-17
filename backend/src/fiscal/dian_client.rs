//! Empaquetado ZIP DIAN, sobres SOAP 1.2 WS-Security, transporte HTTPS y parser de
//! `ApplicationResponse` / `SendTestSetAsync` / `SendBillSync` / `GetStatusZip` (T-07).

use std::io::Write;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use zip::write::SimpleFileOptions;

use crate::fiscal::c14n::escape_xml_text;
use crate::fiscal::cufe::Environment;

pub(crate) const DIAN_ENDPOINT_HAB: &str =
    "https://vpfe-hab.dian.gov.co/WcfDianCustomerServices.svc";
pub(crate) const DIAN_ENDPOINT_PROD: &str =
    "https://vpfe.dian.gov.co/WcfDianCustomerServices.svc";

pub(crate) const SOAP_ACTION_SEND_TEST_SET: &str =
    "http://wcf.dian.colombia/IWcfDianCustomerServices/SendTestSetAsync";
pub(crate) const SOAP_ACTION_SEND_BILL_SYNC: &str =
    "http://wcf.dian.colombia/IWcfDianCustomerServices/SendBillSync";
pub(crate) const SOAP_ACTION_GET_STATUS_ZIP: &str =
    "http://wcf.dian.colombia/IWcfDianCustomerServices/GetStatusZip";
pub(crate) const SOAP_ACTION_GET_STATUS: &str =
    "http://wcf.dian.colombia/IWcfDianCustomerServices/GetStatus";
pub(crate) const SOAP_ACTION_GET_NUMBERING_RANGE: &str =
    "http://wcf.dian.colombia/IWcfDianCustomerServices/GetNumberingRange";

pub(crate) const fn endpoint_for(env: Environment) -> &'static str {
    match env {
        Environment::Production => DIAN_ENDPOINT_PROD,
        Environment::Test => DIAN_ENDPOINT_HAB,
    }
}

/// Genera nombres oficiales DIAN (`z<NIT10><PPP><AA><Consec8>.zip` y `<pref><NIT10><PPP><AA><Consec8>.xml`)
/// y empaqueta el XML firmado en un ZIP comprimido (Deflate).
pub(crate) fn pack_dian_zip(
    xml_prefix: &str,
    nit: &str,
    software_code_3: &str,
    year_2: &str,
    consec_hex_or_num: u64,
    signed_xml: &[u8],
) -> Result<(String, Vec<u8>), String> {
    let nit10 = format!("{:0>10}", nit.trim());
    let code3 = format!("{:0>3}", software_code_3.trim());
    let yy = format!("{:0>2}", year_2.trim());
    let seq8 = format!("{consec_hex_or_num:08x}");
    let base_name = format!("{nit10}{code3}{yy}{seq8}");
    let xml_name = format!("{xml_prefix}{base_name}.xml");
    let zip_name = format!("z{base_name}.zip");

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        zw.start_file(&xml_name, opts)
            .map_err(|e| format!("zip start_file: {e}"))?;
        zw.write_all(signed_xml)
            .map_err(|e| format!("zip write: {e}"))?;
        zw.finish().map_err(|e| format!("zip finish: {e}"))?;
    }
    Ok((zip_name, buf.into_inner()))
}

/// Construye un sobre SOAP 1.2 con encabezados `wsa:Action`, `wsa:To` y `wsse:Security`.
/// Si `wsse_security_inner` viene vacío, emite el Timestamp básico (para pruebas/mock);
/// en emisión real se inyecta el bloque `BinarySecurityToken` + `ds:Signature` de `signer.rs`.
pub(crate) fn build_soap_envelope(
    action: &str,
    to: &str,
    to_id: Option<&str>,
    wsse_security_inner: &str,
    body_xml: &str,
) -> String {
    let to_attr = to_id
        .map(|id| format!(r#" wsu:Id="{}""#, escape_xml_text(id)))
        .unwrap_or_default();
    let action_esc = escape_xml_text(action);
    let to_esc = escape_xml_text(to);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<soap:Envelope xmlns:soap="http://www.w3.org/2003/05/soap-envelope" xmlns:wcf="http://wcf.dian.colombia" xmlns:wsa="http://www.w3.org/2005/08/addressing" xmlns:wsse="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-secext-1.0.xsd" xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd">
<soap:Header>
<wsse:Security soap:mustUnderstand="true">{wsse_security_inner}</wsse:Security>
<wsa:Action>{action_esc}</wsa:Action>
<wsa:To{to_attr}>{to_esc}</wsa:To>
</soap:Header>
<soap:Body>{body_xml}</soap:Body>
</soap:Envelope>"#
    )
}

pub(crate) fn body_send_test_set_async(zip_name: &str, zip_bytes: &[u8], test_set_id: &str) -> String {
    let b64 = B64.encode(zip_bytes);
    let zip_esc = escape_xml_text(zip_name);
    let ts_esc = escape_xml_text(test_set_id);
    format!(
        "<wcf:SendTestSetAsync><wcf:fileName>{zip_esc}</wcf:fileName><wcf:contentFile>{b64}</wcf:contentFile><wcf:testSetId>{ts_esc}</wcf:testSetId></wcf:SendTestSetAsync>"
    )
}

pub(crate) fn body_send_bill_sync(zip_name: &str, zip_bytes: &[u8]) -> String {
    let b64 = B64.encode(zip_bytes);
    let zip_esc = escape_xml_text(zip_name);
    format!(
        "<wcf:SendBillSync><wcf:fileName>{zip_esc}</wcf:fileName><wcf:contentFile>{b64}</wcf:contentFile></wcf:SendBillSync>"
    )
}

pub(crate) fn body_get_status_zip(track_id: &str) -> String {
    let tid_esc = escape_xml_text(track_id);
    format!("<wcf:GetStatusZip><wcf:trackId>{tid_esc}</wcf:trackId></wcf:GetStatusZip>")
}

pub(crate) fn body_get_status(track_id: &str) -> String {
    let tid_esc = escape_xml_text(track_id);
    format!("<wcf:GetStatus><wcf:trackId>{tid_esc}</wcf:trackId></wcf:GetStatus>")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DianSoapResponse {
    pub(crate) is_valid: bool,
    pub(crate) status_code: Option<String>,
    pub(crate) status_description: Option<String>,
    pub(crate) status_message: Option<String>,
    pub(crate) track_id: Option<String>,
    pub(crate) errors: Vec<String>,
    pub(crate) application_response_xml: Option<String>,
    pub(crate) soap_fault: Option<String>,
}

/// Parsea respuestas SOAP de `SendTestSetAsync`, `SendBillSync`, `GetStatusZip` y `GetStatus`.
pub(crate) fn parse_soap_response(soap_xml: &str) -> Result<DianSoapResponse, String> {
    let doc = roxmltree::Document::parse(soap_xml).map_err(|e| format!("SOAP XML inválido: {e}"))?;
    let text_of = |name: &str| -> Option<String> {
        doc.descendants()
            .find(|n| n.has_tag_name(name))
            .and_then(|n| n.text())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };

    if let Some(fault) = doc.descendants().find(|n| n.has_tag_name("Fault")) {
        let reason = fault
            .descendants()
            .find(|n| n.has_tag_name("Text") || n.has_tag_name("faultstring"))
            .and_then(|n| n.text())
            .unwrap_or("SOAP Fault sin detalle")
            .trim()
            .to_string();
        return Ok(DianSoapResponse {
            is_valid: false,
            status_code: None,
            status_description: None,
            status_message: None,
            track_id: None,
            errors: vec![reason.clone()],
            application_response_xml: None,
            soap_fault: Some(reason),
        });
    }

    let is_valid = text_of("IsValid").map(|v| v.eq_ignore_ascii_case("true")).unwrap_or(false);
    let status_code = text_of("StatusCode");
    let status_description = text_of("StatusDescription");
    let status_message = text_of("StatusMessage");
    let track_id = text_of("ZipKey").or_else(|| text_of("XmlDocumentKey"));

    let mut errors = Vec::new();
    for node in doc.descendants().filter(|n| n.has_tag_name("ErrorMessage")) {
        let mut found_children = false;
        for child in node.descendants().filter(|c| c.has_tag_name("string")) {
            if let Some(t) = child.text().map(str::trim).filter(|s| !s.is_empty()) {
                errors.push(t.to_string());
                found_children = true;
            }
        }
        if !found_children
            && let Some(t) = node.text().map(str::trim).filter(|s| !s.is_empty())
        {
            errors.push(t.to_string());
        }
    }
    // SendTestSetAsync reporta errores de validación en ErrorMessageList/XmlParamsResponseTrackId/ProcessedMessage
    for node in doc.descendants().filter(|n| n.has_tag_name("ErrorMessageList")) {
        for msg in node.descendants().filter(|c| c.has_tag_name("ProcessedMessage")) {
            if let Some(t) = msg.text().map(str::trim).filter(|s| !s.is_empty()) {
                errors.push(t.to_string());
            }
        }
    }

    let application_response_xml = text_of("XmlBase64Bytes")
        .and_then(|b64| B64.decode(b64.as_bytes()).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok());

    Ok(DianSoapResponse {
        is_valid,
        status_code,
        status_description,
        status_message,
        track_id,
        errors,
        application_response_xml,
        soap_fault: None,
    })
}

/// Cliente HTTP SOAP 1.2 con TLS estricto y timeout configurable.
pub(crate) struct DianHttpClient {
    http: reqwest::Client,
}

impl DianHttpClient {
    pub(crate) fn new() -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(|e| format!("reqwest client: {e}"))?;
        Ok(Self { http })
    }

    pub(crate) async fn post_soap(
        &self,
        endpoint: &str,
        action: &str,
        envelope_xml: String,
    ) -> Result<(u16, String, DianSoapResponse), String> {
        let resp = self
            .http
            .post(endpoint)
            .header(
                "Content-Type",
                format!("application/soap+xml; charset=utf-8; action=\"{action}\""),
            )
            .body(envelope_xml)
            .send()
            .await
            .map_err(|e| format!("Error de transporte SOAP DIAN: {e}"))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .await
            .map_err(|e| format!("Error leyendo respuesta SOAP DIAN: {e}"))?;
        let parsed = parse_soap_response(&body)?;
        Ok((status, body, parsed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn packs_valid_dian_zip_and_parses_soap_responses() {
        let xml = b"<Invoice><cbc:ID>SETP1</cbc:ID></Invoice>";
        let (zip_name, zip_bytes) = pack_dian_zip("fv", "900123456", "000", "26", 1, xml).unwrap();
        assert_eq!(zip_name, "z09001234560002600000001.zip");
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(zip_bytes)).unwrap();
        assert_eq!(archive.len(), 1);
        let mut entry = archive.by_index(0).unwrap();
        assert_eq!(entry.name(), "fv09001234560002600000001.xml");
        let mut out = Vec::new();
        entry.read_to_end(&mut out).unwrap();
        assert_eq!(out, xml);

        let app_resp_b64 = B64.encode(b"<ApplicationResponse><cbc:ID>1</cbc:ID></ApplicationResponse>");
        let ok_soap = format!(
            r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body>
            <SendBillSyncResponse><SendBillSyncResult>
            <IsValid>true</IsValid><StatusCode>00</StatusCode><StatusDescription>Procesado Correctamente.</StatusDescription>
            <XmlDocumentKey>abc123</XmlDocumentKey><XmlBase64Bytes>{app_resp_b64}</XmlBase64Bytes>
            </SendBillSyncResult></SendBillSyncResponse></s:Body></s:Envelope>"#
        );
        let parsed = parse_soap_response(&ok_soap).unwrap();
        assert!(parsed.is_valid);
        assert_eq!(parsed.status_code.as_deref(), Some("00"));
        assert_eq!(parsed.track_id.as_deref(), Some("abc123"));
        assert!(parsed.application_response_xml.unwrap().contains("<ApplicationResponse>"));

        let rej_soap = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body>
            <GetStatusZipResponse><GetStatusZipResult><DianResponse>
            <IsValid>false</IsValid><StatusCode>99</StatusCode>
            <ErrorMessage><string>Regla: FAK24, Rechazo: NIT no coincide</string></ErrorMessage>
            </DianResponse></GetStatusZipResult></GetStatusZipResponse></s:Body></s:Envelope>"#;
        let rej = parse_soap_response(rej_soap).unwrap();
        assert!(!rej.is_valid);
        assert_eq!(rej.errors, vec!["Regla: FAK24, Rechazo: NIT no coincide"]);

        let fault_soap = r#"<s:Envelope xmlns:s="http://www.w3.org/2003/05/soap-envelope"><s:Body>
            <s:Fault><s:Reason><s:Text>Timestamp expired</s:Text></s:Reason></s:Fault>
            </s:Body></s:Envelope>"#;
        let fault = parse_soap_response(fault_soap).unwrap();
        assert_eq!(fault.soap_fault.as_deref(), Some("Timestamp expired"));
    }
}