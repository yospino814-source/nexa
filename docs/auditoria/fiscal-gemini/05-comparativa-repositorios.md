# Auditoría Comparativa: NEXA POS vs. Repositorios Públicos DIAN

**Fecha:** 2026-12-15  
**Entorno de análisis:** Clonación aislada (`--depth 1`) fuera del repositorio NEXA, inspección estática del código fuente sin ejecutar scripts externos ni incorporar código a producción.  
**Autoridad normativa:** Anexos Técnicos oficiales DIAN (FEV v1.9 / DEE v1.0, Resolución 000165 de 2023 compilada en Resolución 000227 de 2025). Ante cualquier discrepancia con un repositorio externo, prevalece la documentación oficial DIAN.

---

## 1. Inventario de repositorios analizados (commit exacto y licencias)

| Repositorio | Lenguaje | Commit exacto (`HEAD`) | Fecha commit | Licencia verificada | Alerta de licencia / calidad |
|---|---|---|---|---|---|
| **VulnerablePlanet/Dian-Service** | Rust | `dd59b993907485c8c7313e6bbd50de24ea200530` | 2026-10-26 | **Apache-2.0** (`LICENSE`) | Compatible con uso comercial. Usa `f64` en `ubl-engine/src/cufe.rs`; `POLICY_DIGEST_SHA256` en `xades.rs:42` sin verificar contra PDF DIAN. |
| **sergioarojasm98/dian-kit** | TypeScript | `c6e39972256737d79321872252741febd5220b40` | 2026-11-25 | **MIT** (`LICENSE`) | Compatible. Bug real en `cufe.ts:49-58` (`extractTaxAmount` retorna solo el primer subtotal y usa `number` float). |
| **Fofimatic/PyDian** | Python | `f24cdff7fa14a0abd618534f58a758c91a6e52c2` | 2026-07-01 | **MIT** (`LICENSE`) | **Repositorio vacío / stub:** todos los paquetes son `__init__.py` de 52–118 bytes importando módulos inexistentes. **Descartar.** |
| **alvarojhr/facturacion-dian-api** | Python | `d155047c422d4c6dd33e5360fadc06555b4601cd` | 2026-10-27 | **Apache-2.0** (`LICENSE`) | Compatible. Muy alta calidad normativa: `Decimal` estricto, FEV + DEE POS + NC + ND + RADIAN + `AttachedDocument` + citas exactas al Anexo Técnico. |
| **facturalatam/apidian** | PHP (Laravel) | `da4ed764be4b35750525e4c877ec6a0d214d1e81` | 2026-08-14 | **Contradicción:** `LICENSE` = **MIT**, pero `composer.json` declara **`LGPL-3.0`** | **Riesgo legal copyleft (`LGPL-3.0`)** + dependencia `ubl21dian/torresoftware: dev-master` + POS excluido de edición comunitaria. **No incorporar código.** |

---

## 2. Matriz comparativa de 19 dimensiones técnicas (vs. especificación oficial DIAN)

| # | Dimensión | NEXA POS actual | Dian-Service (Rust) | dian-kit (TS) | PyDian (Py) | facturacion-dian-api (Py) | apidian (PHP) |
|---|---|---|---|---|---|---|---|
| 1 | **Cálculo SHA-384** | `sha2::Sha384` hex minúsculas (96 chars). Correcto. | `sha2::Sha384` hex minúsculas. | `node:crypto` SHA-384. | Inexistente (stub). | `hashlib.sha384` hex minúsculas. | PHP `hash('sha384')` vía `ubl21dian`. |
| 2 | **Composición CUFE** | Enteros en centavos (`u64`), validado contra vector DIAN FEV 1.9 sec. 11.2. **Solo `Test` fuera de `cfg!(test)`.** | Fórmula 15 campos correcta, pero **recibe `f64`** (riesgo de precisión). | Fórmula 15 campos, pero **`extractTaxAmount` no suma tarifas mixtas** del mismo impuesto y usa `number`. | Inexistente. | `Decimal` estricto (`CufeFields`), cita sec. 11.1.2, validado con vectores. | Completo vía `ubl21dian`. |
| 3 | **Composición CUDE** | **No implementado** (solo `simulated_cude` ficticio en pruebas). | Implementa `calculate_cufe_cude` (con `f64`) y `calculate_cude_event` (**ojo:** concatena `0.00010.000.00` no conforme a sec. 11.5 eventos RADIAN). | Implementa CUDE con `software.pin` (mismo bug `extractTaxAmount`). | Inexistente. | `Decimal` estricto: separa `CudeFields` (sec. 11.1.4) y `EventCudeFields` (sec. 11.5, sin `TipoAmbiente`). **Mejor referencia.** | Completo (NC/ND). |
| 4 | **Formato fecha y hora** | `YYYY-MM-DD` y `HH:MM:SS-05:00` en `invoice_xml.rs`. En `fiscal/mod.rs:354` usa `DateTime<Utc>::date_naive()` (bug). | `YYYY-MM-DD` y `HH:MM:SS-05:00`; `signing_time` con milisegundos `-05:00`. | `YYYY-MM-DD` y `HH:MM:SS-05:00`. | Inexistente. | `YYYY-MM-DD` y `HH:MM:SS-05:00` explícito. | `America/Bogota`. |
| 5 | **Zona horaria colombiana** | `-05:00` solo en `invoice_xml.rs:220`. `fiscal/mod.rs:354` y `sequences.rs:60` usan UTC. | `FixedOffset::west_opt(5 * 3600)` en `core-domain/time.rs` y `xades.rs`. | `-05:00` fijo. | Inexistente. | `America/Bogota` (`-05:00`). | `America/Bogota`. |
| 6 | **Código de ambiente** | `1` (Prod) bajo `#[cfg(test)]`, `2` (Hab) hardcodeado en `preview`. | `"1"` / `"2"` configurable por documento/emisor. | `"1"` / `"2"`. | Inexistente. | `"1"` / `"2"` explícito. | `"1"` / `"2"`. |
| 7 | **Numeración** | Atómica sin huecos (`sequences.rs`), pero falta `range_from`, `technical_key` y múltiples resoluciones. | `core-domain/numbering.rs` + resolución completa (`From`, `To`, `InvoiceAuthorization`). | Esquema Zod (`startNumber`, `endNumber`, `prefix <= 4`, `technicalKey`). | Inexistente. | `numbering_ranges.py` + `GetNumberingRange` SOAP. | Resolución completa en BD. |
| 8 | **Impuestos** | `invoice_xml.rs`: solo IVA `5%` y `19%`, enteros, sin descuentos ni exentos. `order_items` sin `tax_code`. | Agrupa por tarifa/esquema (`01`, `04`, `03`, etc.), pero usa `f64` en partes. | Catálogo completo (`tax-codes.ts`), bug en suma de subtotales en `cufe.ts`. | Inexistente. | `Decimal` completo: IVA, INC, ICA, exentos/excluidos, descuentos. | Completo (incl. retenciones). |
| 9 | **Identificación emisor** | Solo `RegistrationName`, `CompanyID` (`nit`, `dv`) y `TaxScheme 01`. Faltan `AdditionalAccountID`, DANE, `TaxLevelCode`, `PartyLegalEntity`, `Contact`. | Completa en `ubl-engine/templates.rs`. | Completa en `xml/builder.ts`. | Inexistente. | Completa en `xml/common.py`. | Completa. |
| 10 | **Identificación comprador** | Solo `PartyIdentification/ID` (`222222222222` en preview). Rechaza IDs alfanuméricos. | Completa (`PartyTaxScheme`, `AdditionalAccountID`, consumidor final). | Completa. | Inexistente. | Completa (`buyer.py`, consumidor final y adquirentes identificados). | Completa. |
| 11 | **Generación XML** | Plantilla `format!` mínima en memoria (solo `preview`). | Plantillas Rust (`ubl-engine/templates.rs`) + test XSD (`tests/ubl_schema.rs`). | Builder XML en TS (`xml/builder.ts`). | Inexistente. | Builders modulares con `lxml` (`invoice`, `credit_note`, `debit_note`, `attached_document`, `application_response`). | Plantillas Blade + `ubl21dian`. |
| 12 | **Namespaces** | Solo default `Invoice-2`, `cbc`, `cac`. Faltan `ext`, `sts`, `ds`, `xades`, `xades141`, `xsi`. | Todos los namespaces DIAN UBL 2.1 declarados. | Todos en `xml/namespaces.ts`. | Inexistente. | Todos en `xml/namespaces.py`. | Todos. |
| 13 | **Orden de elementos** | Pasa `UBL-Invoice-2.1.xsd` (orden válido para los pocos tags emitidos). | Orden UBL 2.1 completo (probado con XSD). | Orden UBL 2.1 completo. | Inexistente. | Orden UBL 2.1 completo. | Orden UBL 2.1 completo. |
| 14 | **Extensiones DIAN** | **Ausentes** (`UBLExtensions`, `DianExtensions`, `SoftwareSecurityCode`, `InvoiceControl`, `QRCode`). | Implementadas (`DianExtensions` + placeholder de firma). | Implementadas. | Inexistente. | Implementadas completas. | Implementadas. |
| 15 | **Notas crédito y débito** | NC encolada en `refunds.rs` sin XML/CUDE; **ND inexistente**. | Implementa `CreditNote` y `DebitNote` con CUDE. | Implementa NC y ND. | Inexistente. | Implementa `credit_note_builder.py` y `debit_note_builder.py` completos. | Implementa NC y ND. |
| 16 | **Firma digital** | **Inexistente.** | **Rust nativo (`crypto-signer`)**: C14N 1.0 + XAdES-EPES + RSA-SHA256 + `verify.rs` verificado con `xmlsec1` + soporte Vault. | XAdES-EPES en Node (`security/signer.ts`, `certificate.ts`). | Inexistente. | XAdES-EPES + PKCS#12 en Python (`signing/xades.py`, `certificate.py`). | XAdES vía `ubl21dian`. |
| 17 | **Generación QR** | Renderiza SVG si `qr_url` existe, pero nunca construye la URL oficial DIAN. | Genera bloque `<sts:QRCode>` con URL oficial DIAN por ambiente. | Genera URL QR DIAN. | Inexistente. | Genera `<sts:QRCode>` oficial por ambiente. | Genera QR y PDF. |
| 18 | **Manejo de errores** | `Outcome` bien modelado, pero desconectado de DIAN; worker sin `TrackId` ni lock en vuelo. | Clasificación de errores SOAP/DIAN + reintentos + worker Postgres. | `response-parser.ts` + guía `docs/errores-dian.md`. | Inexistente. | `response_parser.py` y `errors.py` mapean `SendTestSetAsyncResult` / `GetStatusZipResult` / rechazos DIAN. | Manejo completo de respuestas DIAN. |
| 19 | **Documentos equivalentes POS (DEE 1.0)** | `sales.rs` encola `POS`, pero sin XML DEE 1.0 ni CUDE. | No cubre DEE POS 1.0 completo en `ubl-engine`. | Constante `DocumentType.POS = "20"` y ejemplo `pos-document.ts`. | Inexistente. | **Sí cubre DEE POS 1.0**: prefijo archivo `ds`, CUDE, regla `DEAN02` (`payment_form=CONTADO`), contingencia POS y nota de ajuste (`94`). | **Excluido** de la edición comunitaria. |

---

## 3. Veredicto técnico para NEXA POS

### 3.1. Qué está bien implementado en NEXA y debe conservarse
1. **Aritmética sin punto flotante en backend:** `cufe.rs` (centavos `u64` + vector oficial DIAN FEV 1.9 sec. 11.2) y `pricing.rs` (`rust_decimal::Decimal`). Es superior en precisión monetaria a `Dian-Service/cufe.rs` (`f64`) y `dian-kit/cufe.ts` (`number`).
2. **Aislamiento multiempresa/multisede en PostgreSQL con RLS** y **numeración atómica transaccional** (`sequences::next_tx` + outbox en `sales.rs`).
3. **Separación de vista previa (`preview`) respecto a emisión real** (sin consumir consecutivos ni emitir borradores).

### 3.2. Qué requiere refactorización obligatoria en NEXA
- Reemplazar `invoice_xml.rs` por un constructor UBL 2.1 completo (FEV 1.9, NC 91, ND 92 y DEE POS 1.0 / Nota Ajuste 94) alimentado desde un snapshot inmutable y validado en CI contra los XSD oficiales de la DIAN (`Caja-de-herramientas-FE_V19_v2026.zip`).
- Extender `cufe.rs` con CUDE (sec. 11.1.4), CUDE de eventos RADIAN (sec. 11.5) y `SoftwareSecurityCode`, habilitando `Environment::Production` por configuración de emisor (no `cfg!(test)`).
- Corregir `fiscal/mod.rs` (zona horaria COT, quitar resolución en NC, conciliación de propinas, estado en vuelo + `TrackId`) y `customers.rs` (Res. 000202/2025).

### 3.3. Estrategia recomendada de aprovechamiento externo (sin copiar ciegamente)
1. **Base técnica Rust principal (`Dian-Service`, Apache-2.0):** aprovechar tras auditoría línea a línea y pruebas independientes sus módulos en Rust puro `crypto-signer` (`c14n.rs`, `xades.rs`, `wssec.rs` — verificando primero el SHA-256 real del PDF de Política de Firma DIAN v2) y `dian-soap-client` (`client.rs`, `soap.rs`), **descartando su `cufe.rs` por usar `f64`**.
2. **Referencia normativa y de reglas de negocio (`facturacion-dian-api`, Apache-2.0):** portar a Rust sus fórmulas verificadas de `CudeFields` / `EventCudeFields` / `SoftwareSecurityCode`, nomenclatura de archivos (`filenames.py`), validaciones DEE POS (`DEAN02`), parseo SOAP (`response_parser.py`) y estructura de `AttachedDocument`.
3. **Referencia de catálogos (`dian-kit`, MIT):** consultar `constants/` contrastando siempre contra los `.gc` de la Caja de Herramientas DIAN 2026; **no** portar `cufe.ts`.
4. **Descartar completamente:** `PyDian` (repositorio vacío sin implementación) y `apidian` (conflicto de licencia MIT vs. LGPL-3.0, PHP y POS excluido).

El detalle archivo por archivo y cambios necesarios para Rust se encuentra en [05-componentes-reutilizables.csv](file:///c:/Users/pedro/Documents/universidad/desarrolloconjunto/nexa/docs/auditoria/fiscal-gemini/05-componentes-reutilizables.csv).
