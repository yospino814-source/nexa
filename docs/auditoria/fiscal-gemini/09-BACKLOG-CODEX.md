# Backlog Técnico Consolidado para Codex — Módulo Fiscal NEXA POS

**Fecha:** 2026-12-16  
**Total de tareas únicas (sin duplicados):** `32` (`10 P0`, `11 P1`, `7 P2`, `4 P3`)  
**Criterio de ordenamiento:** Prioridad normativa y grafo de dependencias técnicas para ejecución secuencial por Codex.  
**Referencia cruzada:** [10-MATRIZ-CUMPLIMIENTO-FINAL.csv](10-MATRIZ-CUMPLIMIENTO-FINAL.csv) y [11-PLAN-HABILITACION-DIAN.md](11-PLAN-HABILITACION-DIAN.md).

---

## Convenciones de ejecución
- **Migraciones PostgreSQL requeridas (11 tareas):** `T-01`, `T-02`, `T-03`, `T-06`, `T-08`, `T-09`, `T-14`, `T-18`, `T-24`, `T-30`, `T-31`.
- **Pruebas de regresión obligatorias (30 tareas):** todas excepto mejoras cosméticas puras (`T-29`, `T-30`).
- **Regla de no-duplicación:** Cada hallazgo de las auditorías `01`, `02`, `04`, `05`, `06` y `07` está consolidado en una única tarea con trazabilidad exacta a archivo y línea.

---

## BLOQUE P0 — BLOQUEANTES PARA HABILITACIÓN DIAN (`T-01` a `T-10`)

### `T-01` — Esquema de base de datos fiscal multiempresa y resoluciones DIAN
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Crear las tablas relacionales normalizadas con RLS por `organization_id` para almacenar datos completos del emisor (`fiscal_issuers`), resoluciones de numeración DIAN con rango inicial y clave técnica (`fiscal_resolutions`), bóveda de certificados digitales por ambiente (`fiscal_certificates`) y bitácora inmutable de intentos de transmisión (`fiscal_transmission_attempts`).
- **Problema detectado:** El esquema actual (`organizations`, `fiscal_settings`, `document_sequences`, `fiscal_documents`) carece de `technical_key`, `software_id`, `software_pin_enc`, `test_set_id`, `range_from`, `validity_from`, responsabilidades fiscales (`0-48`, `O-47`, etc.), código municipio DANE 5 dígitos, departamento, matrícula mercantil, certificados `.p12` y tabla de intentos SOAP.
- **Evidencia:** `01-auditoria-general.md` (`F-01`, `F-04`, `F-05`, `F-12`); `02-matriz-cumplimiento.csv` (`REQ-08`, `REQ-11`, `REQ-13`); `backend/supabase/migrations/20261215000100_nexa_fiscal.sql` y `20260711000200_document_sequences.sql`.
- **Causa raíz:** La migración `20261215000100_nexa_fiscal.sql` retiró MATÍAS y dejó una configuración mínima pensada solo para un borrador local.
- **Archivos afectados:** Nueva migración `backend/supabase/migrations/<ts>_fiscal_dian_schema.sql`; `backend/src/fiscal/mod.rs`; `backend/src/routes/fiscal.rs`; `frontend/lib/api/types.ts`.
- **Solución propuesta:** Crear migración aditiva e idempotente con `fiscal_issuers`, `fiscal_resolutions` (`CHECK (range_from > 0 AND range_to >= range_from)`, `technical_key`), `fiscal_certificates` (clave cifrada con envelope encryption, `thumbprint_sha256`, `valid_from`, `valid_to`, `environment`), `fiscal_transmission_attempts` (`track_id`, `soap_action`, `status_code`, `response_xml_hash`, `created_at`). Habilitar `ENABLE ROW LEVEL SECURITY` y políticas por `organization_id` idénticas a `fiscal_settings`.
- **Referencia normativa:** Resolución DIAN 000165 de 2023 Art. 11, Art. 28, Art. 42; Anexo Técnico FEV 1.9 sec. 11.1 y 13.
- **Dependencias:** Ninguna (raíz del grafo).
- **Complejidad estimada:** Alta (3–4 días).
- **Criterios de aceptación:**
  1. Migración aplica limpia tanto en BD vacía como sobre BD con datos históricos (`ACEPTADO`).
  2. RLS impide lectura/escritura cross-tenant entre `Negocio A` y `Negocio B` sobre las 4 tablas nuevas.
  3. Ningún campo secreto (`software_pin_enc`, `p12_ciphertext`, `passphrase_enc`) se expone en respuestas JSON de API.
- **Pruebas necesarias:** Suite de migraciones sobre BD vacía + datos históricos; tests de aislamiento RLS cross-tenant (`pruebas_multiempresa_concurrencia.mjs` ampliado).
- **Riesgos:** Romper lecturas existentes de `fiscal_settings` o `document_sequences` si se eliminan columnas prematuramente.
- **Estrategia de reversión:** Migración puramente aditiva; rollback consiste en revertir el código que lee las nuevas tablas sin tocar `fiscal_documents` ni `document_sequences` existentes.

### `T-02` — Snapshot fiscal inmutable (`snapshot_json`) al confirmar venta o devolución
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Congelar un `snapshot_json` inmutable en `fiscal_documents` dentro de la misma transacción SQL que confirma la venta o devolución, conteniendo emisor, adquirente, resolución, ítems, tarifas, impuestos, descuentos, totales y medio de pago.
- **Problema detectado:** `backend/src/fiscal/mod.rs` (`build_invoice_from_db` / worker) lee en diferido tablas vivas mutables (`orders`, `order_items`, `customers`, `organizations`, `document_sequences`). Si un producto, cliente o configuración cambia antes del envío o reintento, el XML emitido divergiría de la venta original.
- **Evidencia:** `01-auditoria-general.md` (`F-02`); `backend/src/fiscal/mod.rs:146-410`; `backend/src/routes/sales.rs`; `backend/src/routes/refunds.rs`.
- **Causa raíz:** La cola fiscal solo guardaba `order_id` / `refund_id` y delegaba la reconstrucción al momento de emisión.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_fiscal_snapshot.sql`; `backend/src/fiscal/mod.rs`; `backend/src/routes/sales.rs`; `backend/src/routes/refunds.rs`.
- **Solución propuesta:** Agregar `snapshot_json JSONB NOT NULL` (con default temporal solo para filas históricas previas) y `snapshot_version SMALLINT NOT NULL DEFAULT 1` en `fiscal_documents`. Construir y validar el snapshot dentro de la transacción de venta/devolución antes del `COMMIT`. Hacer que el generador XML y el worker consuman exclusivamente `snapshot_json`.
- **Referencia normativa:** Art. 11 y Art. 64 Resolución DIAN 000165 de 2023 (integridad e inalterabilidad del documento emitido).
- **Dependencias:** `T-01`, `T-03`.
- **Complejidad estimada:** Alta (3 días).
- **Criterios de aceptación:**
  1. Modificar nombre/NIT del cliente o precio/impuesto del producto después de confirmar la venta no altera en un solo byte el XML ni el CUFE generado.
  2. La creación del `fiscal_document` y la venta son atómicas (rollback conjunto ante error).
- **Pruebas necesarias:** Test de integración PostgreSQL que muta cliente, producto y resolución tras confirmar venta y verifica identidad bit a bit del XML/CUFE.
- **Riesgos:** Incremento leve en tamaño de tabla `fiscal_documents` (~3–8 KB/doc).
- **Estrategia de reversión:** Mantener lectura de fallback controlada solo para registros históricos anteriores a la migración.

### `T-03` — Persistir `tax_code` en `order_items` y eliminar restricciones tributarias de `invoice_xml.rs`
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Persistir el código tributario DIAN (`01` IVA, `04` INC, `22` Bolsas/ICL, `ZZ` No aplica) en `order_items` y eliminar los bloqueos artificiales de `invoice_xml.rs` que rechazan IVA `0%`, descuentos, cantidades decimales, impuestos distintos de IVA, emisores no responsables de IVA e IDs de cliente no numéricos.
- **Problema detectado:** `order_items` solo guarda `tax_rate` sin código de tributo; `invoice_xml.rs` rechaza `tax_rate == 0`, solo acepta `01` (IVA), fuerza cantidades enteras y rechaza descuentos y no responsables de IVA (`04-auditoria-matematica.md` reportó `10.356` discrepancias en `10.000` casos).
- **Evidencia:** `01-auditoria-general.md` (`F-06`); `04-auditoria-matematica.md` (`M-01`, `M-02`, `M-04`); `04-diferencias-monetarias.csv`; `backend/src/fiscal/invoice_xml.rs:47-140`.
- **Causa raíz:** Prototipo inicial diseñado solo para IVA positivo entero sin modelar el catálogo de tributos DIAN Tabla 13.2.2.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_order_items_tax_code.sql`; `backend/src/routes/sales.rs`; `backend/src/routes/refunds.rs`; `backend/src/fiscal/invoice_xml.rs`; `backend/src/fiscal/mod.rs`.
- **Solución propuesta:** Agregar `tax_code TEXT NOT NULL DEFAULT '01'` en `order_items` (y `products` si no existe catálogo normalizado) copiándolo en la transacción de venta. Soportar en el motor fiscal: IVA `0%`/`5%`/`19%`, INC (`04`), ICL (`02`), exentos/excluidos, descuentos por línea (`AllowanceCharge`), cantidades `Decimal` (hasta 6 decimales), emisores régimen simple / no responsables (`O-49`), e identificaciones alfanuméricas (pasaporte, CE, PEP/PPT).
- **Referencia normativa:** Anexo Técnico FEV 1.9 Tablas 13.2.2 (Tributos), 13.2.1 (Tipos de identificación) y 13.2.6.1 (Responsabilidades fiscales).
- **Dependencias:** `T-01`.
- **Complejidad estimada:** Alta (3 días).
- **Criterios de aceptación:**
  1. Re-ejecutar `generador_auditoria_matematica.py` (`SEED=20261215`, 10.000 casos) reduciendo a `0` los rechazos por IVA 0%, descuentos, decimales e INC/ICL.
  2. Todos los códigos de tributo DIAN soportados generan `TaxTotal` y `TaxSubtotal` conformes a Tabla 13.2.2.
- **Pruebas necesarias:** Suite completa de `10.000` casos con `generador_auditoria_matematica.py` + unit tests Rust de impuestos mixtos.
- **Riesgos:** Productos históricos sin `tax_code` explícito; mitigar con `DEFAULT '01'` si `tax_rate > 0` y revisión explícita para tasa 0%.
- **Estrategia de reversión:** Columna aditiva con default seguro; no rompe consultas previas.

### `T-04` — Extender `cufe.rs`: `Environment::Production`, CUDE, CUDE eventos y `SoftwareSecurityCode`
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Habilitar `Environment::Production` (`"1"`) fuera de `#[cfg(test)]` en `cufe.rs` e implementar los cálculos oficiales SHA-384 de CUDE (Notas Crédito/Débito y DEE POS, sec. 11.1.4), CUDE de eventos RADIAN/acuses (sec. 11.5) y `SoftwareSecurityCode` (`SHA384(SoftwareID + Pin + NumDoc)`).
- **Problema detectado:** `Environment::Production` está oculto tras `#[cfg(test)]` en `cufe.rs:14`; no existe función para CUDE ni para `SoftwareSecurityCode`.
- **Evidencia:** `01-auditoria-general.md` (`F-07`, `F-08`); `02-matriz-cumplimiento.csv` (`REQ-04`, `REQ-05`, `REQ-06`); `05-comparativa-repositorios.md` (vectores verificados en `alvarojhr/facturacion-dian-api` commit `d155047c`, Apache-2.0).
- **Causa raíz:** Implementación parcial enfocada solo en probar CUFE en ambiente de habilitación (`2`).
- **Archivos afectados:** `backend/src/fiscal/cufe.rs`; `backend/src/fiscal/mod.rs`.
- **Solución propuesta:** Exponer `Environment::Production` y `Environment::Test` sin `#[cfg(test)]`. Implementar `compute_cude(...)` (usando `software_pin` en lugar de `ClTec`), `compute_event_cude(...)` y `compute_software_security_code(software_id, pin, number)` en aritmética entera/decimal exacta sin `f64`, portando los vectores de prueba desde `facturacion-dian-api` y el Anexo Técnico FEV 1.9 sec. 11.1–11.5.
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 11.1.2 (CUFE), 11.1.4 (CUDE), 11.5 (CUDE eventos) y 13.1.1 (`SoftwareSecurityCode`).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Media (1–2 días).
- **Criterios de aceptación:**
  1. `cargo test --offline fiscal::cufe` pasa vector oficial DIAN FEV 1.9 sec. 11.2 para CUFE, vector oficial CUDE NC/ND, vector DEE POS y vector `SoftwareSecurityCode`.
  2. Cero uso de `f32`/`f64` en todo `cufe.rs`.
- **Pruebas necesarias:** Unit tests determinísticos con vectores oficiales DIAN y casos límite de 0 centavos y múltiples tributos (`01`, `04`, `03`).
- **Riesgos:** Confundir `ClTec` (solo FEV) con `Pin` (CUDE NC/ND/POS); mitigar con tipos nuevos (`TechnicalKey` vs `SoftwarePin`).
- **Estrategia de reversión:** Cambio aislado en `cufe.rs` sin impacto en datos persistidos.

### `T-05` — Serializador XML UBL 2.1 completo (FEV `01`, NC `91`, ND `92`) validado contra XSD DIAN 2026
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Construir el generador XML UBL 2.1 completo para `Invoice` (`01`), `CreditNote` (`91`) y `DebitNote` (`92`) cumpliendo las 15 reglas de negocio faltantes detectadas en `05-validacion-xml.md` y validado automáticamente contra los XSD oficiales de `Caja-de-herramientas-FE_V19_v2026.zip`.
- **Problema detectado:** El XML actual de `invoice_xml.rs` pasa el XSD base `UBL-Invoice-2.1.xsd`, pero incumple 15 requisitos obligatorios DIAN FEV 1.9: falta `ext:UBLExtensions` (`sts:DianExtensions` + `InvoiceControl`, `InvoiceSource`, `SoftwareProvider`, `SoftwareSecurityCode`, `AuthorizationProvider`, `QRCode`), falta `cac:PaymentMeans`, faltan datos completos de emisor/adquirente (municipio DANE, departamento, dirección, responsabilidades fiscales, correo), falta identificación del fabricante tecnológico NEXA (Art. 11 num. 18), falta `BillingReference` en NC/ND y no existe generador de `CreditNote` ni `DebitNote`.
- **Evidencia:** `05-validacion-xml.md` (15 incumplimientos de reglas DIAN FEV 1.9); `02-matriz-cumplimiento.csv` (`REQ-01`, `REQ-03`, `REQ-14`, `REQ-17`, `REQ-18`, `REQ-20`); `backend/src/fiscal/invoice_xml.rs`.
- **Causa raíz:** `invoice_xml.rs` fue creado como prueba de concepto de borrador UBL mínimo.
- **Archivos afectados:** `backend/src/fiscal/invoice_xml.rs` (refactorizar en submódulos `ubl/invoice.rs`, `ubl/credit_note.rs`, `ubl/debit_note.rs`, `ubl/extensions.rs`); scripts CI de validación XSD.
- **Solución propuesta:** Implementar serializador estructurado (usando `quick-xml` Writer, resolviendo también `T-26`) con `UBLExtensions` (`sts:DianExtensions` + placeholder limpio para `ds:Signature`), `ProfileExecutionID` dinámico (`1`/`2`), `CustomizationID` (`10`/`20`/`30`), `AccountingSupplierParty` y `AccountingCustomerParty` completos, `PaymentMeans`, `TaxTotal` agrupado por tributo y tarifa, `LegalMonetaryTotal`, `BillingReference` y `DiscrepancyResponse` para NC/ND, `QRCode` oficial (`https://catalogo-vpfe[-hab].dian.gov.co/document/searchqr?documentkey=<CUFE|CUDE>`) y bloque del fabricante NEXA. Añadir prueba de validación XSD en CI contra los 14 esquemas oficiales DIAN 2026.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 11 (incl. num. 18), Art. 12; Anexo Técnico FEV 1.9.
- **Dependencias:** `T-01`, `T-02`, `T-03`, `T-04`, `T-26`.
- **Complejidad estimada:** Muy alta (5–7 días).
- **Criterios de aceptación:**
  1. XML generados para `01`, `91` y `92` pasan validación XSD oficial `UBL-Invoice-2.1.xsd`, `UBL-CreditNote-2.1.xsd` y `UBL-DebitNote-2.1.xsd` con `0` errores.
  2. Cumplen las 15 reglas de negocio DIAN FEV 1.9 verificadas en `05-validacion-xml.md`.
- **Pruebas necesarias:** Tests de validación XSD automáticos en CI + snapshot tests de XML para FEV contado/crédito, NC parcial/total y ND.
- **Riesgos:** Orden estricto de elementos XSD en `xs:sequence` (p. ej. `UBLExtensions` siempre primero, `TaxTotal` antes de `LegalMonetaryTotal`).
- **Estrategia de reversión:** Mantener `POST /v1/fiscal/preview` versionado detrás de feature flag mientras se completa la migración.

### `T-06` — Firma digital `XAdES-EPES` y bóveda cifrada de certificados `.p12`/`.pfx`
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Implementar firma XML `XAdES-EPES` (C14N 1.0, RSA-SHA256, política de firma DIAN v2 con hash SHA-256 verificado contra el PDF oficial) y gestión cifrada de certificados digitales `.p12`/`.pfx` por emisor y ambiente.
- **Problema detectado:** NEXA no tiene ningún mecanismo para cargar, cifrar, validar vigencia o firmar XML con certificados digitales ONAC. Sin firma `XAdES-EPES`, la DIAN rechaza el 100% de los documentos.
- **Evidencia:** `01-auditoria-general.md` (`F-03`, `F-04`); `02-matriz-cumplimiento.csv` (`REQ-07`, `REQ-08`); `05-comparativa-repositorios.md` (`VulnerablePlanet/Dian-Service` `dd59b993` Apache-2.0 `crypto-signer`).
- **Causa raíz:** El módulo de criptografía fiscal aún no había sido iniciado tras retirar MATÍAS.
- **Archivos afectados:** Nuevo módulo `backend/src/fiscal/signer/` (`xades.rs`, `c14n.rs`, `pkcs12.rs`, `vault.rs`); `backend/Cargo.toml`; `backend/src/routes/fiscal.rs`; `frontend/components/configuracion/fiscal-screen.tsx`.
- **Solución propuesta:** Evaluar e incorporar (tras auditoría línea por línea) `c14n.rs` y `xades.rs` de `VulnerablePlanet/Dian-Service` (Apache-2.0), reemplazando el hash de política de firma por el SHA-256 verificado directamente sobre el PDF oficial de Política de Firma DIAN v2. Cifrar `.p12` y passphrase en BD usando AES-256-GCM con llave maestra en variable de entorno (`FISCAL_VAULT_KEY` / KMS), validando cadena X.509, NIT/CN y fecha de expiración al subir el certificado.
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 14 (Política de Firma DIAN v2); Resolución 000165/2023 Art. 11 num. 14.
- **Dependencias:** `T-01`, `T-05`.
- **Complejidad estimada:** Muy alta (5–6 días).
- **Criterios de aceptación:**
  1. XML firmado pasa verificación criptográfica independiente de firma, digests (`Reference` documento, `KeyInfo`, `SignedProperties`) y `SignaturePolicyIdentifier`.
  2. Certificados vencidos o corruptos son rechazados al cargar con mensaje claro; la clave privada nunca se escribe en logs ni disco temporal sin borrado seguro.
- **Pruebas necesarias:** Tests unitarios con certificado PKCS#12 autofirmado de prueba verificando digest C14N y verificación con OpenSSL/xmldsig independiente.
- **Riesgos:** Pequeñas diferencias en canonicalización de namespaces (`xmlns:ext`, `xmlns:sts`) invalidan el digest ante la DIAN.
- **Estrategia de reversión:** Módulo desacoplado; no afecta ventas mientras `emission_mode = DISABLED`.

### `T-07` — Empaquetado ZIP DIAN, cliente SOAP 1.2 WS-Security y parser `ApplicationResponse`
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Implementar el empaquetado ZIP con nomenclatura oficial DIAN, el cliente SOAP 1.2 con encabezado `WS-Security` (firma de `wsa:To` y `wsu:Timestamp`, `BinarySecurityToken`) para `SendTestSetAsync`, `SendBillSync`, `GetStatusZip`, `GetStatus` y `GetNumberingRange`, y el parser estructurado de `ApplicationResponse`.
- **Problema detectado:** No existe transporte HTTP/SOAP hacia los endpoints `vpfe-hab.dian.gov.co` ni `vpfe.dian.gov.co`.
- **Evidencia:** `01-auditoria-general.md` (`F-03`); `02-matriz-cumplimiento.csv` (`REQ-09`, `REQ-10`); `05-comparativa-repositorios.md` (`Dian-Service/crypto-signer/wssec.rs`, `dian-soap-client`, `facturacion-dian-api/response_parser.py`).
- **Causa raíz:** Retiro de MATÍAS sin implementación sustituta del cliente SOAP directo.
- **Archivos afectados:** Nuevo módulo `backend/src/fiscal/dian_client/` (`zip.rs`, `wssec.rs`, `soap.rs`, `response_parser.rs`); `backend/Cargo.toml`.
- **Solución propuesta:** Reutilizar con revisión `wssec.rs` y `dian-soap-client` de `Dian-Service` (Apache-2.0) y portar la lógica de nomenclatura ZIP (`z<NIT10><PPP><AA><Consec8>.zip`) y parseo de `IsValid`, `StatusCode`, `StatusDescription`, `ErrorMessage` y `XmlBase64Bytes` (`ApplicationResponse`) desde `facturacion-dian-api` (Apache-2.0). Configurar timeouts explícitos, TLS estricto y registro de cada intento en `fiscal_transmission_attempts`.
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 12 (Servicios Web SOAP DIAN y WS-Security).
- **Dependencias:** `T-01`, `T-06`.
- **Complejidad estimada:** Alta (4–5 días).
- **Criterios de aceptación:**
  1. Pruebas contra mock SOAP local validan firma `WS-Security`, envoltorio SOAP 1.2 (`application/soap+xml`) y parseo de respuestas aceptadas, rechazadas y con advertencias.
  2. `GetNumberingRange` sincroniza correctamente prefijo, resolución, rango y `ClTec` en ambiente de habilitación.
- **Pruebas necesarias:** Tests con servidor mock SOAP local (éxito, rechazo DIAN con reglas `FAK*`, timeout HTTP, HTTP 500, SOAP Fault).
- **Riesgos:** Desfase de reloj del servidor > 5 min rompe `wsu:Timestamp` (exigir NTP sincronizado).
- **Estrategia de reversión:** Aislado tras interfaz `DianTransport` intercambiable.

### `T-08` — Worker fiscal idempotente con `TrackId` y desbloqueo real por emisor/ambiente
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Eliminar el candado `cfg!(test)` del worker fiscal, activar ejecución real controlada por `fiscal_issuers.emission_mode` (`DISABLED` | `HABILITACION` | `PRODUCCION`), implementar estado de lease `EN_PROCESO` (`SENDING`) con expiración, y garantizar idempotencia consultando `GetStatusZip` por `TrackId` antes de reenviar tras un timeout.
- **Problema detectado:** `backend/src/fiscal/mod.rs:412` deshabilita el worker en producción (`!cfg!(test)`) y devuelve error fijo `disabled_for_migration`. Además, no existe recuperación idempotente si el socket cae después de que la DIAN recibió el documento.
- **Evidencia:** `01-auditoria-general.md` (`F-01`, `F-03`); `backend/src/fiscal/mod.rs:412-490`; `07-pruebas-concurrencia.md`.
- **Causa raíz:** Bloqueo intencional durante el retiro de MATÍAS para evitar fallos en producción.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_fiscal_worker_lease.sql`; `backend/src/fiscal/mod.rs`; `backend/src/main.rs`.
- **Solución propuesta:** Agregar `lease_expires_at`, `track_id`, `dian_status_code`, `dian_status_message` en `fiscal_documents`. En el worker: reclamar lote con `FOR UPDATE SKIP LOCKED` fijando `lease_expires_at = now() + interval '2 minutes'`; si ya existe `track_id`, consultar `GetStatusZip` antes de reenviar; aplicar backoff exponencial solo a errores transitorios (`5xx`/timeout) y marcar `RECHAZADO` definitivo ante errores de negocio DIAN (`StatusCode != 00` con rechazo explícito).
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 12.2 (manejo de `TrackId` y `GetStatusZip`).
- **Dependencias:** `T-01`, `T-02`, `T-07`.
- **Complejidad estimada:** Alta (3–4 días).
- **Criterios de aceptación:**
  1. Simular caída de red tras recepción en mock SOAP resulta en consulta `GetStatusZip` y transición a `ACEPTADO` sin doble envío.
  2. Un negocio en `DISABLED` nunca transmite; uno en `HABILITACION` solo transmite a `vpfe-hab.dian.gov.co`.
- **Pruebas necesarias:** Tests de concurrencia con 2 workers simultáneos sobre el mismo lote (0 envíos duplicados) + test de timeout + recuperación por `TrackId`.
- **Riesgos:** Reenvío duplicado si el lease expira demasiado rápido; mitigar con lease ≥ 120s y chequeo obligatorio de `track_id`.
- **Estrategia de reversión:** Poner `emission_mode = DISABLED` por organización o variable global `FISCAL_WORKER_ENABLED=false`.

### `T-09` — Conservación documental íntegra, `AttachedDocument` y entrega al adquirente
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Almacenar de forma íntegra y verificable (con SHA-256) el XML firmado, el `ApplicationResponse` DIAN, el `AttachedDocument` UBL 2.1 oficial y el PDF de representación gráfica, e implementar el envío por correo electrónico al adquirente de manera desacoplada y reintentable.
- **Problema detectado:** `fiscal_documents` no persiste artefactos fiscales ni genera `AttachedDocument` ni entrega al comprador; esto incumple conservación legal de 5 años (Art. 632 E.T.) y entrega electrónica obligatoria.
- **Evidencia:** `02-matriz-cumplimiento.csv` (`REQ-22`, `REQ-24`); `02-requisitos-dian.md` sec. 3.10 y 3.11.
- **Causa raíz:** Módulo de almacenamiento y distribución documental no construido aún.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_fiscal_artifacts.sql`; `backend/src/fiscal/attached_document.rs`; `backend/src/fiscal/storage.rs`; `backend/src/fiscal/delivery.rs`; `backend/src/routes/fiscal.rs`.
- **Solución propuesta:** Crear tabla `fiscal_artifacts` (`fiscal_document_id`, `kind`: `SIGNED_XML`/`APPLICATION_RESPONSE`/`ATTACHED_DOCUMENT`/`PDF`, `storage_key`, `sha256`, `byte_size`) respaldada por almacenamiento de objetos (S3/R2/MinIO con retención) y cola `fiscal_deliveries` para envío SMTP/API de ZIP (`AttachedDocument` + PDF) al correo del adquirente sin bloquear la caja.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 35, Art. 64; Art. 632 Estatuto Tributario; Anexo Técnico FEV 1.9 sec. 11.4 (`AttachedDocument`).
- **Dependencias:** `T-05`, `T-07`, `T-08`, `T-19` (PDF).
- **Complejidad estimada:** Alta (4 días).
- **Criterios de aceptación:**
  1. Tras `ACEPTADO`, existen los 4 artefactos con hash SHA-256 verificable y descarga autorizada solo para la organización propietaria (RLS).
  2. `AttachedDocument` pasa validación contra `UBL-AttachedDocument-2.1.xsd`.
- **Pruebas necesarias:** Validación XSD de `AttachedDocument` + test de integridad SHA-256 + test de reintento de correo ante fallo SMTP.
- **Riesgos:** Crecimiento de almacenamiento en disco local si no se usa object storage; exigir S3/compatible desde el inicio.
- **Estrategia de reversión:** Tabla aditiva; la entrega por correo puede pausarse independientemente de la emisión DIAN.

### `T-10` — Cierre jurídico SaaS y Set de Pruebas oficial DIAN con emisor piloto
- **Prioridad:** `P0` (Bloqueante) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN + Legal | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Obtener concepto jurídico formal sobre el modelo SaaS multiempresa y custodia de certificados `.p12` (Concepto DIAN 013246/2025 vs. Art. 616-4 E.T.) y ejecutar el Set de Pruebas oficial de habilitación FEV (8 FEV + 1 ND + 1 NC) en el portal DIAN con 1 emisor piloto real/autorizado hasta obtener estado `Habilitado`.
- **Problema detectado:** Sin habilitación oficial verificada en el portal DIAN ni claridad jurídica sobre la figura contractual (software adquirido vs. proveedor tecnológico), NEXA no puede operar comercialmente.
- **Evidencia:** `02-requisitos-dian.md` sec. 4 (Investigación SaaS); `02-matriz-cumplimiento.csv` (`REQ-25`); `11-PLAN-HABILITACION-DIAN.md` Etapa 4.
- **Causa raíz:** Prerrequisito regulatorio y operativo externo al código.
- **Archivos afectados:** Documentación legal/contractual y evidencia de habilitación en `docs/auditoria/fiscal-gemini/` (sin datos sensibles).
- **Solución propuesta:** Contratar concepto de abogado tributarista colombiano evaluando Términos de Servicio y arquitectura de firma/custodia `.p12`. Con el bloque `T-01`..`T-09` completo, registrar NEXA como software en MUISCA para el emisor piloto, obtener `TestSetId` y transmitir el set mínimo (8 FEV + 1 ND + 1 NC) vía `SendTestSetAsync` + `GetStatusZip` guardando acuses oficiales.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 28 y Art. 55; Concepto DIAN 013246 de 2025; Art. 616-4 E.T.
- **Dependencias:** `T-01`..`T-09`, `T-11`, `T-12`, `T-13`, `T-14`, `T-15`, `T-16`, `T-17`, `T-18`.
- **Complejidad estimada:** Media-Alta (dependiente de trámites externos y abogado).
- **Criterios de aceptación:**
  1. Concepto jurídico firmado que valida el modelo contractual y técnico de firma.
  2. Evidencia oficial de estado `Habilitado` en DIAN para el emisor piloto (10/10 documentos aceptados).
- **Pruebas necesarias:** Validación extremo a extremo en ambiente oficial `vpfe-hab.dian.gov.co`.
- **Riesgos:** Si el concepto jurídico restringe la custodia centralizada de `.p12`, deberá implementarse agente firmador local o HSM por cliente antes de escalar a múltiples empresas.
- **Estrategia de reversión:** Mantener emisión bloqueada (`DISABLED`) para clientes hasta cumplir ambos criterios.

---

## BLOQUE P1 — ALTA PRIORIDAD NORMATIVA, MATEMÁTICA Y UX (`T-11` a `T-21`)

### `T-11` — Corregir `compute_missing_fiscal` en `customers.rs` según Resolución 000202 de 2025
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN (Res. 202/2025) | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Modificar `compute_missing_fiscal` para no marcar como incompleto fiscalmente a un cliente por carecer de `city_code` o `billing_address`.
- **Problema detectado:** `backend/src/routes/customers.rs:51-77` exige `city_code` y `billing_address` al adquirente, contradiciendo la Resolución DIAN 000202 de 2025 (Art. 3 que modificó el Art. 69 de la Res. 000165/2023), la cual prohíbe exigir requisitos adicionales a nombre/razón social, tipo/número de identificación y correo electrónico.
- **Evidencia:** `01-auditoria-general.md` (`F-11`); `02-matriz-cumplimiento.csv` (`REQ-15`); `backend/src/routes/customers.rs:51-77`.
- **Causa raíz:** Validación implementada antes de la reforma de la Resolución 000202 de 2025.
- **Archivos afectados:** `backend/src/routes/customers.rs`; `frontend/components/clientes/` (etiquetas opcionales).
- **Solución propuesta:** Limitar los campos fiscales obligatorios del adquirente a `name` (o razón social), `id_type`, `id_number` (o consumidor final `222222222222` cuando corresponda) y `email` (solo si solicita envío por correo). Mantener `city_code` y `billing_address` como opcionales.
- **Referencia normativa:** Resolución DIAN 000202 de 2025 Art. 3 (modifica Art. 69 Res. 000165/2023).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:**
  1. Un cliente con solo nombre, tipo/número de documento y correo pasa `compute_missing_fiscal` con lista vacía (`[]`).
  2. La UI permite guardar y facturar al cliente sin pedir dirección ni municipio.
- **Pruebas necesarias:** Unit tests en `customers.rs` + prueba E2E de creación de cliente mínimo.
- **Riesgos:** Ninguno; reduce fricción en caja y alinea con la norma vigente.
- **Estrategia de reversión:** Revertir commit único en `customers.rs`.

### `T-12` — Eliminar exigencia de `resolution_number` para Notas Crédito
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Permitir la generación y encolado de Notas Crédito (`91`) sin exigir un número de resolución DIAN (`resolution_number`).
- **Problema detectado:** `backend/src/fiscal/mod.rs:294-297` bloquea la generación de Notas Crédito si la secuencia no tiene `resolution_number`, cuando en la DIAN las Notas Crédito y Notas Débito utilizan numeración interna libre del facturador (no requieren resolución de autorización de numeración).
- **Evidencia:** `01-auditoria-general.md` (`F-10`); `02-matriz-cumplimiento.csv` (`REQ-19`); `backend/src/fiscal/mod.rs:294-297`.
- **Causa raíz:** Reutilización de la misma validación de resolución de FEV para todos los tipos de documento.
- **Archivos afectados:** `backend/src/fiscal/mod.rs`; `backend/src/routes/fiscal.rs`; `frontend/components/configuracion/fiscal-screen.tsx`.
- **Solución propuesta:** Condicionar la obligatoriedad de `resolution_number` y `technical_key` únicamente a `FEV (01)` y `DEE POS (20)` (y contingencia `03`/`04`). Para `NC (91)`, `ND (92)` y `Nota de Ajuste POS (94)` exigir solo prefijo y consecutivo interno único.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 42; Anexo Técnico FEV 1.9 sec. 13.
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:**
  1. Una devolución genera borrador/documento de Nota Crédito sin `resolution_number` configurado.
  2. FEV sin `resolution_number` continúa siendo rechazada.
- **Pruebas necesarias:** Test en `backend/src/fiscal/db_tests.rs` de encolado de devolución sin resolución.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir condición en `fiscal/mod.rs`.

### `T-13` — Corregir zona horaria UTC → `America/Bogota` (`-05:00`) en fechas fiscales y vigencia de resoluciones
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Reemplazar el uso de fecha/hora UTC por hora oficial colombiana (`America/Bogota`, `UTC-5`) en `ref_date` de emisión/notas y en la validación `valid_until` de `sequences.rs`.
- **Problema detectado:** `backend/src/fiscal/mod.rs:354` calcula `ref_date` en UTC y `backend/src/routes/sequences.rs:60` compara `valid_until` contra `Utc::now().date_naive()`. Entre las 19:00 y 23:59 hora Colombia, NEXA marca el día siguiente (rechazando resoluciones que vencen ese día y generando `IssueDate` futura rechazada por regla DIAN).
- **Evidencia:** `01-auditoria-general.md` (`F-09`); `02-matriz-cumplimiento.csv` (`REQ-11`, `REQ-19`); `backend/src/fiscal/mod.rs:354`; `backend/src/routes/sequences.rs:60`.
- **Causa raíz:** Uso directo de `chrono::Utc::now()` sin conversión a `FixedOffset::west_opt(5 * 3600)` (`America/Bogota`).
- **Archivos afectados:** `backend/src/fiscal/mod.rs`; `backend/src/routes/sequences.rs`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** Crear helper central `colombia_now()` usando `FixedOffset::west_opt(5 * 3600)` (Colombia no tiene horario de verano) y usarlo en `IssueDate`, `IssueTime` (`HH:MM:SS-05:00`), `ref_date` y chequeos de vigencia `valid_from`/`valid_until` (y en SQL `AT TIME ZONE 'America/Bogota'`).
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 11.1.2 (formato `IssueTime` con `-05:00` y fecha oficial de Colombia).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:**
  1. Una venta a las `2026-12-16 23:30:00 -05:00` (`2026-12-17 04:30:00 UTC`) emite `IssueDate = 2026-12-16` e `IssueTime = 23:30:00-05:00`.
  2. Una resolución con `valid_until = 2026-12-16` sigue válida a las `23:30 -05:00`.
- **Pruebas necesarias:** Unit tests con timestamps fijos en ventana `00:00–04:59 UTC` (`19:00–23:59 COT`).
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir helper de zona horaria.

### `T-14` — Separar `FEV (01)` vs. `DEE POS (20)` en caja, secuencias y `fiscal_documents`; no auto-crear secuencias fiscales
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Distinguir explícitamente Factura Electrónica de Venta (`01`), Documento Equivalente Electrónico POS (`20`) y comprobante interno no fiscal en caja, `document_sequences` y `fiscal_documents`, y eliminar la auto-creación silenciosa de secuencias sin resolución DIAN en `sequences.rs:43-53`.
- **Problema detectado:** Actualmente todas las ventas usan un único flujo/secuencia sin distinguir FEV de DEE POS, y `sequences.rs:43-53` crea automáticamente una secuencia nueva si no existe, permitiendo emitir números fiscales sin resolución autorizada.
- **Evidencia:** `01-auditoria-general.md` (`F-05`, `F-12`); `02-matriz-cumplimiento.csv` (`REQ-11`, `REQ-12`); `backend/src/routes/sequences.rs:43-53`.
- **Causa raíz:** Diseño heredado de POS interno previo a la separación normativa DIAN entre FEV y DEE POS.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_separate_fev_pos.sql`; `backend/src/routes/sequences.rs`; `backend/src/routes/sales.rs`; `backend/src/fiscal/mod.rs`; `frontend/components/pos/checkout-dialog.tsx`.
- **Solución propuesta:** Tipar `document_type` en `document_sequences` y `fiscal_documents` (`FEV_01`, `DEE_POS_20`, `NC_91`, `ND_92`, `NA_POS_94`, `INTERNAL_RECEIPT`). En `sequences.rs`, exigir existencia explícita de resolución activa para tipos fiscales (`FEV_01`, `DEE_POS_20`) y devolver error HTTP 422 accionable si no existe (solo permitir auto-creación para `INTERNAL_RECEIPT` cuando emisión fiscal esté apagada).
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 19, Art. 20 y Art. 42.
- **Dependencias:** `T-01`.
- **Complejidad estimada:** Media-Alta (2–3 días).
- **Criterios de aceptación:**
  1. Intentar emitir `FEV_01` sin resolución configurada falla con error claro y no crea fila en `document_sequences`.
  2. La caja permite elegir explícitamente entre `FEV` y `DEE POS` según configuración de sede.
- **Pruebas necesarias:** Tests de integración en `sales.rs` y `sequences.rs` + pruebas de concurrencia con prefijos separados.
- **Riesgos:** Sedes en modo no fiscal podrían fallar si no se mantiene `INTERNAL_RECEIPT` como fallback explícito.
- **Estrategia de reversión:** Mantener `INTERNAL_RECEIPT` activo cuando `emission_mode = DISABLED`.

### `T-15` — Corregir cálculo de impuestos en devoluciones parciales (`refunds.rs`)
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Calidad tributaria | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Recalcular el impuesto de cada línea devuelta en `backend/src/routes/refunds.rs:256-263` aplicando `round_half_even(refund_line_total * tax_rate)` en lugar de prorratear por fracción del impuesto ya redondeado de la línea original.
- **Problema detectado:** La auditoría matemática (`04-auditoria-matematica.md`, `M-03`) encontró **733 divergencias** (hasta `$0.01` por línea y acumulables en devoluciones parciales sucesivas) al prorratear el impuesto ya redondeado en `refunds.rs:256-263`.
- **Evidencia:** `04-auditoria-matematica.md` (`M-03`, caso mínimo documentado); `04-diferencias-monetarias.csv`; `backend/src/routes/refunds.rs:256-263`.
- **Causa raíz:** Prorrateo secuencial `item_tax * (refund_qty / orig_qty)` sobre valor ya redondeado en vez de calcular sobre la base gravable devuelta, más truncamiento/redondeo inconsistente en última devolución.
- **Archivos afectados:** `backend/src/routes/refunds.rs`.
- **Solución propuesta:** Calcular `refund_tax = round_half_even(refund_line_subtotal * tax_rate)` para devoluciones parciales y, cuando la suma acumulada de cantidades devueltas iguale la cantidad original de la línea, ajustar exactamente al remanente `original_tax - already_refunded_tax` para garantizar cierre exacto a `$0.00`.
- **Referencia normativa:** Anexo Técnico FEV 1.9 reglas de Nota Crédito (`91`) y coherencia contable/tributaria.
- **Dependencias:** `T-16`.
- **Complejidad estimada:** Baja (1 día).
- **Criterios de aceptación:**
  1. `generador_auditoria_matematica.py` (`SEED=20261215`) reporta `0` divergencias en devoluciones parciales y totales.
  2. La suma de N devoluciones parciales que completan el 100% de una factura iguala exactamente el subtotal, impuesto y total original.
- **Pruebas necesarias:** Unit tests en `refunds.rs` (devolución parcial 1/3 + 1/3 + 1/3, tarifa 19%, 5%, 0%) + re-ejecución de `generador_auditoria_matematica.py`.
- **Riesgos:** Diferencia de `$0.01` respecto a devoluciones históricas ya cerradas (solo aplica a nuevas devoluciones).
- **Estrategia de reversión:** Revertir función de cálculo en `refunds.rs`.

### `T-16` — Aplicar `money()` a `PromoKind::Fijo`, unificar redondeo `HALF_EVEN` y validar tolerancia DIAN `≤ $2.00`
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN (FEV 1.9) | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Aplicar redondeo monetario `money()` a `PromoKind::Fijo` en `pricing.rs:341,431`, estandarizar el redondeo fiscal a `MidpointNearestEven` (`ROUND_HALF_EVEN`) conforme a DIAN FEV 1.9 y agregar verificación de tolerancia `≤ $2.00` por grupo tributario.
- **Problema detectado:** `PromoKind::Fijo` omitía `money()` (generando sub-centavos en descuentos fijos) y existía mezcla de estrategias de redondeo (`HalfUp` vs `HalfEven`) frente a la regla DIAN FEV 1.9 sec. 13.3 (`MidpointNearestEven`).
- **Evidencia:** `04-auditoria-matematica.md` (`M-02`, `M-04`); `backend/src/pricing.rs:341,431`.
- **Causa raíz:** Omisión de la llamada `money()` en el brazo `PromoKind::Fijo` y falta de política única de redondeo fiscal.
- **Archivos afectados:** `backend/src/pricing.rs`; `backend/src/fiscal/mod.rs`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** Envolver `PromoKind::Fijo` en `money()`, usar `Decimal::round_dp_with_strategy(2, RoundingStrategy::MidpointNearestEven)` en el motor fiscal y agregar aserción previa a la emisión que verifique `|sum(line_tax) - group_base * rate| <= 2.00` por grupo tributario.
- **Referencia normativa:** Anexo Técnico FEV 1.9 sec. 13.3 (reglas de redondeo y tolerancia de `$2.00` en `TaxTotal`).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja-Media (1 día).
- **Criterios de aceptación:**
  1. Ninguna promoción fija produce más de 2 decimales.
  2. 10.000 casos de `generador_auditoria_matematica.py` verifican 0 errores de redondeo fuera de tolerancia DIAN.
- **Pruebas necesarias:** Unit tests en `pricing.rs` (casos `.005`, `.015`, `.025`, `PromoKind::Fijo`) + suite matemática de 10.000 casos.
- **Riesgos:** Cambio de `$0.01` en empates `.xx5` respecto a ventas previas; documentar en changelog.
- **Estrategia de reversión:** Revertir estrategia de redondeo en `pricing.rs`.

### `T-17` — Conciliar `orders.tip_amount` e ítems con `line_total = 0` entre caja y motor fiscal
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Calidad tributaria | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Conciliar las propinas voluntarias (`orders.tip_amount`) y los ítems bonificados/gratuitos (`line_total = 0`) entre `payments`, `orders` y el XML fiscal en `backend/src/fiscal/mod.rs:162,402`.
- **Problema detectado:** `fiscal/mod.rs` ignora `tip_amount` (provocando descuadre entre total cobrado en caja y `PayableAmount` sin explicarlo) y falla o descuadra cuando un ítem tiene `line_total = 0` (p. ej. combo/muestra gratis con descuento 100%).
- **Evidencia:** `01-auditoria-general.md` (`F-06`); `04-auditoria-matematica.md` (`M-01`, `M-04`); `backend/src/fiscal/mod.rs:162,402`.
- **Causa raíz:** Ausencia de reglas explícitas para propinas voluntarias (que no son ingreso gravado del comercio según doctrina DIAN, sino valor no gravado / `PrepaidPayment` o concepto separado fuera de `LineExtensionAmount`) y para ítems muestra/regalo (`PricingReference` UBL 2.1).
- **Archivos afectados:** `backend/src/fiscal/mod.rs`; `backend/src/fiscal/invoice_xml.rs`; `backend/src/routes/sales.rs`.
- **Solución propuesta:** Excluir `tip_amount` de `LineExtensionAmount` y `TaxExclusiveAmount`, registrándolo explícitamente en la conciliación de caja (`total_cobrado = payable_amount + tip_amount`) y en nota informativa si aplica; para ítems con `line_total = 0`, emitir `FreeOfChargeIndicator = true` con `PricingReference` (`PriceTypeCode = 01` o `03`) según Anexo Técnico FEV 1.9.
- **Referencia normativa:** Anexo Técnico FEV 1.9 (ítems gratuitos `PricingReference`) y doctrina DIAN sobre propina voluntaria en restaurantes.
- **Dependencias:** `T-03`, `T-05`.
- **Complejidad estimada:** Media (1–2 días).
- **Criterios de aceptación:**
  1. Una venta con propina voluntaria genera XML válido cuyo `PayableAmount` excluye la propina y cuadra exactamente con `payments - tip_amount`.
  2. Una venta con ítem gratuito (`$0`) genera XML válido contra XSD DIAN sin error de validación.
- **Pruebas necesarias:** Tests de integración con propina + ítems gratuitos + validación XSD.
- **Riesgos:** Confusión visual en caja si no se muestra claramente "Total factura" vs "Propina voluntaria" vs "Total pagado".
- **Estrategia de reversión:** Revertir cambios en `fiscal/mod.rs` e `invoice_xml.rs`.

### `T-18` — Impedir huecos en consecutivos fiscales en `sales::void_tx` e implementar contingencias DIAN (`03`/`04`)
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Normativo DIAN | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Impedir que la anulación de una venta (`sales::void_tx`) destruya o deje huérfano un consecutivo fiscal ya asignado (obligando a emitir Nota Crédito si ya fue facturado) e implementar los flujos de contingencia DIAN tipo `03` (contingencia facturador) y `04` (contingencia DIAN).
- **Problema detectado:** `sales::void_tx` permite anular una venta después de consumir consecutivo sin emitir Nota Crédito ni documentar contingencia, violando la consecutividad obligatoria DIAN; además no existen códigos de contingencia `03`/`04` ni reenvío dentro de 48 horas tras restablecimiento.
- **Evidencia:** `01-auditoria-general.md` (`F-13`); `02-matriz-cumplimiento.csv` (`REQ-23`); `07-pruebas-concurrencia.md`.
- **Causa raíz:** Flujo de anulación pensado para recibos internos de POS sin restricciones fiscales.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_fiscal_contingency.sql`; `backend/src/routes/sales.rs`; `backend/src/fiscal/mod.rs`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** Bloquear `void_tx` sobre órdenes con `fiscal_document` en estado `ACEPTADO` o `EN_PROCESO` (redirigir a flujo de Nota Crédito por anulación, `ResponseCode = 2`). Añadir tabla/estado de contingencia (`03` talonario/contingencia facturador con resolución especial y `04` contingencia DIAN cuando `vpfe.dian.gov.co` no responda tras reintentos) con encolado automático para transmisión posterior en < 48h.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 32 y Art. 37 (inconvenientes tecnológicos y contingencia tipo `03`/`04`).
- **Dependencias:** `T-01`, `T-05`, `T-08`, `T-14`.
- **Complejidad estimada:** Alta (3 días).
- **Criterios de aceptación:**
  1. `void_tx` devuelve `409 Conflict` con instrucción de emitir Nota Crédito si la venta tiene documento fiscal emitido o en tránsito.
  2. Ante caída simulada del endpoint DIAN, el sistema registra contingencia tipo `04` y transmite automáticamente al restablecerse.
- **Pruebas necesarias:** Tests de integración de `void_tx` sobre venta fiscal + test de caída/restablecimiento de mock SOAP.
- **Riesgos:** Usuarios de caja intentando "anular" ventas ya facturadas; explicar claramente en UI el uso de Nota Crédito.
- **Estrategia de reversión:** Feature flag `FISCAL_CONTINGENCY_ENABLED` para contingencia; el bloqueo de `void_tx` solo aplica a ventas con documento fiscal emitido.

### `T-19` — Motor DEE POS v1.0 (Caja v1.3, tipo `20`, Nota de Ajuste `94`) y representación gráfica PDF/tirilla fiscal
- **Prioridad:** `P1` (Alta) | **Tipo:** Funcionalidad pendiente | **Clasificación:** Normativo DIAN | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Implementar el generador XML para Documento Equivalente Electrónico POS (`InvoiceTypeCode = 20`, `CustomizationID = 20`, CUDE, bloque `FabricanteSoftware`, `BeneficiosComprador`, `PuntoVenta`, regla `DEAN02` pago de contado) y Nota de Ajuste POS (`94`), junto con la representación gráfica oficial (PDF carta y tirilla térmica 80mm con QR DIAN, CUFE/CUDE, resolución y datos del fabricante NEXA).
- **Problema detectado:** NEXA es un sistema POS pero carece por completo de soporte para DEE POS v1.0 y de representación gráfica fiscal con QR y leyenda normativa.
- **Evidencia:** `02-matriz-cumplimiento.csv` (`REQ-02`, `REQ-19`, `REQ-21`); `02-requisitos-dian.md` sec. 3.2 y 3.9; `05-comparativa-repositorios.md` (reglas `DEAN02` y estructura en `facturacion-dian-api`).
- **Causa raíz:** Enfoque inicial limitado a borrador `Invoice 01` sin módulo POS ni generador PDF/tirilla.
- **Archivos afectados:** `backend/src/fiscal/ubl/pos_dee.rs`; `backend/src/fiscal/ubl/pos_adjustment.rs`; `backend/src/fiscal/pdf.rs`; `frontend/components/pos/` (impresión tirilla fiscal).
- **Solución propuesta:** Implementar serializador DEE POS v1.0 y Nota de Ajuste `94` conforme a la Caja de Herramientas DEE v1.3, validando que `PaymentMeans` sea contado (`ID = 1`, regla `DEAN02`) y usando CUDE (`T-04`). Implementar generador PDF/HTML imprimible con QR oficial, CUFE/CUDE, fecha/hora de validación DIAN, rango de resolución y datos del fabricante NEXA.
- **Referencia normativa:** Resolución DIAN 000165/2023 Art. 19, Art. 20, Art. 35; Anexo Técnico DEE v1.0 (Caja v1.3).
- **Dependencias:** `T-04`, `T-05`, `T-06`, `T-14`.
- **Complejidad estimada:** Muy alta (5–6 días).
- **Criterios de aceptación:**
  1. XML de DEE POS (`20`) y Nota de Ajuste (`94`) validan con `0` errores contra los XSD oficiales de Caja de Herramientas DEE v1.3.
  2. PDF y tirilla 80mm renderizan QR escaneable apuntando a `catalogo-vpfe[-hab].dian.gov.co`, CUFE/CUDE completo y datos obligatorios de Art. 11/20.
- **Pruebas necesarias:** Validación XSD DEE v1.3 en CI + tests de generación PDF/QR + prueba visual de impresión 80mm.
- **Riesgos:** Regla `DEAN02` rechaza DEE POS si el pago es a crédito (en ese caso forzar `FEV 01`).
- **Estrategia de reversión:** Mantener `DEE_POS_20` deshabilitado por sede hasta superar su Set de Pruebas específico.

### `T-20` — Corregir 4 defectos funcionales/UX críticos en `fiscal-screen.tsx` y preview (`UX-01`, `UX-03`, `UX-04`, `M-05`)
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Calidad UX / Integridad | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Corregir cuatro errores confirmados en Playwright y auditoría matemática: (1) desaparición inmediata de `"Guardado."` por remount del `key` en `fiscal-screen.tsx:73`, (2) `Rango hasta = 0` interpretado como `null` borrando el límite silenciosamente (`UX-04`), (3) parseo incorrecto de `unit_cents` con >2 decimales (`"200.842" -> $208.42`, `M-05`), y (4) mensaje técnico opaco `"validation: Revisar emisor y producto"` (`UX-03`).
- **Problema detectado:** Los usuarios no ven confirmación al guardar, pueden borrar el rango autorizado por accidente poniendo `0`, un precio con 3 decimales cambia de magnitud 10x silenciosamente y los errores del borrador no indican qué campo falló.
- **Evidencia:** `06-pruebas-playwright.md` (`UX-01`, `UX-03`, `UX-04`, capturas `03-borrador-xml-generado.png` y `04-validacion-rango-cero.png`); `04-auditoria-matematica.md` (`M-05`); `frontend/components/configuracion/fiscal-screen.tsx:73,167,295-320`.
- **Causa raíz:** `key` ligado al estado refrescado provoca remount completo; `Number(rangeTo) || null` trata `0` como falsy; parser decimal concatena dígitos sin truncar/validar a 2 decimales; backend agrupa errores sin detalle por campo.
- **Archivos afectados:** `frontend/components/configuracion/fiscal-screen.tsx`; `backend/src/routes/fiscal.rs`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** (1) Usar `key={activeBranchId}` estable y toast/estado persistente de `"Guardado."` (≥ 4s). (2) Validar explícitamente `range_to >= range_from && range_to > 0` tanto en cliente como en backend devolviendo HTTP 422 si es `<= 0`. (3) Parsear montos con validación estricta `^\d+([.,]\d{1,2})?$` sin concatenar dígitos extra. (4) Devolver `field_errors` estructurados desde `POST /v1/fiscal/preview` y renderizarlos en español claro junto a cada campo.
- **Referencia normativa:** N/A (Integridad operativa y UX).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Media (1–2 días).
- **Criterios de aceptación:**
  1. Tras guardar configuración, `"Guardado."` permanece visible ≥ 4 segundos.
  2. Ingresar `Rango hasta = 0` muestra error en rojo y bloquea el envío (`422` en API).
  3. Ingresar `"200.842"` muestra error de validación o redondea correctamente a `$200.84`, nunca `$208.42`.
  4. Errores de preview muestran el campo exacto y la corrección requerida.
- **Pruebas necesarias:** Tests unitarios de parser monetario TS + pruebas Playwright E2E sobre los 4 escenarios.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir cambios en `fiscal-screen.tsx` y `routes/fiscal.rs`.

### `T-21` — Corregir enlace `"Revisar datos del negocio →"` (`UX-02`)
- **Prioridad:** `P1` (Alta) | **Tipo:** Error real | **Clasificación:** Calidad UX | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Hacer que el enlace `"Revisar datos del negocio →"` navegue a `/configuracion/negocio?tab=negocio` y que `settings-screen.tsx` lea el query param `?tab=` para activar directamente la pestaña de datos tributarios del negocio.
- **Problema detectado:** Actualmente el enlace lleva a `/configuracion/negocio` sin parámetro, abriendo siempre la pestaña `"Sedes"` y desorientando al usuario que intenta completar su NIT/DV.
- **Evidencia:** `06-pruebas-playwright.md` (`UX-02`, captura `01-negocio-tributario.png`); `frontend/components/configuracion/fiscal-screen.tsx`; `frontend/components/configuracion/settings-screen.tsx`.
- **Causa raíz:** `settings-screen.tsx` inicializa el tab activo en `"sedes"` sin inspeccionar `useSearchParams()`.
- **Archivos afectados:** `frontend/components/configuracion/fiscal-screen.tsx`; `frontend/components/configuracion/settings-screen.tsx`.
- **Solución propuesta:** Actualizar `href="/configuracion/negocio?tab=negocio"` y leer `searchParams.get("tab")` en `settings-screen.tsx` validando contra la lista blanca de tabs (`sedes`, `negocio`, etc.).
- **Referencia normativa:** N/A (Calidad UX).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.25 día).
- **Criterios de aceptación:** Hacer clic en `"Revisar datos del negocio →"` abre directamente la pestaña `"Negocio"` con el formulario de NIT y dígito de verificación visible.
- **Pruebas necesarias:** Prueba Playwright E2E de navegación desde `/configuracion/facturacion` hasta el campo NIT.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir 2 archivos frontend.

---

## BLOQUE P2 — PRIORIDAD MEDIA (SEGURIDAD, RENDIMIENTO, PRECISIÓN Y UX) (`T-22` a `T-28`)

### `T-22` — Evitar polling innecesario de 2 minutos en `useOrderFiscal` cuando emisión está desactivada
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Rendimiento / UX | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Detener el polling automático cada 4 segundos durante 2 minutos (30 solicitudes HTTP por venta) en `useOrderFiscal` cuando la sede tenga la emisión fiscal desactivada o el documento esté en estado terminal (`DESACTIVADO`, `ACEPTADO`, `RECHAZADO`).
- **Problema detectado:** Cada venta en caja dispara hasta 30 peticiones `GET /v1/fiscal/documents?order_id=...` inútiles aun cuando la sede no tiene emisión activa, saturando el backend y activando límites de `tower_governor`.
- **Evidencia:** `01-auditoria-general.md` (`F-15`); `frontend/lib/api/` (`useOrderFiscal`).
- **Causa raíz:** El hook hace polling por tiempo fijo sin inspeccionar `fiscalEnabled` ni estados terminales.
- **Archivos afectados:** `frontend/lib/api/fiscal.ts` (o hook `useOrderFiscal`); `frontend/components/pos/`.
- **Solución propuesta:** Pasar `enabled: Boolean(orderId && fiscalEnabled)` al hook y detener `refetchInterval` inmediatamente si `status` es terminal o `404` cuando no aplica emisión.
- **Referencia normativa:** N/A (Rendimiento y estabilidad).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:** Con emisión desactivada, confirmar una venta genera `0` peticiones de polling fiscal.
- **Pruebas necesarias:** Test unitario del hook o verificación de red en Playwright.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir condición en `useOrderFiscal`.

### `T-23` — Corregir etiqueta `"DEVOLUCION"` → `"NOTA_CREDITO"` en UI y tipos TypeScript
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Calidad UX | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Corregir la etiqueta y tipo de documento fiscal de devolución (`"DEVOLUCION"`) por `"NOTA_CREDITO"` (`Nota crédito`) en `fiscal-screen.tsx:386` y `frontend/lib/api/types.ts:2361`.
- **Problema detectado:** Inconsistencia terminológica entre el backend/DIAN (`NOTA_CREDITO` / `91`) y la pantalla fiscal que muestra `"DEVOLUCION"`.
- **Evidencia:** `01-auditoria-general.md` (`F-16`); `frontend/components/configuracion/fiscal-screen.tsx:386`; `frontend/lib/api/types.ts:2361`.
- **Causa raíz:** Mapeo textual heredado del flujo interno de devoluciones.
- **Archivos afectados:** `frontend/components/configuracion/fiscal-screen.tsx`; `frontend/lib/api/types.ts`.
- **Solución propuesta:** Unificar el enum a `NOTA_CREDITO` (con etiqueta visible `"Nota crédito"`) y mapear de forma retrocompatible solo si llegan registros históricos antiguos.
- **Referencia normativa:** Anexo Técnico FEV 1.9 (`91` Nota Crédito).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.25 día).
- **Criterios de aceptación:** `npx tsc --noEmit` limpio y la UI muestra `"Nota crédito"` en todos los listados y filtros fiscales.
- **Pruebas necesarias:** Verificación TypeScript + test de renderizado de tabla fiscal.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir 2 archivos frontend.

### `T-24` — Restringir `POST /v1/fiscal/test` a `scope.is_admin()` y crear rol BD `nexa_worker` para `private.fiscal_claim_due`
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Seguridad multiempresa | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Corregir los 2 hallazgos de seguridad RBAC confirmados en `07-postgresql-multiempresa.md`: (1) restringir `POST /v1/fiscal/test` a `scope.is_admin()` (o eliminarlo si ya no aporta valor) ya que hoy responde `200 OK` a cajeros y empleados sin permisos; (2) revocar `EXECUTE` del rol `authenticated` sobre `private.fiscal_claim_due` y concederlo únicamente a un rol dedicado `nexa_worker`.
- **Problema detectado:** Cualquier usuario autenticado (`cajero`, `empleado`) puede invocar `POST /v1/fiscal/test` (`PERM-01`: 2 fallos reales en la matriz de 54 pruebas RBAC), y la función `SECURITY DEFINER` `private.fiscal_claim_due` tiene privilegio `EXECUTE` abierto al rol `authenticated`.
- **Evidencia:** `01-auditoria-general.md` (`F-20`); `07-postgresql-multiempresa.md` (`PERM-01`); `07-matriz-permisos.csv` (filas `POST /v1/fiscal/test` con `cajero` y `empleado` → `200 OK`).
- **Causa raíz:** Falta de guard `if !scope.is_admin()` en el handler de `/v1/fiscal/test` y `GRANT EXECUTE` demasiado amplio en la migración del worker.
- **Archivos afectados:** `backend/src/routes/fiscal.rs`; nueva migración `backend/supabase/migrations/<ts>_fiscal_worker_role.sql`.
- **Solución propuesta:** Añadir `require_admin(&scope)?` en `POST /v1/fiscal/test` (o retirarlo) y en SQL ejecutar `REVOKE ALL ON FUNCTION private.fiscal_claim_due(integer) FROM PUBLIC, authenticated;` + crear rol `nexa_worker` (con `GRANT EXECUTE` exclusivo) usado por la conexión del worker.
- **Referencia normativa:** Buenas prácticas de seguridad multi-tenant (principio de mínimo privilegio).
- **Dependencias:** `T-08` (para alinear conexión del worker).
- **Complejidad estimada:** Baja-Media (1 día).
- **Criterios de aceptación:**
  1. `pruebas_multiempresa_concurrencia.mjs` obtiene `403 Forbidden` para `cajero` y `empleado` en `POST /v1/fiscal/test` (54/54 PASS).
  2. `SELECT has_function_privilege('authenticated', 'private.fiscal_claim_due(integer)', 'EXECUTE')` devuelve `false`.
- **Pruebas necesarias:** Re-ejecución completa de `pruebas_multiempresa_concurrencia.mjs` + verificación de privilegios SQL.
- **Riesgos:** Si el worker local conecta como `authenticated` en vez de `nexa_worker` o `postgres`, dejará de reclamar cola; configurar credenciales del worker en el mismo PR.
- **Estrategia de reversión:** Restaurar `GRANT EXECUTE` solo si falla despliegue del worker; la restricción en `routes/fiscal.rs` no requiere reversión.

### `T-25` — Eliminar aritmética `float64` residual en Frontend y alinear techo numérico XML con `numeric(14,2)`
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Precisión numérica | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Reemplazar restas y redondeos en coma flotante IEEE-754 (`float64`) en `checkout-dialog.tsx:466` y `lib/api/index.ts:423` por aritmética entera en centavos, y alinear el tope máximo de `invoice_xml.rs` con `numeric(14,2)` de PostgreSQL (`999_999_999_999.99`).
- **Problema detectado:** `checkout-dialog.tsx:466` y `lib/api/index.ts:423` operan con `number` decimal (susceptible a errores `0.1 + 0.2`), y `invoice_xml.rs` usa límites de `u64` distintos del techo `numeric(14,2)` de PostgreSQL.
- **Evidencia:** `04-auditoria-matematica.md` (`M-05`, `M-06`); `frontend/components/pos/checkout-dialog.tsx:466`; `frontend/lib/api/index.ts:423`; `backend/src/fiscal/invoice_xml.rs`.
- **Causa raíz:** Uso de `Number` flotante en helpers de UI sin estandarizar representación en centavos enteros (`Math.round(x * 100)` al borde de entrada).
- **Archivos afectados:** `frontend/components/pos/checkout-dialog.tsx`; `frontend/lib/api/index.ts`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** Operar sumas/restas de vueltos y totales en enteros de centavos (`cents: number` seguros hasta `Number.MAX_SAFE_INTEGER`) y validar en Rust el techo exacto `999_999_999_999_99` centavos (`numeric(14,2)`).
- **Referencia normativa:** Integridad contable y precisión numérica.
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5–1 día).
- **Criterios de aceptación:**
  1. Cero operaciones de suma/resta de dinero en `float64` en flujo de checkout y API fiscal.
  2. Montos superiores a `999_999_999_999.99` son rechazados explícitamente antes de tocar PostgreSQL.
- **Pruebas necesarias:** Unit tests en TS (vueltos con `.10`, `.20`, `.30`, montos grandes) y Rust (límite `numeric(14,2)`).
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir helpers de centavos.

### `T-26` — Sustituir `escape()` manual en `invoice_xml.rs:5-9` por escritor XML estructurado
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Seguridad XML | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Reemplazar la función `escape()` incompleta de `backend/src/fiscal/invoice_xml.rs:5-9` (y la concatenación manual de strings XML) por un escritor estructurado (`quick-xml::Writer`) o escape completo de las 5 entidades XML (`&`, `<`, `>`, `"`, `'`) y rechazo de caracteres de control XML 1.0 ilegales (`\x00`–`\x08`, `\x0B`, `\x0C`, `\x0E`–`\x1F`).
- **Problema detectado:** `escape()` actual no escapa comillas en atributos ni limpia caracteres de control que pueden romper el XML o introducir inyección de atributos si un nombre de producto/cliente contiene `"` o caracteres de control.
- **Evidencia:** `01-auditoria-general.md` (`F-19`); `backend/src/fiscal/invoice_xml.rs:5-9`.
- **Causa raíz:** Construcción de XML por interpolación de `format!` en el prototipo inicial.
- **Archivos afectados:** `backend/src/fiscal/invoice_xml.rs`; `backend/Cargo.toml`.
- **Solución propuesta:** Usar `quick-xml::Writer` para todos los nodos y atributos UBL 2.1, sanitizando caracteres de control XML 1.0 antes de escribir.
- **Referencia normativa:** Especificación W3C XML 1.0 y UBL 2.1.
- **Dependencias:** Ninguna (prerequisito natural de `T-05`).
- **Complejidad estimada:** Baja-Media (1 día).
- **Criterios de aceptación:** Nombres de cliente/producto con `<>&"'` y caracteres de control producen XML 100% bien formado y válido frente al XSD.
- **Pruebas necesarias:** Unit tests de fuzzing básico con caracteres especiales XML en todos los campos de texto libre.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir módulo escritor.

### `T-27` — Corregir solapamiento del botón flotante `"Pregúntele a NEXI"` y tamaño de botones en `fiscal-screen.tsx` (`UX-05`, `UX-06`)
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Calidad UX / Accesibilidad | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Añadir margen inferior seguro en la vista fiscal (o reposicionar el FAB `"Pregúntele a NEXI"`) para evitar que tape botones/campos en `390×844` y `1366×768` (`UX-05`), y aumentar la altura táctil de `+ Agregar producto` y `Quitar último` a `≥ 44px` (`UX-06`).
- **Problema detectado:** En móvil (`390×844`) y laptop (`1366×768`), el botón flotante de NEXI se superpone sobre controles de la pantalla fiscal, y los botones de edición de líneas tienen altura `< 44px` incumpliendo WCAG/táctil.
- **Evidencia:** `06-pruebas-playwright.md` (`UX-05`, `UX-06`, capturas `06-evidencias/viewport-390x844.png` y `02-facturacion-inicial-1366.png`); `06-problemas-ux.csv`.
- **Causa raíz:** Posicionamiento `fixed bottom-4 right-4` del FAB sin `pb-24` en el contenedor scrolleable y botones `size="sm"` en acciones principales de líneas.
- **Archivos afectados:** `frontend/components/configuracion/fiscal-screen.tsx`; componente del botón flotante NEXI.
- **Solución propuesta:** Añadir `pb-24` en el contenedor principal de configuración (u ocultar/colapsar el FAB en pantallas de formulario denso) y cambiar `+ Agregar producto` / `Quitar último` a altura mínima `min-h-[44px]`.
- **Referencia normativa:** WCAG 2.1 AA (objetivo táctil ≥ 44×44 px).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:** Verificación Playwright en las 6 resoluciones (`1920×1080` a `390×844`) con `0` solapamientos de bounding-box y altura `>= 44px`.
- **Pruebas necesarias:** Prueba visual/geométrica automatizada en Playwright para los 6 viewports.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir clases CSS.

### `T-28` — Corregir errores de consola Next.js 16 (`instant-unrendered-segment`) y 403 en `/api/v1/branches` (`UX-07`, `UX-08`)
- **Prioridad:** `P2` (Media) | **Tipo:** Error real | **Clasificación:** Calidad Frontend | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** Resolver los errores de consola de Next.js 16 relacionados con `instant-unrendered-segment` (`UX-07`) y evitar que el layout dispare `GET /api/v1/branches` devolviendo `403` en rutas no autenticadas o pre-negocio (`/login`, `/onboarding`) (`UX-08`).
- **Problema detectado:** En la auditoría Playwright se registraron errores repetidos en consola de navegador y peticiones `403 Forbidden` a `/api/v1/branches` durante el flujo de login y onboarding.
- **Evidencia:** `06-pruebas-playwright.md` (`UX-07`, `UX-08`); `06-qa-results.json`; `06-problemas-ux.csv`.
- **Causa raíz:** Provider global de sedes ejecuta fetch sin verificar sesión/organización activa y segmento de ruta incompatible con modo de renderizado instantáneo de Next.js 16.
- **Archivos afectados:** Provider de sedes/layout en `frontend/app/` y `frontend/components/`.
- **Solución propuesta:** Condicionar la carga de `/api/v1/branches` a que exista sesión autenticada y `organization_id` activo (no ejecutar en `/login`, `/registro`, `/onboarding`), y corregir la frontera `Suspense`/segmento causante de `instant-unrendered-segment`.
- **Referencia normativa:** N/A (Estabilidad frontend).
- **Dependencias:** Ninguna.
- **Complejidad estimada:** Baja-Media (1 día).
- **Criterios de aceptación:** Recorrer `/login` → `/onboarding` → `/configuracion/facturacion` en Playwright con `0` errores de consola y `0` respuestas HTTP 403/500 inesperadas.
- **Pruebas necesarias:** Suite Playwright validando `consoleErrors.length === 0` y `failedRequests.length === 0`.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir cambios del provider/layout.

---

## BLOQUE P3 — MEJORAS POSTERIORES, HIGIENE Y DEUDA TÉCNICA (`T-29` a `T-32`)

### `T-29` — Mejoras UX/Accesibilidad menores en `fiscal-screen.tsx` y `settings-screen.tsx` (`F-21`, `UX-09`, `UX-11`)
- **Prioridad:** `P3` (Mejora posterior) | **Tipo:** Mejora opcional | **Clasificación:** Calidad UX / Accesibilidad | **Migración BD:** No | **Regresión:** No
- **Descripción:** Mostrar todos los estados de la cola fiscal (`PENDIENTE`, `EN_PROCESO`, `ACEPTADO`, `RECHAZADO`) con filtros en `fiscal-screen.tsx`, actualizar el copy del estado vacío para reflejar la realidad del módulo, unificar el doble título redundante (`UX-09`) y enlazar todos los `<label htmlFor="...">` con sus `<input id="...">` en `settings-screen.tsx:987-1015` (`UX-11`).
- **Problema detectado:** La cola oculta estados intermedios, el estado vacío induce a confusión, hay encabezados duplicados y campos sin asociación `htmlFor`/`id` para lectores de pantalla.
- **Evidencia:** `01-auditoria-general.md` (`F-21`); `06-pruebas-playwright.md` (`UX-09`, `UX-11`); `frontend/components/configuracion/fiscal-screen.tsx`; `frontend/components/configuracion/settings-screen.tsx:987-1015`.
- **Causa raíz:** Iteraciones rápidas de UI sin pase de accesibilidad ni copy final.
- **Archivos afectados:** `frontend/components/configuracion/fiscal-screen.tsx`; `frontend/components/configuracion/settings-screen.tsx`.
- **Solución propuesta:** Agregar pestañas/badges por estado fiscal, limpiar encabezados duplicados y añadir atributos `id`/`htmlFor` en todos los inputs de datos tributarios.
- **Referencia normativa:** WCAG 2.1 A (etiquetas de formulario).
- **Dependencias:** `T-08` (para ver estados reales en cola).
- **Complejidad estimada:** Baja (0.5–1 día).
- **Criterios de aceptación:** Todos los inputs tributarios son seleccionables por `getByLabel()` en Playwright y todos los estados de `fiscal_documents` son visibles en la tabla.
- **Pruebas necesarias:** Revisión visual y `getByLabel()` en Playwright.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir commit de UI.

### `T-30` — Limpieza de deuda técnica residual de MATÍAS y archivos temporales (`F-22`, `F-23`, `F-24`)
- **Prioridad:** `P3` (Mejora posterior) | **Tipo:** Mejora opcional | **Clasificación:** Higiene / Deuda técnica | **Migración BD:** Sí | **Regresión:** No
- **Descripción:** Eliminar la columna huérfana `provider_client_id` de `fiscal_settings`, alinear el mock `defaultFiscalSettings` de `"MATIAS"` a `"NEXA"`, marcar como históricos/supersedidos los documentos de diseño antiguos de MATÍAS en `docs/diseno/` y eliminar los artefactos temporales `frontend/qa-panel-39948*`.
- **Problema detectado:** Persisten rastros menores del antiguo proveedor MATÍAS en BD, mocks y documentación, además de archivos temporales de QA en `frontend/`.
- **Evidencia:** `01-auditoria-general.md` (`F-22`, `F-23`, `F-24`); `backend/supabase/migrations/20261215000100_nexa_fiscal.sql`; `frontend/lib/api/` (mock); `docs/diseno/`.
- **Causa raíz:** Retiro parcial de artefactos secundarios durante la migración fuera de MATÍAS.
- **Archivos afectados:** Migración `backend/supabase/migrations/<ts>_drop_legacy_provider_client_id.sql`; mocks en `frontend/lib/api/`; `docs/diseno/`; `frontend/qa-panel-39948*`.
- **Solución propuesta:** `ALTER TABLE fiscal_settings DROP COLUMN IF EXISTS provider_client_id;`, actualizar mock a `"NEXA"`, añadir banner `> SUPERSEDIDO` en docs MATÍAS y eliminar archivos temporales `qa-panel-39948*`.
- **Referencia normativa:** N/A (Higiene de repositorio).
- **Dependencias:** `T-01`.
- **Complejidad estimada:** Baja (0.5 día).
- **Criterios de aceptación:** `grep` en `backend/src` y `frontend/` no encuentra referencias activas a `MATIAS` ni `provider_client_id`.
- **Pruebas necesarias:** `cargo check --offline` y `npx tsc --noEmit`.
- **Riesgos:** Ninguno si se valida antes que ninguna consulta lee `provider_client_id`.
- **Estrategia de reversión:** Re-añadir columna nullable si algún script externo la esperaba.

### `T-31` — Soporte futuro opcional de precios con IVA incluido (`tax-inclusive`) y retenciones (`WithholdingTaxTotal`)
- **Prioridad:** `P3` (Mejora posterior) | **Tipo:** Mejora opcional | **Clasificación:** Funcionalidad comercial futura | **Migración BD:** Sí | **Regresión:** Sí
- **Descripción:** Incorporar soporte configurable por negocio/producto para precios con impuesto incluido (extracción exacta de base `base = round(gross / (1 + rate))` e impuesto `gross - base`) y cálculo/emisión de retenciones (`WithholdingTaxTotal`: ReteFuente, ReteIVA, ReteICA) para ventas B2B.
- **Problema detectado:** Cobertura pendiente documentada en `04-auditoria-matematica.md`: hoy el motor asume precios sin impuesto incluido y no modela retenciones.
- **Evidencia:** `04-auditoria-matematica.md` sec. 5 (cobertura pendiente).
- **Causa raíz:** Alcance no priorizado en el MVP POS minorista.
- **Archivos afectados:** Migración BD (`products.tax_included`, tabla/campos de retenciones); `backend/src/pricing.rs`; `backend/src/fiscal/invoice_xml.rs`.
- **Solución propuesta:** Implementar modo `tax_included: bool` con precisión `Decimal` y bloque `WithholdingTaxTotal` UBL 2.1 opcional.
- **Referencia normativa:** Anexo Técnico FEV 1.9 (`WithholdingTaxTotal`, Tabla 13.2.2 códigos `05`, `06`, `07`).
- **Dependencias:** `T-03`, `T-05`, `T-16`.
- **Complejidad estimada:** Alta (4 días).
- **Criterios de aceptación:** Casos de precios IVA incluido y retenciones B2B validan contra XSD DIAN y motor matemático de referencia con `0` divergencias.
- **Pruebas necesarias:** Extensión del generador matemático (`generador_auditoria_matematica.py`) + tests XSD.
- **Riesgos:** Mezclar productos con y sin IVA incluido en un mismo carrito; exigir flag explícito por línea en `snapshot_json`.
- **Estrategia de reversión:** Desactivar flags `tax_included` y retenciones por configuración.

### `T-32` — Evaluar existencia y RLS antes de responder `409` en `POST /v1/fiscal/documents/{id}/retry` (`PERM-02`)
- **Prioridad:** `P3` (Mejora posterior) | **Tipo:** Error real | **Clasificación:** Seguridad / API | **Migración BD:** No | **Regresión:** Sí
- **Descripción:** En `POST /v1/fiscal/documents/{id}/retry`, verificar primero la existencia y pertenencia del documento bajo RLS (devolviendo `404 Not Found` si no existe o pertenece a otra organización) antes de comprobar si la emisión fiscal está desactivada (`409 Conflict`).
- **Problema detectado:** Actualmente el endpoint verifica `emission_enabled` antes de consultar el documento, respondiendo `409` incluso para IDs inexistentes o de otra organización (`PERM-02` en `07-postgresql-multiempresa.md`), lo cual es inconsistente con el estándar REST aunque no filtre datos.
- **Evidencia:** `07-postgresql-multiempresa.md` (`PERM-02`); `07-matriz-permisos.csv`; `backend/src/routes/fiscal.rs`.
- **Causa raíz:** Orden de validaciones en el handler de `retry`.
- **Archivos afectados:** `backend/src/routes/fiscal.rs`.
- **Solución propuesta:** Consultar primero `SELECT id, status FROM fiscal_documents WHERE id = $1` (con contexto RLS del tenant); si no hay fila devolver `404`, y solo entonces validar estado/habilitación (`409`).
- **Referencia normativa:** Buenas prácticas de seguridad API multi-tenant.
- **Dependencias:** `T-08`.
- **Complejidad estimada:** Baja (0.25 día).
- **Criterios de aceptación:** Solicitar `retry` de un UUID inexistente o de `Negocio B` desde `Negocio A` devuelve siempre `404 Not Found`.
- **Pruebas necesarias:** Test cross-tenant en `pruebas_multiempresa_concurrencia.mjs`.
- **Riesgos:** Ninguno.
- **Estrategia de reversión:** Revertir orden de chequeos en `routes/fiscal.rs`.

---

## Resumen de Migraciones y Pruebas de Regresión

| Categoría | Tareas incluidas | Total |
|---|---|---:|
| **Requieren migración PostgreSQL** | `T-01`, `T-02`, `T-03`, `T-06`, `T-08`, `T-09`, `T-14`, `T-18`, `T-24`, `T-30`, `T-31` | **11** |
| **Requieren pruebas de regresión obligatorias** | `T-01`..`T-28`, `T-31`, `T-32` | **30** |
| **Componentes reutilizables de GitHub (con revisión)** | `T-04` (`facturacion-dian-api`), `T-05` (ref.), `T-06` (`Dian-Service/crypto-signer`), `T-07` (`Dian-Service` + `facturacion-dian-api`), `T-09` (ref. `AttachedDocument`), `T-19` (ref. `DEAN02`) | **6** |
| **Desarrollo 100% interno** | `T-01`, `T-02`, `T-03`, `T-08`, `T-11`..`T-18`, `T-20`..`T-32` | **25** |
| **Legal + Operación piloto DIAN** | `T-10` | **1** |