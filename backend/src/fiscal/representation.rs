//! Representación gráfica fiscal (HTML imprimible/tirilla 80mm y PDF 1.4 vectorial con QR DIAN)
//! y almacenamiento local/VPS con integridad SHA-256 para conservación documental (T-09, T-19).

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use qrcode::{Color, QrCode, render::svg};
use uuid::Uuid;

use crate::fiscal::signer::sha256_hex;
use crate::fiscal::ubl::NEXA_SOFTWARE_MANUFACTURER;

#[derive(Clone, Debug)]
pub(crate) struct GraphicLine {
    pub(crate) code: String,
    pub(crate) description: String,
    pub(crate) quantity: String,
    pub(crate) unit_price: String,
    pub(crate) discount: String,
    pub(crate) tax_label: String,
    pub(crate) line_total: String,
}

#[derive(Clone, Debug)]
pub(crate) struct GraphicTaxBreakdown {
    pub(crate) label: String,
    pub(crate) base: String,
    pub(crate) amount: String,
}

#[derive(Clone, Debug)]
pub(crate) struct GraphicDocument<'a> {
    pub(crate) title: &'a str,
    pub(crate) number: &'a str,
    pub(crate) issue_date: &'a str,
    pub(crate) issue_time: &'a str,
    pub(crate) issuer_name: &'a str,
    pub(crate) issuer_nit: &'a str,
    pub(crate) issuer_address: &'a str,
    pub(crate) issuer_responsibilities: &'a str,
    pub(crate) issuer_email: &'a str,
    pub(crate) resolution_legend: Option<&'a str>,
    pub(crate) customer_name: &'a str,
    pub(crate) customer_id: &'a str,
    pub(crate) customer_email: Option<&'a str>,
    pub(crate) payment_label: &'a str,
    pub(crate) cufe_or_cude_label: &'a str,
    pub(crate) cufe_or_cude: &'a str,
    pub(crate) qr_url: &'a str,
    pub(crate) lines: &'a [GraphicLine],
    pub(crate) taxes: &'a [GraphicTaxBreakdown],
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

/// Genera representación gráfica HTML completa (Art. 11/19/20/35 Res. 000165/2023)
/// legible en navegador, impresión carta/A4 y tirilla térmica 80mm.
pub(crate) fn render_graphic_html(doc: &GraphicDocument<'_>) -> Result<String, String> {
    let qr_svg = render_qr_svg(doc.qr_url)?;
    let res_html = doc
        .resolution_legend
        .map(|r| format!("<p class=\"meta\">{}</p>", esc_html(r)))
        .unwrap_or_default();
    let cust_email_html = doc
        .customer_email
        .filter(|e| !e.trim().is_empty())
        .map(|e| format!("<p class=\"meta\">Correo adquirente: {}</p>", esc_html(e)))
        .unwrap_or_default();

    let mut lines_html = String::new();
    for line in doc.lines {
        let _ = write!(
            lines_html,
            "<tr><td><div class=\"desc\">{}</div><div class=\"sku\">{}</div></td>\
             <td class=\"num\">{}</td><td class=\"num\">$ {}</td><td class=\"num\">$ {}</td>\
             <td class=\"num\">{}</td><td class=\"num\"><strong>$ {}</strong></td></tr>",
            esc_html(&line.description),
            esc_html(&line.code),
            esc_html(&line.quantity),
            esc_html(&line.unit_price),
            esc_html(&line.discount),
            esc_html(&line.tax_label),
            esc_html(&line.line_total),
        );
    }

    let taxes_html = if doc.taxes.is_empty() {
        String::new()
    } else {
        let mut rows = String::new();
        for t in doc.taxes {
            let _ = write!(
                rows,
                "<tr><td>{}</td><td class=\"num\">$ {}</td><td class=\"num\">$ {}</td></tr>",
                esc_html(&t.label),
                esc_html(&t.base),
                esc_html(&t.amount),
            );
        }
        format!(
            "<table><thead><tr><th>Impuesto</th><th class=\"num\">Base gravable</th>\
             <th class=\"num\">Valor</th></tr></thead><tbody>{rows}</tbody></table>"
        )
    };

    Ok(format!(
        r#"<!doctype html><html lang="es"><head><meta charset="utf-8"><title>{title} {num}</title>
<style>
body{{font-family:system-ui,-apple-system,Segoe UI,Roboto,sans-serif;max-width:740px;margin:0 auto;padding:18px;color:#111;font-size:12px}}
h1{{font-size:17px;margin:0 0 4px}}
.box{{border:1px solid #d4d4d8;border-radius:6px;padding:10px 12px;margin:8px 0}}
.meta{{font-size:11.5px;margin:2px 0;word-break:break-word}}
table{{width:100%;border-collapse:collapse;margin:10px 0;font-size:11.5px}}
th,td{{border-bottom:1px solid #e4e4e7;padding:5px 4px;text-align:left;vertical-align:top}}
th{{background:#f4f4f5;font-weight:600}}
.num{{text-align:right;white-space:nowrap}}
.sku{{font-size:10px;color:#52525b}}
.tot{{border-top:2px solid #18181b;margin-top:8px;padding-top:8px;text-align:right;font-size:12.5px}}
.tot div{{margin:2px 0}}
.foot{{display:flex;gap:14px;align-items:center;border-top:1px dashed #a1a1aa;margin-top:12px;padding-top:10px}}
.qr svg{{width:130px;height:130px}}
.cufe{{font-family:monospace;font-size:10px;word-break:break-all}}
@media print{{body{{max-width:100%;padding:6px}}}}
</style></head>
<body>
<div class="box">
  <h1>{issuer}</h1>
  <p class="meta"><strong>NIT:</strong> {nit} · <strong>Resp. fiscales:</strong> {resp}</p>
  <p class="meta">{addr} · {issuer_email}</p>
</div>
<div class="box">
  <p class="meta"><strong>{title} {num}</strong> · Fecha: {date} {time}</p>
  {res_html}
  <p class="meta"><strong>Adquirente:</strong> {cust} ({cust_id})</p>
  {cust_email_html}
  <p class="meta"><strong>Forma de pago:</strong> {pay}</p>
</div>
<table>
  <thead><tr><th>Descripción / Código</th><th class="num">Cant.</th><th class="num">V. unit.</th><th class="num">Desc.</th><th class="num">Imp.</th><th class="num">Total</th></tr></thead>
  <tbody>{lines_html}</tbody>
</table>
{taxes_html}
<div class="tot">
  <div>Subtotal base: COP $ {sub}</div>
  <div>Total impuestos: COP $ {tax}</div>
  <div><strong>Total documento: COP $ {tot}</strong></div>
</div>
<div class="foot">
  <div class="qr">{qr_svg}</div>
  <div>
    <p class="meta"><strong>{key_lbl}:</strong></p>
    <p class="cufe">{key_val}</p>
    <p class="meta">Software fabricado por {mfg} (Art. 11 num. 18 Res. 000165/2023)</p>
  </div>
</div>
</body></html>"#,
        title = esc_html(doc.title),
        num = esc_html(doc.number),
        issuer = esc_html(doc.issuer_name),
        nit = esc_html(doc.issuer_nit),
        resp = esc_html(doc.issuer_responsibilities),
        addr = esc_html(doc.issuer_address),
        issuer_email = esc_html(doc.issuer_email),
        date = esc_html(doc.issue_date),
        time = esc_html(doc.issue_time),
        cust = esc_html(doc.customer_name),
        cust_id = esc_html(doc.customer_id),
        pay = esc_html(doc.payment_label),
        sub = esc_html(doc.subtotal),
        tax = esc_html(doc.tax_total),
        tot = esc_html(doc.total),
        key_lbl = esc_html(doc.cufe_or_cude_label),
        key_val = esc_html(doc.cufe_or_cude),
        mfg = NEXA_SOFTWARE_MANUFACTURER,
    ))
}

fn encode_pdf_winansi(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len() + 4);
    for ch in s.chars() {
        let b = match ch {
            '\n' | '\r' | '\t' => b' ',
            '(' => {
                out.extend_from_slice(b"\\(");
                continue;
            }
            ')' => {
                out.extend_from_slice(b"\\)");
                continue;
            }
            '\\' => {
                out.extend_from_slice(b"\\\\");
                continue;
            }
            c if (0x20..=0x7E).contains(&(c as u32)) => c as u8,
            '€' => 0x80,
            '‘' => 0x91,
            '’' => 0x92,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '–' => 0x96,
            '—' => 0x97,
            c if (0xA0..=0xFF).contains(&(c as u32)) => c as u8,
            _ => b'?',
        };
        out.push(b);
    }
    out
}

fn pdf_literal(s: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len() + 4);
    v.push(b'(');
    v.extend_from_slice(&encode_pdf_winansi(s));
    v.push(b')');
    v
}

fn approx_text_width(s: &str, size: f32) -> f32 {
    let mut units = 0.0_f32;
    for ch in s.chars() {
        units += match ch {
            ' ' | '.' | ',' | ':' | ';' | '!' | 'i' | 'l' | 'I' | '|' | '\'' => 0.28,
            '0'..='9' | '$' | '-' | '/' => 0.56,
            'm' | 'w' | 'M' | 'W' => 0.80,
            c if c.is_uppercase() => 0.66,
            _ => 0.52,
        };
    }
    units * size
}

fn wrap_chars(s: &str, max_chars: usize) -> Vec<String> {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return vec![String::new()];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in trimmed.split_whitespace() {
        let wlen = word.chars().count();
        let clen = current.chars().count();
        if current.is_empty() {
            if wlen <= max_chars {
                current.push_str(word);
            } else {
                for chunk in word.chars().collect::<Vec<_>>().chunks(max_chars) {
                    lines.push(chunk.iter().collect());
                }
            }
        } else if clen + 1 + wlen <= max_chars {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(std::mem::take(&mut current));
            if wlen <= max_chars {
                current.push_str(word);
            } else {
                for chunk in word.chars().collect::<Vec<_>>().chunks(max_chars) {
                    lines.push(chunk.iter().collect());
                }
            }
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

struct PdfCanvas {
    pages: Vec<Vec<u8>>,
    cur: Vec<u8>,
    y: f32,
}

impl PdfCanvas {
    fn new() -> Self {
        Self {
            pages: Vec::new(),
            cur: Vec::new(),
            y: 752.0,
        }
    }

    fn new_page(&mut self) {
        if !self.cur.is_empty() {
            self.pages.push(std::mem::take(&mut self.cur));
        }
        self.y = 752.0;
    }

    fn ensure_space(&mut self, needed: f32) {
        if self.y - needed < 65.0 {
            self.new_page();
        }
    }

    fn draw_text(&mut self, font: &str, size: f32, x: f32, y: f32, text: &str) {
        let _ = write!(self.cur, "BT {font} {size:.1} Tf {x:.2} {y:.2} Td ");
        self.cur.extend_from_slice(&pdf_literal(text));
        self.cur.extend_from_slice(b" Tj ET\n");
    }

    fn draw_right(&mut self, font: &str, size: f32, right_x: f32, y: f32, text: &str) {
        let w = approx_text_width(text, size);
        let x = (right_x - w).max(40.0);
        self.draw_text(font, size, x, y, text);
    }

    fn draw_hline(&mut self, x1: f32, x2: f32, y: f32, gray: f32) {
        let _ = writeln!(
            self.cur,
            "q {gray:.2} G 0.6 w {x1:.2} {y:.2} m {x2:.2} {y:.2} l S Q"
        );
    }

    fn draw_rect_fill(&mut self, x: f32, y: f32, w: f32, h: f32, gray: f32) {
        let _ = writeln!(
            self.cur,
            "q {gray:.2} g {x:.2} {y:.2} {w:.2} {h:.2} re f Q"
        );
    }

    fn draw_table_header(&mut self) {
        self.draw_rect_fill(40.0, self.y - 4.0, 532.0, 16.0, 0.94);
        self.draw_text("/F2", 8.5, 44.0, self.y, "Descripción");
        self.draw_right("/F2", 8.5, 295.0, self.y, "Cant.");
        self.draw_right("/F2", 8.5, 368.0, self.y, "V. unit.");
        self.draw_right("/F2", 8.5, 430.0, self.y, "Desc.");
        self.draw_right("/F2", 8.5, 492.0, self.y, "Imp.");
        self.draw_right("/F2", 8.5, 568.0, self.y, "Total");
        self.y -= 18.0;
    }

    fn finish(mut self) -> Vec<u8> {
        if !self.cur.is_empty() || self.pages.is_empty() {
            self.pages.push(self.cur);
        }
        let page_count = self.pages.len();
        let first_page_obj = 6;
        let mut objs: Vec<Vec<u8>> = Vec::with_capacity(5 + page_count * 2);
        objs.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());

        let kids: Vec<String> = (0..page_count)
            .map(|i| format!("{} 0 R", first_page_obj + i * 2))
            .collect();
        objs.push(
            format!(
                "<< /Type /Pages /Kids [ {} ] /Count {page_count} >>",
                kids.join(" ")
            )
            .into_bytes(),
        );
        objs.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );
        objs.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );
        objs.push(
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        );

        for (i, stream) in self.pages.into_iter().enumerate() {
            let content_obj = first_page_obj + i * 2 + 1;
            objs.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] \
                     /Resources << /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> \
                     /Contents {content_obj} 0 R >>"
                )
                .into_bytes(),
            );
            let mut content = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
            content.extend_from_slice(&stream);
            content.extend_from_slice(b"\nendstream");
            objs.push(content);
        }

        let mut pdf = Vec::with_capacity(4096);
        pdf.extend_from_slice(b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n");
        let mut offsets = Vec::with_capacity(objs.len() + 1);
        offsets.push(0usize);
        for (idx, body) in objs.iter().enumerate() {
            offsets.push(pdf.len());
            let _ = write!(pdf, "{} 0 obj\n", idx + 1);
            pdf.extend_from_slice(body);
            pdf.extend_from_slice(b"\nendobj\n");
        }
        let xref_pos = pdf.len();
        let _ = writeln!(pdf, "xref");
        let _ = writeln!(pdf, "0 {}", offsets.len());
        pdf.extend_from_slice(b"0000000000 65535 f \n");
        for off in &offsets[1..] {
            let _ = writeln!(pdf, "{off:010} 00000 n ");
        }
        let _ = writeln!(
            pdf,
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF",
            offsets.len()
        );
        pdf
    }
}

/// Genera un PDF 1.4 válido y completo (sin dependencias externas) con datos del emisor,
/// adquirente, detalle de ítems, desglose de impuestos, totales, código QR vectorial DIAN y CUFE/CUDE.
pub(crate) fn render_graphic_pdf(doc: &GraphicDocument<'_>) -> Result<Vec<u8>, String> {
    let qr = QrCode::new(doc.qr_url.as_bytes()).map_err(|e| format!("QR inválido: {e}"))?;
    let mut canvas = PdfCanvas::new();

    // Encabezado emisor + documento
    canvas.draw_text("/F2", 14.0, 40.0, canvas.y, doc.issuer_name);
    canvas.draw_right(
        "/F2",
        11.0,
        572.0,
        canvas.y,
        &format!("{} {}", doc.title, doc.number),
    );
    canvas.y -= 15.0;
    canvas.draw_text(
        "/F1",
        9.0,
        40.0,
        canvas.y,
        &format!("NIT: {}  |  Resp. fiscales: {}", doc.issuer_nit, doc.issuer_responsibilities),
    );
    canvas.draw_right(
        "/F1",
        9.0,
        572.0,
        canvas.y,
        &format!("Fecha: {} {}", doc.issue_date, doc.issue_time),
    );
    canvas.y -= 13.0;
    canvas.draw_text(
        "/F1",
        9.0,
        40.0,
        canvas.y,
        &format!("{}  |  {}", doc.issuer_address, doc.issuer_email),
    );
    canvas.y -= 10.0;
    if let Some(res) = doc.resolution_legend {
        for line in wrap_chars(res, 96) {
            canvas.draw_text("/F1", 8.5, 40.0, canvas.y - 4.0, &line);
            canvas.y -= 11.0;
        }
    }
    canvas.draw_hline(40.0, 572.0, canvas.y, 0.75);
    canvas.y -= 16.0;

    // Datos del adquirente y pago
    canvas.draw_text(
        "/F2",
        9.5,
        40.0,
        canvas.y,
        &format!("Adquirente: {} ({})", doc.customer_name, doc.customer_id),
    );
    canvas.draw_right("/F1", 9.0, 572.0, canvas.y, doc.payment_label);
    canvas.y -= 13.0;
    if let Some(email) = doc.customer_email.filter(|e| !e.trim().is_empty()) {
        canvas.draw_text("/F1", 9.0, 40.0, canvas.y, &format!("Correo: {email}"));
        canvas.y -= 13.0;
    }
    canvas.y -= 4.0;

    // Tabla de ítems
    canvas.draw_table_header();
    for item in doc.lines {
        let desc_lines = wrap_chars(&format!("{} ({})", item.description, item.code), 40);
        let row_h = (desc_lines.len() as f32) * 11.5 + 4.0;
        if canvas.y - row_h < 70.0 {
            canvas.new_page();
            canvas.draw_table_header();
        }
        let first_y = canvas.y;
        for (idx, dline) in desc_lines.iter().enumerate() {
            canvas.draw_text("/F1", 8.5, 44.0, first_y - (idx as f32) * 11.0, dline);
        }
        canvas.draw_right("/F1", 8.5, 295.0, first_y, &item.quantity);
        canvas.draw_right("/F1", 8.5, 368.0, first_y, &item.unit_price);
        canvas.draw_right("/F1", 8.5, 430.0, first_y, &item.discount);
        canvas.draw_right("/F1", 8.5, 492.0, first_y, &item.tax_label);
        canvas.draw_right("/F2", 8.5, 568.0, first_y, &item.line_total);
        canvas.y -= row_h;
        canvas.draw_hline(40.0, 572.0, canvas.y + 3.0, 0.90);
    }

    // Desglose de impuestos
    if !doc.taxes.is_empty() {
        canvas.y -= 8.0;
        canvas.ensure_space((doc.taxes.len() as f32) * 13.0 + 30.0);
        canvas.draw_text("/F2", 9.0, 40.0, canvas.y, "Desglose de impuestos");
        canvas.y -= 13.0;
        for t in doc.taxes {
            canvas.draw_text("/F1", 8.5, 44.0, canvas.y, &t.label);
            canvas.draw_right("/F1", 8.5, 430.0, canvas.y, &format!("Base: $ {}", t.base));
            canvas.draw_right("/F1", 8.5, 568.0, canvas.y, &format!("$ {}", t.amount));
            canvas.y -= 12.0;
        }
    }

    // Totales
    canvas.y -= 6.0;
    canvas.ensure_space(175.0);
    canvas.draw_hline(340.0, 572.0, canvas.y + 4.0, 0.30);
    canvas.y -= 10.0;
    canvas.draw_text("/F1", 9.5, 350.0, canvas.y, "Subtotal base:");
    canvas.draw_right("/F1", 9.5, 572.0, canvas.y, &format!("COP $ {}", doc.subtotal));
    canvas.y -= 13.0;
    canvas.draw_text("/F1", 9.5, 350.0, canvas.y, "Total impuestos:");
    canvas.draw_right("/F1", 9.5, 572.0, canvas.y, &format!("COP $ {}", doc.tax_total));
    canvas.y -= 15.0;
    canvas.draw_text("/F2", 11.0, 350.0, canvas.y, "Total a pagar:");
    canvas.draw_right("/F2", 11.0, 572.0, canvas.y, &format!("COP $ {}", doc.total));
    canvas.y -= 20.0;

    // Bloque QR vectorial DIAN + CUFE/CUDE + fabricante
    canvas.ensure_space(120.0);
    canvas.draw_hline(40.0, 572.0, canvas.y + 6.0, 0.70);
    let qr_size = 96.0_f32;
    let qr_x = 40.0_f32;
    let qr_top_y = canvas.y - 6.0;
    let qr_modules = qr.width().max(1);
    let mod_sz = qr_size / (qr_modules as f32);
    let colors = qr.to_colors();
    canvas.cur.extend_from_slice(b"q 0 g\n");
    for row in 0..qr_modules {
        for col in 0..qr_modules {
            if colors[row * qr_modules + col] == Color::Dark {
                let rx = qr_x + (col as f32) * mod_sz;
                let ry = qr_top_y - ((row + 1) as f32) * mod_sz;
                let _ = writeln!(
                    canvas.cur,
                    "{rx:.2} {ry:.2} {mod_sz:.2} {mod_sz:.2} re f"
                );
            }
        }
    }
    canvas.cur.extend_from_slice(b"Q\n");

    let mut info_y = qr_top_y - 8.0;
    canvas.draw_text(
        "/F2",
        9.0,
        150.0,
        info_y,
        &format!("{}:", doc.cufe_or_cude_label),
    );
    info_y -= 12.0;
    for chunk in doc.cufe_or_cude.chars().collect::<Vec<_>>().chunks(52) {
        let s: String = chunk.iter().collect();
        canvas.draw_text("/F3", 7.5, 150.0, info_y, &s);
        info_y -= 10.0;
    }
    info_y -= 6.0;
    canvas.draw_text(
        "/F1",
        8.0,
        150.0,
        info_y,
        &format!(
            "Software fabricado por {} (Art. 11 num. 18 Res. 000165/2023)",
            NEXA_SOFTWARE_MANUFACTURER
        ),
    );

    Ok(canvas.finish())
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

    fn sample_lines() -> Vec<GraphicLine> {
        vec![
            GraphicLine {
                code: "AGU-750".into(),
                description: "Aguardiente Antioqueño sin azúcar 750ml".into(),
                quantity: "2".into(),
                unit_price: "50000.00".into(),
                discount: "0.00".into(),
                tax_label: "IVA 19%".into(),
                line_total: "100000.00".into(),
            },
            GraphicLine {
                code: "BOLS".into(),
                description: "Bolsa ecológica".into(),
                quantity: "1".into(),
                unit_price: "100.00".into(),
                discount: "0.00".into(),
                tax_label: "No aplica".into(),
                line_total: "100.00".into(),
            },
        ]
    }

    fn sample_taxes() -> Vec<GraphicTaxBreakdown> {
        vec![GraphicTaxBreakdown {
            label: "IVA 19%".into(),
            base: "100000.00".into(),
            amount: "19000.00".into(),
        }]
    }

    #[test]
    fn renders_graphic_html_with_qr_and_saves_local_artifact() {
        let lines = sample_lines();
        let taxes = sample_taxes();
        let cude = "a".repeat(96);
        let html = render_graphic_html(&GraphicDocument {
            title: "Documento Equivalente POS",
            number: "POS-1",
            issue_date: "2026-12-16",
            issue_time: "10:30:00-05:00",
            issuer_name: "NEXA Comercial SAS",
            issuer_nit: "900123456-8",
            issuer_address: "Cra 7 # 71-21",
            issuer_responsibilities: "O-48",
            issuer_email: "facturacion@nexa.co",
            resolution_legend: Some("Res. DIAN 18760000001 del 1 al 5000"),
            customer_name: "Consumidor Final",
            customer_id: "222222222222",
            customer_email: Some("cliente@ejemplo.co"),
            payment_label: "Contado · Efectivo",
            cufe_or_cude_label: "CUDE",
            cufe_or_cude: &cude,
            qr_url: "https://catalogo-vpfe-hab.dian.gov.co/document/searchqr?documentkey=abc",
            lines: &lines,
            taxes: &taxes,
            subtotal: "100100.00",
            tax_total: "19000.00",
            total: "119100.00",
        })
        .unwrap();
        assert!(html.contains("<svg"));
        assert!(html.contains("Aguardiente Antioqueño"));
        assert!(html.contains("IVA 19%"));
        assert!(html.contains("Contado · Efectivo"));
        assert!(html.contains("O-48"));
        assert!(html.contains(NEXA_SOFTWARE_MANUFACTURER));

        let tmp = std::env::temp_dir().join(format!("nexa-art-{}", Uuid::new_v4()));
        let stored = save_artifact_local(&tmp, Uuid::new_v4(), Uuid::new_v4(), "SIGNED_XML", "xml", b"<Invoice/>").unwrap();
        assert_eq!(stored.byte_size, 10);
        assert_eq!(stored.sha256.len(), 64);
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn renders_valid_pdf_with_lines_and_vector_qr() {
        let lines = sample_lines();
        let taxes = sample_taxes();
        let cufe = "b".repeat(96);
        let pdf = render_graphic_pdf(&GraphicDocument {
            title: "Factura Electrónica de Venta",
            number: "FE-101",
            issue_date: "2026-12-18",
            issue_time: "09:15:00-05:00",
            issuer_name: "NEXA Comercial SAS",
            issuer_nit: "900123456-8",
            issuer_address: "Cra 7 # 71-21, Bogotá",
            issuer_responsibilities: "O-48",
            issuer_email: "facturacion@nexa.co",
            resolution_legend: Some("Res. DIAN 18760000001 (FE 1-5000)"),
            customer_name: "Empresa Adquirente SAS",
            customer_id: "900987654",
            customer_email: Some("pagos@empresa.co"),
            payment_label: "Crédito (vence 2027-01-17) · Transferencia",
            cufe_or_cude_label: "CUFE",
            cufe_or_cude: &cufe,
            qr_url: "https://catalogo-vpfe.dian.gov.co/document/searchqr?documentkey=xyz",
            lines: &lines,
            taxes: &taxes,
            subtotal: "100100.00",
            tax_total: "19000.00",
            total: "119100.00",
        })
        .unwrap();

        let text = String::from_utf8_lossy(&pdf);
        assert!(text.starts_with("%PDF-1.4\n"));
        assert!(text.contains("xref"));
        assert!(text.contains("startxref"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(text.contains("NEXA Comercial SAS"));
        assert!(text.contains("FE-101"));
        assert!(text.contains("Aguardiente"));
        assert!(text.contains("119100.00"));
        assert!(text.contains("re f"), "debe dibujar módulos vectoriales del QR");
    }
}
