# Validación Independiente de XML UBL 2.1 — NEXA POS vs. Esquemas XSD Oficiales DIAN

**Fecha:** 2026-12-15  
**Paquete oficial DIAN descargado y verificado:**
- **URL oficial:** `https://www.dian.gov.co/impuestos/factura-electronica/Documents/Caja-de-herramientas-FE_V19_v2026.zip`
- **Tamaño:** `26.228.484` bytes
- **SHA-256:** `868BC7AC184F646B47A61E2B3A978C0C195FC958E8EC7B54E95010717AA477E5`
- **Esquemas XSD oficiales cargados (14 esquemas compilados):** `UBL-Invoice-2.1.xsd`, `DIAN_UBL_Structures.xsd`, `UBL-xmldsig-core-schema-2.1.xsd`, `UBL-XAdESv132-2.1.xsd`, `UBL-XAdESv141-2.1.xsd` y los esquemas `XSD/common/UBL-*.xsd` incluidos por importación.
- **Validador independiente utilizado:** Motor W3C XSD 1.0 de `.NET` (`System.Xml.Schema.XmlSchemaSet` + `System.Xml.XmlReader` con `ValidationType = Schema`, `ProcessIdentityConstraints` y `ReportValidationWarnings`).

---

## 1. Distinción obligatoria de las 5 condiciones de validez XML

No debe confundirse nunca una condición con la siguiente. El XML generado actualmente por `backend/src/fiscal/invoice_xml.rs::preview` se evaluó contra cada nivel de forma independiente:

| Nivel | Condición | Estado en NEXA POS | Evidencia reproducible |
|---|---|---|---|
| **1** | **XML bien formado** (*well-formed*) | **PASA** | `roxmltree::Document::parse(&xml)` (`invoice_xml.rs:86`) y `.NET XmlReader` parsean sin errores de sintaxis. |
| **2** | **XML válido frente al XSD** (`UBL-Invoice-2.1.xsd` oficial DIAN) | **PASA (0 errores, 0 advertencias)** | Validación real con 14 esquemas oficiales compilados: `XSD_COMPILED=OK \| SCHEMA_COUNT=14 \| VALIDATION_EVENTS=0`. Control negativo verificado: inyectar `<cbc:InvalidElement>X</cbc:InvalidElement>` disparó `Error` XSD inmediato. |
| **3** | **XML compatible con reglas de negocio DIAN** (Anexo Técnico FEV 1.9) | **FALLA (crítico)** | En el XSD base OASIS UBL 2.1 muchos nodos obligatorios para la DIAN tienen `minOccurs="0"`. El borrador de NEXA incumple al menos **15 reglas de rechazo obligatorias** del Anexo Técnico FEV 1.9 (detalladas en sección 3). |
| **4** | **XML firmado correctamente** (`XAdES-EPES`, Política de Firma v2) | **FALLA** | No incluye `<ext:UBLExtensions>`, `<ds:Signature>`, certificado X.509 ni política de firma DIAN (`signed: false`). |
| **5** | **XML efectivamente aceptado por la DIAN** (`ApplicationResponse` validado) | **FALLA** | No se empaqueta en ZIP, no existe cliente SOAP/WS-Security, nunca se transmite y no existe `ApplicationResponse` con `"Documento validado por la DIAN"`. |

> **Conclusión crítica de interoperabilidad:** Que el borrador de `invoice_xml.rs` supere `UBL-Invoice-2.1.xsd` **NO implica que sea aceptable por la DIAN**. El XSD oficial de OASIS valida únicamente el orden y tipado sintáctico de los elementos presentes, pero declara opcionales (`minOccurs="0"`) bloques que las reglas de negocio del Anexo Técnico FEV 1.9 (validadas por el motor Schematron/reglas de la DIAN) exigen obligatoriamente bajo causal de **rechazo**.

---

## 2. Evidencia de ejecución del validador XSD independiente

### Muestra evaluada (salida exacta de `invoice_xml.rs::preview`, caso `mixed_rates_preview`)
- Emisor: `Nexa & Co`, NIT `900123456`, DV `8`, `iva_responsible = true`.
- Líneas: `A` (qty `2`, `$100.00`, IVA `19%`) y `B` (qty `1`, `$10.10`, IVA `5%`).
- Totales: base `210.10`, IVA `38.51`, total `248.61`.

### Resultado positivo (esquemas oficiales DIAN 2026)
```text
XSD_COMPILED=OK | SCHEMA_COUNT=14 | VALIDATION_EVENTS=0
```

### Resultado de control negativo (comprobación de que el validador rechaza desviaciones XSD)
Inyectando `<cbc:InvalidElement>X</cbc:InvalidElement>` tras `<cbc:InvoiceTypeCode>01</cbc:InvoiceTypeCode>`:
```text
NEGATIVE_CONTROL_EVENTS=1
Error: El elemento 'Invoice' en espacio de nombres 'urn:oasis:names:specification:ubl:schema:xsd:Invoice-2'
tiene un elemento secundario 'InvalidElement' en espacio de nombres 'urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2' no válido.
```

---

## 3. Reglas de negocio DIAN (Anexo Técnico FEV 1.9) incumplidas por `invoice_xml.rs`

Aunque el XML pasa el XSD base OASIS, sería **rechazado automáticamente** por la DIAN por las siguientes omisiones y defectos:

| # | Elemento / Regla DIAN FEV 1.9 | Estado en `invoice_xml.rs` | Impacto ante la DIAN |
|---|---|---|---|
| 1 | Declaración XML `<?xml version="1.0" encoding="UTF-8"?>` y namespaces `ext`, `sts`, `ds`, `xades`, `xades141` | Ausentes (`invoice_xml.rs:58-60`) | Rechazo / imposibilidad de insertar `DianExtensions` y firma `ds:Signature`. |
| 2 | `<ext:UBLExtensions>` → `<sts:DianExtensions>` (`InvoiceControl`, `InvoiceSource`, `SoftwareProvider`, `SoftwareSecurityCode`, `AuthorizationProvider`, `QRCode`) | Ausente | Rechazo inmediato (reglas `FAJ*`: sin resolución autorizada, sin `SoftwareID` ni `SoftwareSecurityCode`, sin URL QR). |
| 3 | `<ext:UBLExtensions>` → `<ds:Signature>` (`XAdES-EPES` + Política de Firma v2) | Ausente | Rechazo inmediato (documento sin firma digital). |
| 4 | `<cbc:CustomizationID>` (ej. `10` Estándar) y `<cbc:ProfileID>` (`DIAN 2.1: Factura Electrónica de Venta`) | Ausentes (`invoice_xml.rs:62`) | Rechazo (`FAD01`, `FAD02`). |
| 5 | `<cbc:LineCountNumeric>` | Ausente | Rechazo (`FAD09`: debe coincidir con número de `cac:InvoiceLine`). |
| 6 | `<cac:AccountingSupplierParty>/<cbc:AdditionalAccountID>` (`1` Jurídica / `2` Natural) | Ausente (`invoice_xml.rs:66`) | Rechazo (`FAK01`). |
| 7 | `<cac:AccountingSupplierParty>`: `PartyName`, `PhysicalLocation` (código DANE municipio/depto, dirección, país `CO`), `RegistrationAddress`, `TaxLevelCode` (`O-48`, `R-99-PN`), `PartyLegalEntity`, `Contact` | Ausentes (`invoice_xml.rs:66-69`) | Rechazo múltiple (`FAK*`). |
| 8 | Atributos `schemeAgencyID="195"` y `schemeAgencyName="CO, DIAN (Dirección de Impuestos y Aduanas Nacionales)"` en `CompanyID` | Ausentes (`invoice_xml.rs:67`) | Rechazo en validación de identificación tributaria. |
| 9 | `<cac:AccountingCustomerParty>`: `AdditionalAccountID`, `PartyName`, `PartyTaxScheme` (`RegistrationName`, `CompanyID` con `schemeName`, `TaxLevelCode`, `TaxScheme`), `PartyLegalEntity` | Solo emite `<cac:PartyIdentification><cbc:ID>` (`invoice_xml.rs:70`) | Rechazo múltiple (`FAL*`). |
| 10 | `<cac:PaymentMeans>` (`ID` 1=Contado/2=Crédito, `PaymentMeansCode` ej. `10`, `42`, `48`, `49`) | Ausente | Rechazo (`FAM*`). |
| 11 | `<cac:InvoiceLine>/<cac:Item>/<cac:StandardItemIdentification>` (`schemeID="999"`) | Ausente (`invoice_xml.rs:200`) | Rechazo (`FAU*`). |
| 12 | `<cac:InvoiceLine>/<cac:Price>/<cbc:BaseQuantity unitCode="EA">1</cbc:BaseQuantity>` | Ausente (`invoice_xml.rs:201`) | Rechazo (`FAU*`). |
| 13 | Formato de `<cbc:Percent>` con 2 decimales (`19.00`, `5.00`) | Emite enteros (`19`, `5`) (`invoice_xml.rs:164`) | Notificación/rechazo según regla de tarifa. |
| 14 | Identificación de fabricante del software (Art. 11 num. 18 Res. 000165/2023) | Ausente | Incumplimiento normativo. |
| 15 | Clave técnica real, prefijo/rango autorizado y validación de coherencia `TaxSubtotal` | Hardcodeados (`BORRADOR1`, `"NEXA-SOLO-BORRADOR"`) | Rechazo CUFE (`FAD06` / `FAJ*`). |
