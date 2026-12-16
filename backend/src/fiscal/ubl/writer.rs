//! Escritor estructurado XML 1.0 (T-26): escapa las 5 entidades XML en texto y atributos,
//! elimina caracteres de control ilegales XML 1.0 y garantiza etiquetas balanceadas.

pub(crate) struct XmlWriter {
    buf: String,
}

impl XmlWriter {
    pub(crate) fn new() -> Self {
        Self {
            buf: String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"),
        }
    }

    pub(crate) fn into_string(self) -> String {
        self.buf
    }

    fn write_escaped(&mut self, s: &str) {
        for ch in s.chars() {
            match ch {
                '&' => self.buf.push_str("&amp;"),
                '<' => self.buf.push_str("&lt;"),
                '>' => self.buf.push_str("&gt;"),
                '"' => self.buf.push_str("&quot;"),
                '\'' => self.buf.push_str("&apos;"),
                // Permitir solo tab, LF y CR; descartar caracteres de control XML 1.0 ilegales
                c if c.is_control() && c != '\t' && c != '\n' && c != '\r' => {}
                c => self.buf.push(c),
            }
        }
    }

    fn write_open(&mut self, tag: &str, attrs: &[(&str, &str)], self_closing: bool) {
        self.buf.push('<');
        self.buf.push_str(tag);
        for (k, v) in attrs {
            self.buf.push(' ');
            self.buf.push_str(k);
            self.buf.push_str("=\"");
            self.write_escaped(v);
            self.buf.push('"');
        }
        if self_closing {
            self.buf.push_str("/>");
        } else {
            self.buf.push('>');
        }
    }

    pub(crate) fn empty_elem(&mut self, tag: &str, attrs: &[(&str, &str)]) {
        self.write_open(tag, attrs, true);
    }

    pub(crate) fn text_elem(&mut self, tag: &str, attrs: &[(&str, &str)], text: &str) {
        self.write_open(tag, attrs, false);
        self.write_escaped(text);
        self.buf.push_str("</");
        self.buf.push_str(tag);
        self.buf.push('>');
    }

    pub(crate) fn cdata_elem(&mut self, tag: &str, attrs: &[(&str, &str)], text: &str) {
        self.write_open(tag, attrs, false);
        self.buf.push_str("<![CDATA[");
        // Evitar cierre prematuro de CDATA
        self.buf.push_str(&text.replace("]]>", "]]]]><![CDATA[>"));
        self.buf.push_str("]]>");
        self.buf.push_str("</");
        self.buf.push_str(tag);
        self.buf.push('>');
    }

    pub(crate) fn elem<F: FnOnce(&mut Self)>(&mut self, tag: &str, attrs: &[(&str, &str)], f: F) {
        self.write_open(tag, attrs, false);
        f(self);
        self.buf.push_str("</");
        self.buf.push_str(tag);
        self.buf.push('>');
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_all_five_entities_and_strips_control_chars() {
        let mut w = XmlWriter::new();
        w.elem("Root", &[("attr", "a\"b'c&<d>")], |w| {
            w.text_elem("Val", &[], "Hola\x00\x07 <A & \"B\" 'C'>");
        });
        let xml = w.into_string();
        assert!(xml.contains("attr=\"a&quot;b&apos;c&amp;&lt;d&gt;\""));
        assert!(xml.contains("<Val>Hola &lt;A &amp; &quot;B&quot; &apos;C&apos;&gt;</Val>"));
        assert!(!xml.contains('\x00'));
        roxmltree::Document::parse(&xml).expect("XML bien formado");
    }
}