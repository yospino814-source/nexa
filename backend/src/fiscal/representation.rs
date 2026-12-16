//! Representación gráfica fiscal (tirilla térmica 80mm / factura imprimible con QR DIAN)
//! y almacenamiento local/VPS con integridad SHA-256 para conservación documental (T-09, T-19).

use std::path::{Path, PathBuf};

use qrcode::{QrCode, render::svg};
use uuid::Uuid;

use crate::fiscal::signer::sha256_hex;
use crate::fiscal::ubl::NEXA_SOFTWARE_MANUFACTURER;

#[derive(Clone, Debug)]
pub(crate) struct GraphicDocument<'a> {
    pub(crate) title: &'a str,
    pub(crate) number: &'a str,
    pub(crate) issue_date: &'a str,
    pub(crate) issue_time: &'a str,
    pub(crate) issuer_name: &'a str,
    pub(crate) issuer_nit: &'a str,
    pub(crate) issuer_address: &'a str,
    pub(crate) resolution_legend: Option<&'a str>,
    pub(crate) customer_name: &'a str,
    pub(crate) customer_id: &'a str,
    pub(crate) cufe_or_cude_label: &'a str,
    pub(crate) cufe_or_cude: &'a str,
    pub(crate) qr_url: &'a str,
    pub(crate) subtotal: &'a str,
    pub(crate) tax_total: &'a str,
    pub(crate) total: &'a str,
}

fn esc_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Genera SVG del QR oficial DIAN.
pub(crate) fn render_qr_svg(qr_url: &str) -> Result<String, String> {
    let code = QrCode::new(qr_url.as_bytes()).map_err(|e| format!("QR inválido: {e}"))?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(160, 160)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

/// Genera representación gráfica HTML lista para impresión térmica 80mm o PDF (Art. 11/19/20/35).
pub(crate) fn render_graphic_html(doc: &GraphicDocument<'_>) -> Result<String, String> {
    let qr_svg = render_qr_svg(doc.qr_url)?;
    let res_html = doc
        .resolution_legend
        .map(|r| format!("<p class=\"meta\">{}</p>", esc_html(r)))
        .unwrap_or_default();
    Ok(format!(
        r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>{title} {num}</title>
<style>body{{font-family:monospace;max-width:320px;margin:0 auto;padding:12px;color:#111}}h1{{font-size:14px;margin:0 0 6px}}.meta{{font-size:11px;margin:2px 0;word-break:break-all}}.tot{{border-top:1px dashed #333;margin-top:8px;padding-top:6px;font-size:12px}}.qr{{text-align:center;margin:10px 0}}</style></head>
<body>
<h1>{issuer}</h1>
<p class="meta">NIT: {nit} · {addr}</p>
<p class="meta"><strong>{title} {num}</strong></p>
<p class="meta">Fecha: {date} {time}</p>
{res_html}
<p class="meta">Adquirente: {cust} ({cust_id})</p>
<div class="tot">
<div>Subtotal: COP $ {sub}</div>
<div>Impuestos: COP $ {tax}</div>
<div><strong>Total: COP $ {tot}</strong></div>
</div>
<div class="qr">{qr_svg}</div>
<p class="meta"><strong>{key_lbl}:</strong> {key_val}</p>
<p class="meta">Software fabricado por {mfg} (Art. 11 num. 18 Res. 000165/2023)</p>
</body></html>"#,
        title = esc_html(doc.title),
        num = esc_html(doc.number),
        issuer = esc_html(doc.issuer_name),
        nit = esc_html(doc.issuer_nit),
        addr = esc_html(doc.issuer_address),
        date = esc_html(doc.issue_date),
        time = esc_html(doc.issue_time),
        cust = esc_html(doc.customer_name),
        cust_id = esc_html(doc.customer_id),
        sub = esc_html(doc.subtotal),
        tax = esc_html(doc.tax_total),
        tot = esc_html(doc.total),
        key_lbl = esc_html(doc.cufe_or_cude_label),
        key_val = esc_html(doc.cufe_or_cude),
        mfg = NEXA_SOFTWARE_MANUFACTURER,
    ))
}

#[derive(Debug, Clone)]
pub(crate) struct StoredArtifact {
    pub(crate) relative_key: String,
    pub(crate) sha256: String,
    pub(crate) byte_size: i64,
}

/// Guarda un artefacto fiscal en almacenamiento local/VPS segregado por `tenant_id` y `document_id`,
/// devolviendo su clave relativa y huella SHA-256 para `public.fiscal_artifacts`.
pub(crate) fn save_artifact_local(
    base_dir: &Path,
    tenant_id: Uuid,
    document_id: Uuid,
    kind: &str,
    ext: &str,
    bytes: &[u8],
) -> Result<StoredArtifact, String> {
    if !kind.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || !ext.chars().all(|c| c.is_ascii_alphanumeric())
    {
        return Err("Tipo o extensión de artefacto fiscal inválido".into());
    }
    let rel = format!("{tenant_id}/{document_id}/{kind}.{ext}");
    let full: PathBuf = base_dir.join(&rel);
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create_dir_all: {e}"))?;
    }
    std::fs::write(&full, bytes).map_err(|e| format!("write artifact: {e}"))?;
    Ok(StoredArtifact {
        relative_key: rel,
        sha256: sha256_hex(bytes),
        byte_size: bytes.len() as i64,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_graphic_html_with_qr_and_saves_local_artifact() {
        let html = render_graphic_html(&GraphicDocument {
            title: "Documento Equivalente POS",
            number: "POS-1",
            issue_date: "2026-12-16",
            issue_time: "10:30:00-05:00",
            issuer_name: "NEXA Comercial SAS",
            issuer_nit: "900123456-8",
            issuer_address: "Cra 7 # 71-21",
            resolution_legend: Some("Res. DIAN 18760000001 del 1 al 5000"),
            customer_name: "Consumidor Final",
            customer_id: "222222222222",
            cufe_or_cude_label: "CUDE",
            cufe_or_cude: "a".repeat(96).as_str(),
            qr_url: "https://catalogo-vpfe-hab.dian.gov.co/document/searchqr?documentkey=abc",
            subtotal: "10000.00",
            tax_total: "1900.00",
            total: "11900.00",
        })
        .unwrap();
        assert!(html.contains("<svg"));
        assert!(html.contains("NEXA POS"));

        let tmp = std::env::temp_dir().join(format!("nexa-art-{}", Uuid::new_v4()));
        let stored = save_artifact_local(&tmp, Uuid::new_v4(), Uuid::new_v4(), "SIGNED_XML", "xml", b"<Invoice/>").unwrap();
        assert_eq!(stored.byte_size, 10);
        assert_eq!(stored.sha256.len(), 64);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}