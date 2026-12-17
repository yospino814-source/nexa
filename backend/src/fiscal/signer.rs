//! Firma digital XAdES-EPES (Política de Firma DIAN v2) y bóveda cifrada para secretos fiscales
//! (`.p12`/`.pfx`, passphrases y `software_pin`) usando únicamente crates ya bloqueados en `Cargo.lock`.

use base64::{Engine, engine::general_purpose::STANDARD as B64};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::fiscal::c14n::{
    C14nMode, c14n_document, c14n_element_by_id, c14n_element_by_tag, escape_xml_text,
};

const XMLDSIG_NS: &str = "http://www.w3.org/2000/09/xmldsig#";

struct TempDirGuard(std::path::PathBuf);
impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

type HmacSha256 = Hmac<Sha256>;

/// URL oficial de la Política de Firma DIAN v2 (Anexo Técnico FEV 1.9 sec. 14).
pub(crate) const DIAN_SIGNATURE_POLICY_URL: &str =
    "https://facturaelectronica.dian.gov.co/politicadefirma/v2/politicadefirmav2.pdf";
pub(crate) const DIAN_SIGNATURE_POLICY_DESC: &str =
    "Política de firma para facturas electrónicas de la República de Colombia.";
/// Digest SHA-256 en Base64 del documento oficial `politicadefirmav2.pdf`.
pub(crate) const DIAN_SIGNATURE_POLICY_SHA256_B64: &str =
    "dMoMvtcG5aIzgYo0tIsSQeVJBDnUnfSOfBpxXrmor0Y=";

/// Proveedor abstracto de firma RSA-SHA256 (permite enchufar PKCS#12, HSM o firmador local sin cambiar XAdES).
pub(crate) trait RsaSha256Signer {
    fn cert_der(&self) -> &[u8];
    fn issuer_dn(&self) -> &str;
    fn serial_decimal(&self) -> &str;
    fn sign_rsa_sha256(&self, data: &[u8]) -> Result<Vec<u8>, String>;
}

pub(crate) fn sha256_b64(data: &[u8]) -> String {
    B64.encode(Sha256::digest(data))
}

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

/// Construye el bloque `<ds:Signature>` conforme a XAdES-EPES (DIAN v2) con C14N 1.0 real
/// (heredando todos los namespaces del documento UBL raíz) y lo inserta en `<ext:ExtensionContent/>`.
pub(crate) fn sign_ubl_xades_epes(
    unsigned_xml: &str,
    signing_time_iso: &str,
    sig_id: &str,
    signer: &dyn RsaSha256Signer,
) -> Result<String, String> {
    let cert_der = signer.cert_der();
    let cert_digest_b64 = sha256_b64(cert_der);
    let cert_b64 = B64.encode(cert_der);

    // 1. Digest del documento sin firma bajo W3C C14N 1.0 (excluye <?xml ...?>, expande tags vacíos y ordena atributos/namespaces).
    let doc_c14n = c14n_document(unsigned_xml, true)?;
    let doc_digest_b64 = sha256_b64(doc_c14n.as_bytes());

    let key_info_id = format!("xmldsig-{sig_id}-keyinfo");
    let signed_props_id = format!("xmldsig-{sig_id}-signedprops");
    let sig_value_id = format!("xmldsig-{sig_id}-sigvalue");

    let issuer_escaped = escape_xml_text(signer.issuer_dn());
    let serial_escaped = escape_xml_text(signer.serial_decimal());
    let signing_time_escaped = escape_xml_text(signing_time_iso);

    let key_info_xml = format!(
        r#"<ds:KeyInfo Id="{key_info_id}"><ds:X509Data><ds:X509Certificate>{cert_b64}</ds:X509Certificate></ds:X509Data></ds:KeyInfo>"#
    );
    let signed_props_xml = format!(
        r#"<xades:SignedProperties Id="{signed_props_id}"><xades:SignedSignatureProperties><xades:SigningTime>{signing_time_escaped}</xades:SigningTime><xades:SigningCertificate><xades:Cert><xades:CertDigest><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{cert_digest_b64}</ds:DigestValue></xades:CertDigest><xades:IssuerSerial><ds:X509IssuerName>{issuer_escaped}</ds:X509IssuerName><ds:X509SerialNumber>{serial_escaped}</ds:X509SerialNumber></xades:IssuerSerial></xades:Cert></xades:SigningCertificate><xades:SignaturePolicyIdentifier><xades:SignaturePolicyId><xades:SigPolicyId><xades:Identifier>{policy_url}</xades:Identifier><xades:Description>{policy_desc}</xades:Description></xades:SigPolicyId><xades:SigPolicyHash><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{policy_hash}</ds:DigestValue></xades:SigPolicyHash></xades:SignaturePolicyId></xades:SignaturePolicyIdentifier><xades:SignerRole><xades:ClaimedRoles><xades:ClaimedRole>supplier</xades:ClaimedRole></xades:ClaimedRoles></xades:SignerRole></xades:SignedSignatureProperties></xades:SignedProperties>"#,
        policy_url = DIAN_SIGNATURE_POLICY_URL,
        policy_desc = DIAN_SIGNATURE_POLICY_DESC,
        policy_hash = DIAN_SIGNATURE_POLICY_SHA256_B64,
    );

    const PH_KEYINFO: &str = "__NEXA_KEYINFO_DIGEST__";
    const PH_SIGNEDPROPS: &str = "__NEXA_SIGNEDPROPS_DIGEST__";
    const PH_SIGVAL: &str = "__NEXA_SIG_VALUE__";

    let signed_info_tpl = format!(
        r##"<ds:SignedInfo><ds:CanonicalizationMethod Algorithm="http://www.w3.org/TR/2001/REC-xml-c14n-20010315"></ds:CanonicalizationMethod><ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"></ds:SignatureMethod><ds:Reference Id="xmldsig-{sig_id}-ref0" URI=""><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2000/09/xmldsig#enveloped-signature"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{doc_digest_b64}</ds:DigestValue></ds:Reference><ds:Reference URI="#{key_info_id}"><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{PH_KEYINFO}</ds:DigestValue></ds:Reference><ds:Reference Type="http://uri.etsi.org/01903#SignedProperties" URI="#{signed_props_id}"><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{PH_SIGNEDPROPS}</ds:DigestValue></ds:Reference></ds:SignedInfo>"##
    );

    // Inyectamos el borrador en el documento UBL para que C14N 1.0 inclusivo herede exactamente
    // todos los namespaces del nodo raíz (<Invoice>, <CreditNote>, <DebitNote>, etc.).
    let draft_sig = format!(
        r##"<ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#" Id="xmldsig-{sig_id}">{signed_info_tpl}<ds:SignatureValue Id="{sig_value_id}">{PH_SIGVAL}</ds:SignatureValue>{key_info_xml}<ds:Object><xades:QualifyingProperties xmlns:xades="http://uri.etsi.org/01903/v1.3.2#" Target="#xmldsig-{sig_id}">{signed_props_xml}</xades:QualifyingProperties></ds:Object></ds:Signature>"##
    );
    let draft_doc = inject_signature_into_ubl(unsigned_xml, &draft_sig)?;

    // 2. Digest de KeyInfo y SignedProperties bajo C14N 1.0 inclusivo dentro del documento real.
    let key_info_c14n = c14n_element_by_id(&draft_doc, &key_info_id, C14nMode::Inclusive)?;
    let key_info_digest_b64 = sha256_b64(key_info_c14n.as_bytes());
    let signed_props_c14n = c14n_element_by_id(&draft_doc, &signed_props_id, C14nMode::Inclusive)?;
    let signed_props_digest_b64 = sha256_b64(signed_props_c14n.as_bytes());

    let pre_sig_doc = draft_doc
        .replacen(PH_KEYINFO, &key_info_digest_b64, 1)
        .replacen(PH_SIGNEDPROPS, &signed_props_digest_b64, 1);

    // 3. Canonicalizar ds:SignedInfo bajo C14N 1.0 inclusivo dentro del documento real y firmar RSA-SHA256.
    let signed_info_c14n =
        c14n_element_by_tag(&pre_sig_doc, XMLDSIG_NS, "SignedInfo", C14nMode::Inclusive)?;
    let sig_bytes = signer.sign_rsa_sha256(signed_info_c14n.as_bytes())?;
    let sig_b64 = B64.encode(&sig_bytes);

    let final_xml = pre_sig_doc.replacen(PH_SIGVAL, &sig_b64, 1);
    roxmltree::Document::parse(&final_xml).map_err(|e| format!("XML firmado mal formado: {e}"))?;
    Ok(final_xml)
}

pub(crate) fn inject_signature_into_ubl(
    unsigned_xml: &str,
    signature_xml: &str,
) -> Result<String, String> {
    let placeholder = "<ext:ExtensionContent/>";
    if !unsigned_xml.contains(placeholder) {
        return Err("No se encontró contenedor <ext:ExtensionContent/> para insertar la firma XAdES".into());
    }
    let signed = unsigned_xml.replacen(
        placeholder,
        &format!("<ext:ExtensionContent>{signature_xml}</ext:ExtensionContent>"),
        1,
    );
    roxmltree::Document::parse(&signed).map_err(|e| format!("XML firmado mal formado: {e}"))?;
    Ok(signed)
}

/// Cifrado autenticado Encrypt-then-MAC (SHA-256 CTR + HMAC-SHA256) para bóveda de secretos
/// (`.p12`, passphrases y `software_pin`) usando llave maestra derivada de `FISCAL_VAULT_KEY`.
pub(crate) fn encrypt_vault_secret(master_key: &[u8], plaintext: &[u8]) -> Result<(Vec<u8>, Vec<u8>), String> {
    if master_key.len() < 16 {
        return Err("FISCAL_VAULT_KEY debe tener al menos 16 bytes".into());
    }
    let nonce = uuid::Uuid::new_v4().as_bytes().to_vec();
    let enc_key = Sha256::digest([master_key, b":enc"].concat());
    let mac_key = Sha256::digest([master_key, b":mac"].concat());

    let mut ciphertext = Vec::with_capacity(plaintext.len() + 32);
    for (block_idx, chunk) in plaintext.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(enc_key);
        h.update(&nonce);
        h.update((block_idx as u64).to_be_bytes());
        let mask = h.finalize();
        for (b, m) in chunk.iter().zip(mask.iter()) {
            ciphertext.push(b ^ m);
        }
    }
    let mut mac = HmacSha256::new_from_slice(&mac_key).map_err(|e| e.to_string())?;
    mac.update(&nonce);
    mac.update(&ciphertext);
    ciphertext.extend_from_slice(&mac.finalize().into_bytes());
    Ok((ciphertext, nonce))
}

pub(crate) fn decrypt_vault_secret(
    master_key: &[u8],
    ciphertext_with_mac: &[u8],
    nonce: &[u8],
) -> Result<Vec<u8>, String> {
    if master_key.len() < 16 || ciphertext_with_mac.len() < 32 || nonce.len() != 16 {
        return Err("Datos cifrados de bóveda inválidos".into());
    }
    let (ct, tag) = ciphertext_with_mac.split_at(ciphertext_with_mac.len() - 32);
    let enc_key = Sha256::digest([master_key, b":enc"].concat());
    let mac_key = Sha256::digest([master_key, b":mac"].concat());

    let mut mac = HmacSha256::new_from_slice(&mac_key).map_err(|e| e.to_string())?;
    mac.update(nonce);
    mac.update(ct);
    let expected = mac.finalize().into_bytes();
    if !bool::from(expected.as_slice().ct_eq(tag)) {
        return Err("Falló la verificación de integridad de la bóveda fiscal".into());
    }

    let mut plaintext = Vec::with_capacity(ct.len());
    for (block_idx, chunk) in ct.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(enc_key);
        h.update(nonce);
        h.update((block_idx as u64).to_be_bytes());
        let mask = h.finalize();
        for (b, m) in chunk.iter().zip(mask.iter()) {
            plaintext.push(b ^ m);
        }
    }
    Ok(plaintext)
}


/// Convierte un número serial hexadecimal (de `openssl x509 -serial`) a decimal sin overflow.
pub(crate) fn hex_serial_to_decimal(hex_str: &str) -> Result<String, String> {
    let clean = hex_str
        .trim()
        .trim_start_matches("serial=")
        .replace(':', "");
    if clean.is_empty() || !clean.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Serial X.509 hexadecimal inválido".into());
    }
    let mut digits: Vec<u8> = vec![0];
    for ch in clean.chars() {
        let val = ch.to_digit(16).ok_or("Dígito hex inválido")? as u32;
        let mut carry = val;
        for d in &mut digits {
            let cur = (*d as u32) * 16 + carry;
            *d = (cur % 10) as u8;
            carry = cur / 10;
        }
        while carry > 0 {
            digits.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    Ok(digits.into_iter().rev().map(|d| (b'0' + d) as char).collect())
}

pub(crate) fn find_openssl_bin() -> String {
    if let Ok(p) = std::env::var("OPENSSL_BIN")
        && !p.trim().is_empty()
    {
        return p;
    }
    if cfg!(windows) {
        let git_ossl = r"C:\Program Files\Git\usr\bin\openssl.exe";
        if std::path::Path::new(git_ossl).exists() {
            return git_ossl.to_string();
        }
    }
    "openssl".to_string()
}

/// Metadatos extraídos y validados de un certificado PKCS#12 (`.p12`/`.pfx`) ONAC.
#[derive(Debug, Clone)]
pub(crate) struct Pkcs12Metadata {
    pub(crate) subject_cn: String,
    pub(crate) issuer_dn: String,
    pub(crate) serial_decimal: String,
    pub(crate) thumbprint_sha256: String,
    pub(crate) valid_from: chrono::DateTime<chrono::Utc>,
    pub(crate) valid_until: chrono::DateTime<chrono::Utc>,
}

/// Adaptador criptográfico PKCS#12 basado en OpenSSL 3 (soporta `.p12` modernos AES-256 y
/// certificados ONAC colombianos con cifrado legado RC2/3DES mediante fallback `-legacy`).
pub(crate) struct OpensslPkcs12Signer {
    openssl_bin: String,
    cert_der: Vec<u8>,
    key_pem: Vec<u8>,
    pub(crate) metadata: Pkcs12Metadata,
}

impl Drop for OpensslPkcs12Signer {
    fn drop(&mut self) {
        for b in &mut self.key_pem {
            *b = 0;
        }
    }
}

fn parse_openssl_date(line: &str) -> Result<chrono::DateTime<chrono::Utc>, String> {
    let raw = line
        .split_once('=')
        .map(|(_, v)| v.trim())
        .unwrap_or(line.trim());
    // Formato OpenSSL: "Dec 16 15:00:00 2026 GMT" (puede tener doble espacio en días de 1 dígito)
    let normalized = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let naive = chrono::NaiveDateTime::parse_from_str(&normalized, "%b %e %H:%M:%S %Y GMT")
        .or_else(|_| chrono::NaiveDateTime::parse_from_str(&normalized, "%b %d %H:%M:%S %Y GMT"))
        .map_err(|e| format!("Fecha X.509 inválida ({raw}): {e}"))?;
    Ok(chrono::DateTime::<chrono::Utc>::from_naive_utc_and_offset(naive, chrono::Utc))
}

impl OpensslPkcs12Signer {
    pub(crate) fn from_pkcs12_bytes(p12_bytes: &[u8], passphrase: &str) -> Result<Self, String> {
        use std::process::Command;

        let openssl_bin = find_openssl_bin();
        let tmp_dir = std::env::temp_dir().join(format!("nexa-p12-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("tmp_dir: {e}"))?;
        let _tmp_guard = TempDirGuard(tmp_dir.clone());
        let p12_path = tmp_dir.join("cert.p12");
        let cert_pem_path = tmp_dir.join("cert.pem");
        let key_pem_path = tmp_dir.join("key.pem");
        std::fs::write(&p12_path, p12_bytes).map_err(|e| format!("write p12: {e}"))?;

        let pass_arg = format!("pass:{passphrase}");
        let run_p12 = |extra: &[&str], out_path: &std::path::Path, legacy: bool| -> Result<(), String> {
            let mut cmd = Command::new(&openssl_bin);
            cmd.arg("pkcs12");
            if legacy {
                cmd.arg("-legacy");
            }
            cmd.arg("-in")
                .arg(&p12_path)
                .arg("-passin")
                .arg(&pass_arg)
                .args(extra)
                .arg("-out")
                .arg(out_path);
            let out = cmd.output().map_err(|e| format!("openssl pkcs12: {e}"))?;
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        };

        // Intentar primero estándar; si falla (ej. ONAC RC2/3DES), reintentar con -legacy
        let use_legacy = match run_p12(&["-clcerts", "-nokeys"], &cert_pem_path, false) {
            Ok(()) => false,
            Err(_) => {
                run_p12(&["-clcerts", "-nokeys"], &cert_pem_path, true).map_err(|e| {
                    let _ = std::fs::remove_dir_all(&tmp_dir);
                    format!("No se pudo leer el certificado .p12 (revisa archivo y contraseña): {e}")
                })?;
                true
            }
        };
        if let Err(e) = run_p12(&["-nocerts", "-nodes"], &key_pem_path, use_legacy) {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err(format!("No se pudo extraer la llave privada del .p12: {e}"));
        }

        // Convertir certificado a DER
        let der_out = Command::new(&openssl_bin)
            .args(["x509", "-in"])
            .arg(&cert_pem_path)
            .args(["-outform", "DER"])
            .output()
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                format!("openssl x509 DER: {e}")
            })?;
        if !der_out.status.success() {
            let _ = std::fs::remove_dir_all(&tmp_dir);
            return Err("Error convirtiendo certificado X.509 a DER".into());
        }
        let cert_der = der_out.stdout;

        // Extraer metadatos (subject, issuer RFC2253, serial, startdate, enddate)
        let meta_out = Command::new(&openssl_bin)
            .args([
                "x509",
                "-in",
            ])
            .arg(&cert_pem_path)
            .args([
                "-noout",
                "-subject",
                "-issuer",
                "-serial",
                "-startdate",
                "-enddate",
                "-nameopt",
                "RFC2253",
            ])
            .output()
            .map_err(|e| {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                format!("openssl x509 meta: {e}")
            })?;
        let key_pem = std::fs::read(&key_pem_path).unwrap_or_default();
        // Borrar archivos temporales inmediatamente
        let _ = std::fs::remove_dir_all(&tmp_dir);

        if !meta_out.status.success() || key_pem.is_empty() {
            return Err("No se pudieron leer los metadatos del certificado X.509".into());
        }
        let meta_str = String::from_utf8_lossy(&meta_out.stdout);
        let mut subject_cn = String::new();
        let mut issuer_dn = String::new();
        let mut serial_hex = String::new();
        let mut start_line = String::new();
        let mut end_line = String::new();
        for line in meta_str.lines() {
            if let Some(v) = line.strip_prefix("subject=") {
                subject_cn = v.trim().to_string();
            } else if let Some(v) = line.strip_prefix("issuer=") {
                issuer_dn = v.trim().to_string();
            } else if line.starts_with("serial=") {
                serial_hex = line.trim().to_string();
            } else if line.starts_with("notBefore=") {
                start_line = line.trim().to_string();
            } else if line.starts_with("notAfter=") {
                end_line = line.trim().to_string();
            }
        }
        let valid_from = parse_openssl_date(&start_line)?;
        let valid_until = parse_openssl_date(&end_line)?;
        let serial_decimal = hex_serial_to_decimal(&serial_hex)?;
        let thumbprint_sha256 = sha256_hex(&cert_der);


        Ok(Self {
            openssl_bin,
            cert_der,
            key_pem,
            metadata: Pkcs12Metadata {
                subject_cn,
                issuer_dn,
                serial_decimal,
                thumbprint_sha256,
                valid_from,
                valid_until,
            },
        })
    }
}

impl RsaSha256Signer for OpensslPkcs12Signer {
    fn cert_der(&self) -> &[u8] {
        &self.cert_der
    }
    fn issuer_dn(&self) -> &str {
        &self.metadata.issuer_dn
    }
    fn serial_decimal(&self) -> &str {
        &self.metadata.serial_decimal
    }
    fn sign_rsa_sha256(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        use std::io::Write;
        use std::process::{Command, Stdio};

        let tmp_dir = std::env::temp_dir().join(format!("nexa-sign-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp_dir).map_err(|e| format!("tmp_dir: {e}"))?;
        let _tmp_guard = TempDirGuard(tmp_dir.clone());
        let key_path = tmp_dir.join("k.pem");
        std::fs::write(&key_path, &self.key_pem).map_err(|e| format!("write key: {e}"))?;

        let mut child = Command::new(&self.openssl_bin)
            .args(["dgst", "-sha256", "-sign"])
            .arg(&key_path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("openssl dgst: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(data).map_err(|e| format!("stdin write: {e}"))?;
        }
        let out = child.wait_with_output().map_err(|e| format!("openssl wait: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Error firmando RSA-SHA256: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    }
}

/// Construye el encabezado OASIS `WS-Security 1.0` firmado (BinarySecurityToken + Timestamp +
/// firma RSA-SHA256 sobre `#TS-...` y `#TO-...`) para los servicios SOAP 1.2 de la DIAN.
pub(crate) fn build_wsse_security_header(
    to_url: &str,
    created_iso: &str,
    expires_iso: &str,
    signer: &dyn RsaSha256Signer,
) -> Result<(String, String), String> {
    let uid = uuid::Uuid::new_v4().simple().to_string();
    let ts_id = format!("TS-{uid}");
    let to_id = format!("TO-{uid}");
    let bst_id = format!("X509-{uid}");
    let sig_id = format!("SIG-{uid}");
    let ki_id = format!("KI-{uid}");
    let str_id = format!("STR-{uid}");

    let cert_b64 = B64.encode(signer.cert_der());
    let to_url_escaped = escape_xml_text(to_url);
    let created_escaped = escape_xml_text(created_iso);
    let expires_escaped = escape_xml_text(expires_iso);

    let ts_xml = format!(
        r#"<wsu:Timestamp xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd" wsu:Id="{ts_id}"><wsu:Created>{created_escaped}</wsu:Created><wsu:Expires>{expires_escaped}</wsu:Expires></wsu:Timestamp>"#
    );
    let to_xml = format!(
        r#"<wsa:To xmlns:wsa="http://www.w3.org/2005/08/addressing" xmlns:wsu="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd" wsu:Id="{to_id}">{to_url_escaped}</wsa:To>"#
    );
    // Canonicalizar bajo W3C Exclusive C14N 1.0 (http://www.w3.org/2001/10/xml-exc-c14n#)
    let ts_c14n = c14n_element_by_id(&ts_xml, &ts_id, C14nMode::Exclusive)?;
    let to_c14n = c14n_element_by_id(&to_xml, &to_id, C14nMode::Exclusive)?;
    let ts_digest = sha256_b64(ts_c14n.as_bytes());
    let to_digest = sha256_b64(to_c14n.as_bytes());

    let signed_info = format!(
        r##"<ds:SignedInfo xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:CanonicalizationMethod Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"></ds:CanonicalizationMethod><ds:SignatureMethod Algorithm="http://www.w3.org/2001/04/xmldsig-more#rsa-sha256"></ds:SignatureMethod><ds:Reference URI="#{ts_id}"><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{ts_digest}</ds:DigestValue></ds:Reference><ds:Reference URI="#{to_id}"><ds:Transforms><ds:Transform Algorithm="http://www.w3.org/2001/10/xml-exc-c14n#"></ds:Transform></ds:Transforms><ds:DigestMethod Algorithm="http://www.w3.org/2001/04/xmlenc#sha256"></ds:DigestMethod><ds:DigestValue>{to_digest}</ds:DigestValue></ds:Reference></ds:SignedInfo>"##
    );
    let signed_info_c14n =
        c14n_element_by_tag(&signed_info, XMLDSIG_NS, "SignedInfo", C14nMode::Exclusive)?;
    let sig_val = B64.encode(signer.sign_rsa_sha256(signed_info_c14n.as_bytes())?);

    let wsse_inner = format!(
        r##"<wsse:BinarySecurityToken EncodingType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-soap-message-security-1.0#Base64Binary" ValueType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-x509-token-profile-1.0#X509v3" wsu:Id="{bst_id}">{cert_b64}</wsse:BinarySecurityToken>{ts_xml}<ds:Signature xmlns:ds="http://www.w3.org/2000/09/xmldsig#" Id="{sig_id}">{signed_info}<ds:SignatureValue>{sig_val}</ds:SignatureValue><ds:KeyInfo Id="{ki_id}"><wsse:SecurityTokenReference wsu:Id="{str_id}"><wsse:Reference URI="#{bst_id}" ValueType="http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-x509-token-profile-1.0#X509v3"/></wsse:SecurityTokenReference></ds:KeyInfo></ds:Signature>"##
    );
    Ok((wsse_inner, to_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummySigner;
    impl RsaSha256Signer for DummySigner {
        fn cert_der(&self) -> &[u8] { b"DUMMY-DER-CERT-BYTES" }
        fn issuer_dn(&self) -> &str { "CN=AC Prueba,O=ONAC Test,C=CO" }
        fn serial_decimal(&self) -> &str { "123456789" }
        fn sign_rsa_sha256(&self, data: &[u8]) -> Result<Vec<u8>, String> {
            Ok(Sha256::digest(data).to_vec())
        }
    }

    #[test]
    fn vault_roundtrip_and_tamper_detection() {
        let key = b"super-secret-master-key-32-bytes";
        let secret = b"p12-passphrase-secreta";
        let (mut ct, nonce) = encrypt_vault_secret(key, secret).unwrap();
        assert_ne!(&ct[..secret.len()], secret);
        assert_eq!(decrypt_vault_secret(key, &ct, &nonce).unwrap(), secret);
        ct[0] ^= 0xFF;
        assert!(decrypt_vault_secret(key, &ct, &nonce).is_err());
    }

    #[test]
    fn injects_well_formed_xades_epes_signature_into_ubl() {
        let unsigned = r#"<?xml version="1.0" encoding="UTF-8"?><Invoice xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions></Invoice>"#;
        let signed = sign_ubl_xades_epes(unsigned, "2026-12-16T10:30:00-05:00", "test-1", &DummySigner).unwrap();
        assert!(signed.contains("ds:Signature"));
        assert!(signed.contains(DIAN_SIGNATURE_POLICY_URL));
        assert!(signed.contains(DIAN_SIGNATURE_POLICY_SHA256_B64));
        roxmltree::Document::parse(&signed).unwrap();
    }

    #[test]
    fn openssl_pkcs12_signs_real_xades_and_wsse() {
        use std::process::Command;
        let openssl = find_openssl_bin();
        if Command::new(&openssl).arg("version").output().is_err() {
            return; // Entorno sin binario openssl
        }
        let tmp = std::env::temp_dir().join(format!("nexa-ossl-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&tmp).unwrap();
        let key = tmp.join("k.pem");
        let crt = tmp.join("c.pem");
        let p12 = tmp.join("test.p12");
        let st1 = Command::new(&openssl)
            .args([
                "req", "-x509", "-newkey", "rsa:2048", "-nodes",
                "-subj", "/CN=NEXA Piloto SAS/O=NEXA/C=CO",
                "-days", "30", "-keyout",
            ])
            .arg(&key)
            .arg("-out")
            .arg(&crt)
            .status()
            .unwrap();
        assert!(st1.success());
        let st2 = Command::new(&openssl)
            .args(["pkcs12", "-export", "-inkey"])
            .arg(&key)
            .arg("-in")
            .arg(&crt)
            .args(["-passout", "pass:secreto123", "-out"])
            .arg(&p12)
            .status()
            .unwrap();
        assert!(st2.success());

        let p12_bytes = std::fs::read(&p12).unwrap();
        let _ = std::fs::remove_dir_all(&tmp);

        let signer = OpensslPkcs12Signer::from_pkcs12_bytes(&p12_bytes, "secreto123").unwrap();
        assert!(signer.metadata.subject_cn.contains("NEXA Piloto SAS"));
        assert_eq!(signer.metadata.thumbprint_sha256.len(), 64);
        assert!(signer.metadata.valid_until > signer.metadata.valid_from);

        // Extraer llave pública del certificado para verificar firmas criptográficamente con OpenSSL.
        let verify_rsa = |canonical_bytes: &[u8], sig_b64: &str| {
            let vdir = std::env::temp_dir().join(format!("nexa-verify-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&vdir).unwrap();
            let _g = TempDirGuard(vdir.clone());
            let cert_der_p = vdir.join("c.der");
            let pub_p = vdir.join("pub.pem");
            let sig_p = vdir.join("sig.bin");
            let data_p = vdir.join("data.xml");
            std::fs::write(&cert_der_p, signer.cert_der()).unwrap();
            let pk = Command::new(&openssl)
                .args(["x509", "-inform", "DER", "-in"])
                .arg(&cert_der_p)
                .args(["-pubkey", "-noout", "-out"])
                .arg(&pub_p)
                .status()
                .unwrap();
            assert!(pk.success());
            let sig_raw = B64.decode(sig_b64.trim()).unwrap();
            std::fs::write(&sig_p, sig_raw).unwrap();
            std::fs::write(&data_p, canonical_bytes).unwrap();
            let ver = Command::new(&openssl)
                .args(["dgst", "-sha256", "-verify"])
                .arg(&pub_p)
                .arg("-signature")
                .arg(&sig_p)
                .arg(&data_p)
                .output()
                .unwrap();
            assert!(
                ver.status.success(),
                "Verificación RSA-SHA256 falló: {}",
                String::from_utf8_lossy(&ver.stderr)
            );
        };

        // 1. Verificar XAdES-EPES completo sobre un XML UBL real (con <?xml?>, &apos;, <ext:ExtensionContent/> y múltiples namespaces)
        let unsigned_ubl = r#"<?xml version="1.0" encoding="UTF-8"?>
<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2" xmlns:cac="urn:oasis:names:specification:ubl:schema:xsd:CommonAggregateComponents-2" xmlns:cbc="urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2" xmlns:ds="http://www.w3.org/2000/09/xmldsig#" xmlns:ext="urn:oasis:names:specification:ubl:schema:xsd:CommonExtensionComponents-2" xmlns:sts="dian:gov:co:facturaelectronica:Structures-2-1" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance"><ext:UBLExtensions><ext:UBLExtension><ext:ExtensionContent/></ext:UBLExtension></ext:UBLExtensions><cbc:ID>SETP990000001</cbc:ID><cbc:Note>L&apos;Oreal &amp; Co</cbc:Note></Invoice>"#;
        let signed_ubl =
            sign_ubl_xades_epes(unsigned_ubl, "2026-12-16T10:30:00-05:00", "verif1", &signer)
                .unwrap();
        let parsed_ubl = roxmltree::Document::parse(&signed_ubl).unwrap();
        let digests: Vec<String> = parsed_ubl
            .descendants()
            .filter(|n| {
                n.has_tag_name("Reference")
                    && n.tag_name().namespace() == Some(XMLDSIG_NS)
            })
            .map(|r| {
                r.descendants()
                    .find(|c| c.has_tag_name("DigestValue"))
                    .and_then(|c| c.text())
                    .unwrap()
                    .to_string()
            })
            .collect();
        assert_eq!(digests.len(), 3);
        // Verificar los 3 digests sobre el XML FINAL firmado (C14N 1.0 inclusivo con namespaces heredados)
        assert_eq!(
            sha256_b64(c14n_document(&signed_ubl, true).unwrap().as_bytes()),
            digests[0],
            "Digest ref0 (documento sin firma) debe coincidir bajo C14N 1.0"
        );
        assert_eq!(
            sha256_b64(
                c14n_element_by_id(&signed_ubl, "xmldsig-verif1-keyinfo", C14nMode::Inclusive)
                    .unwrap()
                    .as_bytes()
            ),
            digests[1],
            "Digest KeyInfo debe coincidir bajo C14N 1.0 inclusivo"
        );
        assert_eq!(
            sha256_b64(
                c14n_element_by_id(&signed_ubl, "xmldsig-verif1-signedprops", C14nMode::Inclusive)
                    .unwrap()
                    .as_bytes()
            ),
            digests[2],
            "Digest SignedProperties debe coincidir bajo C14N 1.0 inclusivo"
        );
        // Verificar firma RSA-SHA256 sobre ds:SignedInfo canónico del XML final
        let ubl_sig_val = parsed_ubl
            .descendants()
            .find(|n| n.has_tag_name("SignatureValue"))
            .and_then(|n| n.text())
            .unwrap();
        let ubl_si_c14n =
            c14n_element_by_tag(&signed_ubl, XMLDSIG_NS, "SignedInfo", C14nMode::Inclusive)
                .unwrap();
        verify_rsa(ubl_si_c14n.as_bytes(), ubl_sig_val);

        // Alterar 1 byte del documento debe invalidar el digest ref0
        let tampered = signed_ubl.replace("SETP990000001", "SETP990000002");
        assert_ne!(
            sha256_b64(c14n_document(&tampered, true).unwrap().as_bytes()),
            digests[0]
        );

        // 2. Verificar WS-Security sobre el sobre SOAP 1.2 FINAL (W3C Exclusive C14N 1.0)
        let (wsse, to_id) = build_wsse_security_header(
            "https://vpfe-hab.dian.gov.co/WcfDianCustomerServices.svc",
            "2026-12-16T15:00:00Z",
            "2026-12-16T15:05:00Z",
            &signer,
        )
        .unwrap();
        let soap_env = crate::fiscal::dian_client::build_soap_envelope(
            crate::fiscal::dian_client::SOAP_ACTION_SEND_BILL_SYNC,
            "https://vpfe-hab.dian.gov.co/WcfDianCustomerServices.svc",
            Some(&to_id),
            &wsse,
            "<wcf:GetStatus><wcf:trackId>abc</wcf:trackId></wcf:GetStatus>",
        );
        let parsed_soap = roxmltree::Document::parse(&soap_env).unwrap();
        let soap_refs: Vec<(String, String)> = parsed_soap
            .descendants()
            .filter(|n| n.has_tag_name("Reference") && n.tag_name().namespace() == Some(XMLDSIG_NS))
            .map(|r| {
                let uri = r.attribute("URI").unwrap().trim_start_matches('#').to_string();
                let dv = r
                    .descendants()
                    .find(|c| c.has_tag_name("DigestValue"))
                    .and_then(|c| c.text())
                    .unwrap()
                    .to_string();
                (uri, dv)
            })
            .collect();
        assert_eq!(soap_refs.len(), 2);
        for (target_id, expected_digest) in &soap_refs {
            let elem_c14n =
                c14n_element_by_id(&soap_env, target_id, C14nMode::Exclusive).unwrap();
            assert_eq!(
                sha256_b64(elem_c14n.as_bytes()),
                *expected_digest,
                "Digest Exc-C14N de #{target_id} en el sobre SOAP final debe coincidir"
            );
        }
        let soap_sig_val = parsed_soap
            .descendants()
            .find(|n| n.has_tag_name("SignatureValue"))
            .and_then(|n| n.text())
            .unwrap();
        let soap_si_c14n =
            c14n_element_by_tag(&soap_env, XMLDSIG_NS, "SignedInfo", C14nMode::Exclusive).unwrap();
        verify_rsa(soap_si_c14n.as_bytes(), soap_sig_val);
    }
}