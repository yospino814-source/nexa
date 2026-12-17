//! Canonicalización XML W3C:
//! - C14N 1.0 Inclusivo (`http://www.w3.org/TR/2001/REC-xml-c14n-20010315`) para XAdES-EPES DIAN.
//! - C14N 1.0 Exclusivo (`http://www.w3.org/2001/10/xml-exc-c14n#`) para WS-Security SOAP DIAN.
//!
//! Opera directamente sobre `roxmltree::Node` sin dependencias externas adicionales.

use std::collections::{BTreeMap, BTreeSet};

use roxmltree::{Document, Node, NodeType};

const XML_NS_URI: &str = "http://www.w3.org/XML/1998/namespace";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum C14nMode {
    Inclusive,
    Exclusive,
}

/// Escapa texto según W3C C14N 1.0 (solo `&`, `<`, `>`, `\r`).
fn write_c14n_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(ch),
        }
    }
}

/// Escapa valor de atributo según W3C C14N 1.0 (`&`, `<`, `"`, `\t`, `\n`, `\r`).
fn write_c14n_attr_val(out: &mut String, val: &str) {
    for ch in val.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push_str("&#x9;"),
            '\n' => out.push_str("&#xA;"),
            '\r' => out.push_str("&#xD;"),
            _ => out.push(ch),
        }
    }
}

/// Escapa texto XML seguro para inserción en plantillas XML.
pub(crate) fn escape_xml_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c if c.is_control() && !matches!(c, '\t' | '\n' | '\r') => {}
            c => out.push(c),
        }
    }
    out
}

/// Devuelve el mapa completo de namespaces en ámbito para un elemento (`""` para default xmlns).
pub(crate) fn in_scope_namespaces(node: Node<'_, '_>) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for ns in node.namespaces() {
        let prefix = ns.name().unwrap_or("");
        if prefix == "xml" && ns.uri() == XML_NS_URI {
            continue;
        }
        map.entry(prefix.to_string())
            .or_insert_with(|| ns.uri().to_string());
    }
    map
}

fn prefix_for_uri<'a>(node: Node<'a, 'a>, uri: &str) -> Option<&'a str> {
    if uri == XML_NS_URI {
        return Some("xml");
    }
    // Buscar primero un prefijo explícito (no vacío) en ámbito para atributos;
    // para elementos, roxmltree preserva el prefijo original vía lookup_prefix.
    node.lookup_prefix(uri)
}

fn qname_of_element(node: Node<'_, '_>) -> (Option<String>, String) {
    let local = node.tag_name().name().to_string();
    match node.tag_name().namespace() {
        None => (None, local),
        Some(uri) => {
            // Determinar si el default namespace coincide con `uri` o si usa prefijo explícito.
            // Miramos el rango fuente de la etiqueta de apertura para preservar el prefijo exacto.
            let src = &node.document().input_text()[node.range()];
            if let Some(after_lt) = src.strip_prefix('<') {
                let name_end = after_lt
                    .find(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
                    .unwrap_or(after_lt.len());
                let raw_name = &after_lt[..name_end];
                if let Some((p, _)) = raw_name.split_once(':') {
                    return (Some(p.to_string()), format!("{p}:{local}"));
                }
                return (None, local);
            }
            if let Some(p) = prefix_for_uri(node, uri) {
                (Some(p.to_string()), format!("{p}:{local}"))
            } else {
                (None, local)
            }
        }
    }
}

fn attr_prefix<'a>(node: Node<'a, 'a>, attr: roxmltree::Attribute<'a, 'a>) -> Option<String> {
    let uri = attr.namespace()?;
    if uri == XML_NS_URI {
        return Some("xml".to_string());
    }
    // Buscar el prefijo explícito (no vacío) que enlaza a `uri`.
    for ns in node.namespaces() {
        if let Some(p) = ns.name()
            && !p.is_empty()
            && ns.uri() == uri
        {
            return Some(p.to_string());
        }
    }
    node.lookup_prefix(uri).map(str::to_string)
}

fn serialize_node(
    out: &mut String,
    node: Node<'_, '_>,
    mode: C14nMode,
    rendered_ns: &BTreeMap<String, String>,
    skip_element_pred: Option<&dyn Fn(Node<'_, '_>) -> bool>,
) {
    match node.node_type() {
        NodeType::Root => {
            for child in node.children() {
                if child.is_element() {
                    serialize_node(out, child, mode, rendered_ns, skip_element_pred);
                }
            }
        }
        NodeType::Text => {
            if let Some(t) = node.text() {
                write_c14n_text(out, t);
            }
        }
        NodeType::Element => {
            if let Some(pred) = skip_element_pred
                && pred(node)
            {
                return;
            }
            let (elem_prefix, elem_qname) = qname_of_element(node);
            let scope_ns = in_scope_namespaces(node);

            // Determinar qué prefijos se deben emitir en este elemento.
            let mut to_render: BTreeMap<String, String> = BTreeMap::new();
            match mode {
                C14nMode::Inclusive => {
                    for (prefix, uri) in &scope_ns {
                        if prefix.is_empty() && uri.is_empty() {
                            if rendered_ns.get("").map(|u| !u.is_empty()).unwrap_or(false) {
                                to_render.insert(String::new(), String::new());
                            }
                            continue;
                        }
                        if rendered_ns.get(prefix) != Some(uri) {
                            to_render.insert(prefix.clone(), uri.clone());
                        }
                    }
                    // Si el ancestro tenía default xmlns no vacío y este nodo ya no lo tiene:
                    if !scope_ns.contains_key("")
                        && rendered_ns.get("").map(|u| !u.is_empty()).unwrap_or(false)
                    {
                        to_render.insert(String::new(), String::new());
                    }
                }
                C14nMode::Exclusive => {
                    let mut visibly_used: BTreeSet<String> = BTreeSet::new();
                    match &elem_prefix {
                        Some(p) => {
                            visibly_used.insert(p.clone());
                        }
                        None => {
                            visibly_used.insert(String::new());
                        }
                    }
                    for attr in node.attributes() {
                        if let Some(p) = attr_prefix(node, attr)
                            && p != "xml"
                        {
                            visibly_used.insert(p);
                        }
                    }
                    for prefix in visibly_used {
                        let uri = scope_ns.get(&prefix).cloned().unwrap_or_default();
                        if prefix.is_empty() && uri.is_empty() {
                            if rendered_ns.get("").map(|u| !u.is_empty()).unwrap_or(false) {
                                to_render.insert(String::new(), String::new());
                            }
                            continue;
                        }
                        if !uri.is_empty() && rendered_ns.get(&prefix) != Some(&uri) {
                            to_render.insert(prefix, uri);
                        }
                    }
                }
            }

            let mut next_rendered = rendered_ns.clone();
            for (k, v) in &to_render {
                if v.is_empty() {
                    next_rendered.remove(k);
                } else {
                    next_rendered.insert(k.clone(), v.clone());
                }
            }

            out.push('<');
            out.push_str(&elem_qname);

            // 1. Declaraciones de namespace ordenadas: primero xmlns="", luego xmlns:prefijo por orden léxico.
            if let Some(default_uri) = to_render.get("") {
                out.push_str(" xmlns=\"");
                write_c14n_attr_val(out, default_uri);
                out.push('"');
            }
            for (prefix, uri) in &to_render {
                if prefix.is_empty() {
                    continue;
                }
                out.push_str(" xmlns:");
                out.push_str(prefix);
                out.push_str("=\"");
                write_c14n_attr_val(out, uri);
                out.push('"');
            }

            // 2. Atributos normales ordenados por (namespace_uri_o_vacio, local_name).
            let mut attrs: Vec<(String, String, String, String)> = node
                .attributes()
                .map(|a| {
                    let ns_uri = a.namespace().unwrap_or("").to_string();
                    let local = a.name().to_string();
                    let qname = match attr_prefix(node, a) {
                        Some(p) => format!("{p}:{local}"),
                        None => local.clone(),
                    };
                    (ns_uri, local, qname, a.value().to_string())
                })
                .collect();
            attrs.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
            for (_, _, qname, val) in attrs {
                out.push(' ');
                out.push_str(&qname);
                out.push_str("=\"");
                write_c14n_attr_val(out, &val);
                out.push('"');
            }

            out.push('>');
            for child in node.children() {
                serialize_node(out, child, mode, &next_rendered, skip_element_pred);
            }
            out.push_str("</");
            out.push_str(&elem_qname);
            out.push('>');
        }
        NodeType::Comment | NodeType::PI => {
            // C14N 1.0 sin comentarios descarta comentarios; PI fuera de alcance en UBL/SOAP DIAN.
        }
    }
}

/// Canonicaliza un documento XML completo con C14N 1.0 Inclusivo, opcionalmente excluyendo
/// el elemento `<ds:Signature>` (transformada `enveloped-signature`).
pub(crate) fn c14n_document(xml: &str, exclude_ds_signature: bool) -> Result<String, String> {
    let doc = Document::parse(xml).map_err(|e| format!("C14N parse error: {e}"))?;
    let mut out = String::with_capacity(xml.len());
    let empty = BTreeMap::new();
    let skip_sig = |n: Node<'_, '_>| {
        n.tag_name().name() == "Signature"
            && n.tag_name().namespace() == Some("http://www.w3.org/2000/09/xmldsig#")
    };
    serialize_node(
        &mut out,
        doc.root(),
        C14nMode::Inclusive,
        &empty,
        if exclude_ds_signature {
            Some(&skip_sig)
        } else {
            None
        },
    );
    Ok(out)
}

/// Canonicaliza un subárbol identificado por su atributo `Id` o `wsu:Id` dentro de un XML completo.
pub(crate) fn c14n_element_by_id(xml: &str, target_id: &str, mode: C14nMode) -> Result<String, String> {
    let doc = Document::parse(xml).map_err(|e| format!("C14N parse error: {e}"))?;
    let target = doc
        .descendants()
        .find(|n| {
            n.is_element()
                && n.attributes()
                    .any(|a| a.name() == "Id" && a.value() == target_id)
        })
        .ok_or_else(|| format!("Elemento con Id='{target_id}' no encontrado para C14N"))?;
    let mut out = String::new();
    let empty = BTreeMap::new();
    serialize_node(&mut out, target, mode, &empty, None);
    Ok(out)
}

/// Canonicaliza el primer elemento con `(namespace_uri, local_name)` dentro de un XML completo.
pub(crate) fn c14n_element_by_tag(
    xml: &str,
    ns_uri: &str,
    local_name: &str,
    mode: C14nMode,
) -> Result<String, String> {
    let doc = Document::parse(xml).map_err(|e| format!("C14N parse error: {e}"))?;
    let target = doc
        .descendants()
        .find(|n| {
            n.is_element()
                && n.tag_name().name() == local_name
                && n.tag_name().namespace() == Some(ns_uri)
        })
        .ok_or_else(|| format!("Elemento {local_name} no encontrado para C14N"))?;
    let mut out = String::new();
    let empty = BTreeMap::new();
    serialize_node(&mut out, target, mode, &empty, None);
    Ok(out)
}
