# Auditoría Técnica Independiente — Módulo de Facturación Electrónica (NEXA POS)

**Fecha:** 2026-12-15  
**Alcance:** Backend Rust (`backend/src/fiscal/`, `sales.rs`, `refunds.rs`, `sequences.rs`, `settings.rs`, `customers.rs`), Base de datos PostgreSQL (`backend/supabase/migrations/`), Frontend Next.js/TypeScript (`frontend/components/configuracion/fiscal-screen.tsx`, `frontend/components/fiscal/fiscal-status.tsx`, `frontend/components/pos/`, `frontend/lib/api/`), despliegue (`despliegue/docker-compose.yml`, `backend/.env.example`) y documentación (`docs/diseno/`).  
**Restricciones cumplidas:** No se modificó código de producción, no se revirtieron cambios de Git, no se usaron datos reales de clientes ni credenciales, y no se ejecutaron operaciones fiscales reales ni cambios en VPS.

---

## 1. Resumen ejecutivo

### Veredicto principal: ¿Puede el motor fiscal procesar una venta real de principio a fin?

**NO.** En el estado actual del repositorio, **NEXA POS no puede emitir, firmar, transmitir ni validar ante la DIAN ninguna venta real** (ni Factura Electrónica de Venta — FEV — ni Documento Equivalente Electrónico POS — DEE POS — ni notas crédito).

El módulo se encuentra en una **fase de transición controlada (corte de MATÍAS + prototipo mínimo de CUFE/borrador XML)**:

1. **La emisión está bloqueada deliberadamente por compilación y por base de datos:** el worker (`spawn_worker`, `kick`, `process_due`, `process_one`) y el reintento (`retry`) están restringidos a `cfg!(test)` y al proveedor `"SIMULADO"`. Además, la migración `20261215000100_nexa_fiscal.sql` impone un `CHECK` en `fiscal_settings` que prohíbe `provider = 'NEXA' AND enabled = true`.
2. **Desconexión total entre el flujo de ventas y el prototipo XML/CUFE:** las ventas reales encolan registros `doc_type = 'POS'` en `fiscal_documents`, pero `backend/src/fiscal/cufe.rs` y `backend/src/fiscal/invoice_xml.rs` solo alimentan el endpoint de borrador en memoria `POST /v1/fiscal/preview` (FEV mínima sin firma, sin persistencia, con `BORRADOR1` y adquirente genérico `222222222222`).
3. **Ausencia de toda la capa criptográfica, de esquema y de transporte DIAN:** no existe firma digital XAdES-EPES, gestión/custodia de certificados `.p12`/`.pfx` por emisor, validación XSD UBL 2.1, generación de CUDE, empaquetado ZIP UBL, cliente SOAP con WS-Security (`SendTestSetAsync`, `SendBillSync`, `GetStatusZip`), procesamiento de `ApplicationResponse`, ni contenedor `AttachedDocument`.
4. **Dependencia de MATÍAS eliminada del código activo:** `backend/src/fiscal/matias.rs` figura eliminado en Git y no existen referencias activas en código Rust, TypeScript, `.env.example` ni `docker-compose.yml`. Persisten únicamente residuos menores (columna huérfana `fiscal_settings.provider_client_id`, migración histórica `20261116000100_facturacion_electronica.sql` y documentación histórica).
5. **Bugs activos en la integración actual:** se detectaron defectos concretos que afectarán tanto la operación actual como la habilitación futura (polling innecesario cada 4 s durante 2 min tras cada venta en producción, etiqueta equivocada `"DEVOLUCION"` vs `"NOTA_CREDITO"` en UI, bloqueo garantizado de notas crédito por exigir `resolution_number` inexistente, uso de UTC en lugar de `America/Bogota` en fechas de referencia y vencimiento de resoluciones, ausencia de `tax_code` en `order_items`, y ausencia de snapshot inmutable al confirmar la venta).

### Resumen de hallazgos por gravedad

| Gravedad | Cantidad | Hallazgos |
|---|---:|---|
| **P0 — Crítico** | 7 | F-01, F-02, F-03, F-04, F-05, F-06, F-07 |
| **P1 — Alto** | 7 | F-08, F-09, F-10, F-11, F-12, F-13, F-14 |
| **P2 — Medio** | 6 | F-15, F-16, F-17, F-18, F-19, F-20 |
| **P3 — Bajo** | 4 | F-21, F-22, F-23, F-24 |
| **Total** | **24** | |

### Evidencia de verificaciones ejecutadas

| Verificación | Comando | Resultado |
|---|---|---|
| Compilación backend (perfil `dev`, no-test) | `cargo check --offline` (en `nexa/backend`) | **OK** (0 errores, 1 warning de hardlink de caché en Windows) |
| Pruebas unitarias fiscales (sin BD) | `cargo test --offline fiscal -- --nocapture` | **9 passed** (`pos_and_credit_note_end_to_end` **se saltó** por ausencia de `NEXA_TEST_DATABASE_URL`) |
| Migraciones + pruebas reales con PostgreSQL 18 efímero | `temporary-postgres.mjs` + 33 migraciones + `cargo test --offline fiscal -- --nocapture` | **9 passed** (0.91 s). Todas las migraciones aplican sin error y `pos_and_credit_note_end_to_end` pasó en modo `SIMULADO` |
| Verificación de tipos frontend | `npx tsc --noEmit` (en `nexa/frontend`) | **OK** (código de salida 0) |

---

## 2. Estado pendiente de Git (sin modificar)

Resumen relevante del árbol de trabajo en `nexa/` (`git status --short`):

- **Eliminado (`D`):**
  - `backend/src/fiscal/matias.rs`
- **Modificados (`M`) relacionados con fiscalidad:**
  - `backend/src/fiscal/mod.rs` (remoción de `matias`, bloqueo con `cfg!(test)`, nuevo endpoint `/v1/fiscal/preview`)
  - `backend/src/fiscal/db_tests.rs` (prueba aislada del simulador + `direct_issuance_is_locked`)
  - `backend/.env.example` (limpieza de variables MATÍAS; solo queda `FISCAL_WORKER`)
  - `backend/README.md`
  - `frontend/components/configuracion/fiscal-screen.tsx` (remoción selector MATÍAS, adición de `InvoicePreview`, tarjetas de emisor y numeración)
  - `frontend/components/fiscal/fiscal-status.tsx`
  - `frontend/lib/api/index.ts`, `frontend/lib/api/types.ts`
- **Sin rastrear (`??`) relacionados con fiscalidad:**
  - `backend/src/fiscal/cufe.rs`
  - `backend/src/fiscal/invoice_xml.rs`
  - `backend/supabase/migrations/20261215000100_nexa_fiscal.sql`
  - `docs/diseno/plan-fiscal-propio.md`
  - `docs/diseno/preview-fiscal.md`
  - `docs/diseno/facturacion-electronica-proveedores-dian.md`
- **Residuos sin rastrear en el workspace:**
  - `frontend/qa-panel-39948/` y `frontend/qa-panel-39948b/` (dos copias completas del frontend con artefactos `.next/`).

---

## 3. Arquitectura encontrada

El módulo actual opera como **dos subsistemas separados y no conectados entre sí**:

```mermaid
flowchart TD
    subgraph POS["Flujo real de ventas y devoluciones"]
        UI_POS["Frontend POS<br/>checkout-dialog.tsx"] -->|POST /v1/sales| API_S["routes/ventas.rs -> sales.rs"]
        API_S -->|TX atómica| SEQ["sequences::next_tx<br/>document_sequences (POS)"]
        API_S -->|TX atómica| OUTBOX["fiscal_documents<br/>doc_type='POS', status='PENDIENTE'"]
        API_S --> KICK["fiscal::kick()"]
        REF["refunds.rs"] -->|TX atómica| OUTBOX_NC["fiscal_documents<br/>doc_type='NOTA_CREDITO', status='PENDIENTE'"]
        KICK --> WORKER["worker_enabled() -> cfg!(test)<br/>NO-OP en producción"]
        OUTBOX -.->|Polling 4s x 2min| UI_POLL["useOrderFiscal()<br/>GET /v1/fiscal/orders/{id}"]
    end

    subgraph PREVIEW["Prototipo aislado de borrador FEV"]
        UI_CFG["Frontend Configuración<br/>fiscal-screen.tsx"] -->|POST /v1/fiscal/preview| API_P["fiscal::preview()"]
        API_P --> TEN["Lee tenants<br/>(name, business_name, nit, dv, iva_responsible)"]
        API_P --> XML["invoice_xml::preview() -> cufe::cufe()"]
        XML -->|XML sin firma, en memoria| UI_CFG
    end
```

### Aislamiento multiempresa y multisede encontrado

- **Base de datos:** Todas las tablas (`document_sequences`, `fiscal_documents`, `fiscal_settings`, `orders`, `order_items`, `refunds`) tienen `tenant_id` y `branch_id` con RLS habilitado (`public.in_scope(tenant_id, branch_id)`). El pool de conexiones ejecuta `set role authenticated` (`backend/src/db.rs:14`).
- **Control de acceso en endpoints:**
  - `GET /v1/fiscal/settings`, `GET /v1/fiscal/documents`, `GET /v1/fiscal/orders/{order_id}`: `tenancy::begin_in_branch` / `tenancy::begin` + `scope.require(Action::Read)`.
  - `PUT /v1/fiscal/settings`, `POST /v1/fiscal/documents/{id}/retry`, `POST /v1/fiscal/preview`: exigen `scope.is_admin()`.
  - `POST /v1/fiscal/test`: solo exige `Action::Read` (no valida `is_admin()`).
- **Worker multi-tenant:** `private.fiscal_claim_due(p_limit)` es `SECURITY DEFINER`, selecciona filas pendientes de todos los tenants con `FOR UPDATE SKIP LOCKED` y luego `process_one()` abre `db::begin_system_tx(pool, tenant, Some(branch))` para procesar cada documento dentro de su contexto RLS.

---

## 4. Componentes realmente funcionales (verificados)

| Componente | Ubicación | Evidencia |
|---|---|---|
| **Numeración atómica sin huecos por sede y tipo** | `backend/src/sequences.rs:34-83` | Bloqueo de fila con `UPDATE ... RETURNING` dentro de la transacción de venta; revierte consecutivo si la venta falla; bloquea si `number > range_to` o `valid_until < current_date` (probado en `db_tests.rs:1313-1338`). |
| **Outbox fiscal transaccional en ventas** | `backend/src/sales.rs:1664-1676` | Inserta en `fiscal_documents` (`doc_type = 'POS'`, `status = 'PENDIENTE'`) en la misma transacción del cobro. |
| **Outbox fiscal transaccional en devoluciones** | `backend/src/refunds.rs:689-701` | Inserta en `fiscal_documents` (`doc_type = 'NOTA_CREDITO'`, `refund_id`) cuando existe documento `POS` previo. |
| **Cálculo de CUFE (SHA-384) para FEV** | `backend/src/fiscal/cufe.rs:32-58` | Validado en `cargo test --offline fiscal` contra el vector oficial del Anexo Técnico FEV 1.9 sec. 11.2 (`dian_reference`) y el vector público de `dian-kit` (`dian_kit_reference`). Usa enteros en centavos (`u64`), evitando error de punto flotante. |
| **Vista previa de borrador XML en memoria** | `backend/src/fiscal/invoice_xml.rs:215-238`, `backend/src/fiscal/mod.rs:933-948`, `frontend/components/configuracion/fiscal-screen.tsx:291-355` | Calcula agrupación por tarifa (5% y 19%), redondeo en centavos, valida emisor (`nit`, `dv`, `business_name`, `iva_responsible = true`) y retorna XML bien formado (`roxmltree`) con `signed: false, submitted: false` sin tocar BD ni secuencias. |
| **Persistencia de configuración de sede y resoluciones** | `backend/src/fiscal/mod.rs:605-760`, `frontend/components/configuracion/fiscal-screen.tsx` | Guarda `pos_address` y filas en `document_sequences` (`POS` y `DEVOLUCION`) con auditoría en `audit_logs` y control `is_admin()`. |
| **Flujo simulado extremo a extremo en pruebas** | `backend/src/fiscal/db_tests.rs:54-142` | Verificado contra PostgreSQL 18 efímero: venta → `PENDIENTE` → activación `SIMULADO` → `ACEPTADO` (CUDE ficticio de 96 hex) → devolución → `NOTA_CREDITO` → `ACEPTADO`. |
| **Migraciones PostgreSQL limpias** | `backend/supabase/migrations/` (33 archivos, incl. `20261215000100_nexa_fiscal.sql`) | Aplican sin errores en PostgreSQL 18 limpio. |

---

## 5. Componentes simulados, incompletos, desconectados o exclusivos de pruebas

| Capacidad | Estado real | Detalle en código |
|---|---|---|
| **Worker de emisión y `kick()`** | **Exclusivo de pruebas** | `worker_enabled()`, `process_due()`, `process_one()`, `retry()` dependen de `cfg!(test)` (`backend/src/fiscal/mod.rs:393,494,509,815`). En compilación normal son no-op o devuelven error. |
| **Proveedor `SIMULADO` y `simulated_cude()`** | **Exclusivo de pruebas** | `settings()` y `validate()` solo aceptan `SIMULADO` si `cfg!(test)` (`fiscal/mod.rs:621-623,635`). |
| **Ambiente `Production` en `cufe.rs`** | **Exclusivo de pruebas** | `Environment::Production` tiene `#[cfg(test)]` (`fiscal/cufe.rs:9-10,53-54`). No compila fuera de tests. |
| **Generador XML `invoice_xml.rs`** | **Desconectado e incompleto** | Solo llamado por `POST /v1/fiscal/preview`. No lee ventas, no produce XML válido ante XSD DIAN FEV 1.9, no soporta DEE POS, notas crédito, IVA 0%, INC, ICL, descuentos, cantidades decimales ni emisores no responsables de IVA. |
| **Generación de CUDE (DEE POS / Notas)** | **Inexistente** | `cufe.rs` solo calcula CUFE (usa `technical_key`). No existe cálculo de CUDE (usa `software_pin` y cambia `TipoAmbiente`/campos según DEE 1.0 y NC/ND). |
| **Firma digital XAdES-EPES y gestión de certificados `.p12`/`.pfx`** | **Inexistente** | Sin crates criptográficos de firma XML/X.509 en `Cargo.toml`, sin tablas ni bóveda de certificados por emisor/NIT/ambiente. |
| **Cliente SOAP DIAN + WS-Security + ZIP** | **Inexistente** | No hay integración con endpoints de habilitación (`vpfe-hab.dian.gov.co`) ni producción (`vpfe.dian.gov.co`): `SendTestSetAsync`, `SendBillSync`, `SendBillAsync`, `GetStatus`, `GetStatusZip`, `GetNumberingRange`. |
| **Validación XSD / Schematron DIAN** | **Inexistente** | Solo `roxmltree::Document::parse(&xml)` (verifica únicamente XML bien formado). |
| **Contenedor `AttachedDocument`, `ApplicationResponse`, archivo XML/PDF y QR oficial** | **Inexistente** | No se construye URL QR DIAN, no se genera PDF fiscal, no se archiva XML firmado ni respuesta DIAN. (`print-ticket.tsx` solo renderiza `qr_svg` si `qr_url` existe en BD). |
| **Separación FEV vs. DEE POS en caja** | **Inexistente** | `sales.rs:1667` siempre inserta `doc_type = 'POS'`. El botón en `checkout-dialog.tsx:667` dice `"El cliente solicita factura electrónica"`, pero solo adjunta cliente a una venta `POS`. |
| **Notas crédito / débito fiscales reales** | **Incompleto y bloqueado** | `refunds.rs` encola `NOTA_CREDITO`, pero no genera XML UBL `CreditNote`, no hay notas débito (`DebitNote`), y `build()` exige `resolution_number` para `DEVOLUCION` que la UI oculta. |
| **Contingencia y recuperación** | **Inexistente** | Sin documentos de contingencia tipo `03`/`04`, sin consulta de estado previa a reenvío en caso de timeout (el `Outcome::CheckStatus` quedó sin consumidor real). |

---

## 6. Verificación de dependencias de MATÍAS

- **Código de producción (Backend Rust y Frontend TS/TSX):** **Limpio.** `backend/src/fiscal/matias.rs` está eliminado (`D` en Git). La búsqueda `git grep -ni "matias" -- backend frontend despliegue` no arroja ninguna coincidencia en código fuente ni en `backend/.env.example` ni en `despliegue/docker-compose.yml`.
- **Residuos encontrados (no bloqueantes para ejecución, sí para higiene y claridad):**
  1. **Base de datos:** la migración histórica `backend/supabase/migrations/20261116000100_facturacion_electronica.sql` (líneas 2, 11-12, 15) menciona MATÍAS y crea la columna `fiscal_settings.provider_client_id` (específica de Casa de Software MATÍAS). La nueva migración `20261215000100_nexa_fiscal.sql:4` la limpia a `NULL`, pero la columna sigue existiendo en el esquema.
  2. **Documentación histórica/operativa:** `docs/plan-venta/prompts/A1-matias-sandbox.md`, `docs/plan-venta/01-HOJA-DE-RUTA.md`, `docs/plan-venta/00-HALLAZGOS.md`, `docs/nexa-redisenio/BASE-TECNICA.md`, `docs/nexa-redisenio/INFORME-ANALISIS.txt`, `docs/planes-y-costos.md` y `docs/diseno/facturacion-electronica-proveedores-dian.md` aún contienen referencias a MATÍAS.

---

## 7. Código duplicado, obsoleto o innecesario

1. **Endpoint y cliente sin uso (`POST /v1/fiscal/test`):** definido en `backend/src/fiscal/mod.rs:551,915-931` y expuesto en `frontend/lib/api/index.ts:3629-3635` (`api.fiscal.test`), pero eliminado de `fiscal-screen.tsx` y sin llamadores en el frontend.
2. **Columna huérfana `fiscal_settings.provider_client_id`:** creada en `20261116000100_facturacion_electronica.sql:15`, ya no se lee ni escribe desde `fiscal/mod.rs`.
3. **Variantes inalcanzables en `fiscal::Outcome`:** `Outcome::InProcess`, `Outcome::Rejected` y `Outcome::CheckStatus` (`fiscal/mod.rs:118-124,432-458`) nunca se construyen tras la remoción de `matias.rs`.
4. **Mock desalineado:** `frontend/lib/api/index.ts:412-422` (`defaultFiscalSettings`) devuelve `provider: "SIMULADO"`, cuando la aplicación real usa `"NEXA"`.
5. **Copias completas sin rastrear del frontend:** `frontend/qa-panel-39948/` y `frontend/qa-panel-39948b/` duplican todo `frontend/` (incluyendo `fiscal-screen.tsx` y `lib/api/`) y contaminan búsquedas y el árbol de trabajo.

---

## 8. Catálogo detallado de hallazgos

### Gravedad P0 — Crítico (impiden operación real o habilitación DIAN)

#### [F-01] Motor de emisión fiscal bloqueado a nivel de compilación (`cfg!(test)`) y restricción de BD
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:393-395,494,508-510,621-623,635-637,815`
  - `backend/src/fiscal/cufe.rs:9-10,53-54`
  - `backend/supabase/migrations/20261215000100_nexa_fiscal.sql:5-6`
- **Descripción:** Todo el procesamiento de documentos (`spawn_worker`, `kick`, `process_due`, `process_one`, `retry`) y la variante `Environment::Production` están deshabilitados fuera de pruebas unitarias. La restricción `CHECK ((provider='NEXA' and not enabled) or provider='SIMULADO')` impide habilitar `NEXA` incluso desde SQL.
- **Evidencia reproducible:** En `backend/src/fiscal/mod.rs:509`: `cfg!(test) && !matches!(...)`. Al compilar con `cargo check --offline` (sin `--test`), `worker_enabled()` se evalúa constantemente a `false` y `process_due` retorna `Ok(0)` inmediatamente.
- **Recomendación técnica:** Mantener el apagado por defecto mientras no exista integración DIAN verificada, pero migrar el control de habilitación a un modelo explícito por emisor/ambiente (`DISABLED` | `HABILITACION` | `PRODUCCION`) en base de datos y configuración de entorno, eliminando lógica de negocio condicionada por `cfg!(test)`.

#### [F-02] Desconexión total entre el flujo de ventas (`fiscal/mod.rs`) y el prototipo XML/CUFE (`cufe.rs` / `invoice_xml.rs`)
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:12,225-364,373-487,933-948`
  - `backend/src/fiscal/invoice_xml.rs:215-238`
- **Descripción:** `cufe.rs` e `invoice_xml.rs` solo se invocan desde `POST /v1/fiscal/preview` con datos en memoria (`BORRADOR1`, `222222222222`, `"NEXA-SOLO-BORRADOR"`). Ninguna venta ni devolución real genera CUFE, CUDE ni XML UBL. Además, `mod.rs` usa `Decimal` y modela `PosDoc`/`CreditNote`, mientras `invoice_xml.rs` usa `u64` centavos y modela un borrador mínimo de FEV.
- **Evidencia reproducible:** Búsqueda de invocaciones a `cufe::` en `backend/src/fiscal/mod.rs`: única llamada en línea 947 (`cufe::invoice_xml::preview`).
- **Recomendación técnica:** Diseñar un dominio fiscal unificado (con tipos separados para `FevDocument`, `DeePosDocument`, `CreditNoteDocument`, `DebitNoteDocument`) que consuma el snapshot inmutable de `fiscal_documents` y alimente los constructores UBL 2.1, el calculador CUFE/CUDE y el firmador.

#### [F-03] Ausencia total de firma digital XAdES-EPES, gestión de certificados `.p12`/`.pfx` y autenticación WS-Security
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/Cargo.toml:6-33`
  - `backend/src/fiscal/` (ausente)
- **Descripción:** La DIAN exige que todo XML UBL 2.1 esté firmado con **XAdES-EPES** (RSA-SHA256, política de firma DIAN v2, canonicalización C14N exclusiva, `SigningCertificate` / `SigningTime` / `SignaturePolicyIdentifier`) usando el certificado digital de firma electrónica emitido por una ECD acreditada por ONAC a nombre del emisor (NIT), y que las peticiones SOAP lleven cabecera **WS-Security** con `BinarySecurityToken` y firma del `Timestamp` y `To`. No existe ningún componente ni dependencia en Rust para esto.
- **Evidencia reproducible:** Revisión de `backend/Cargo.toml:6-33`: no existen crates de PKCS#12/X.509/RSA/XML-DSig/C14N ni servicio externo de firma configurado.
- **Recomendación técnica:** Aislar un módulo/servicio dedicado de firma XAdES-EPES y WS-Security (en Rust o microservicio interno aislado con validación independiente contra herramientas XAdES), con cifrado en reposo (envelope encryption / KMS / Vault) por `tenant_id` y `environment`, control de vigencia de certificados y rotación sin exponer llaves privadas ni contraseñas en logs o frontend.

#### [F-04] Ausencia total de transporte SOAP DIAN, empaquetado ZIP UBL y ciclo asíncrono de habilitación
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:373-487`
  - `backend/Cargo.toml:21,32`
- **Descripción:** No existe empaquetado ZIP con nomenclatura DIAN (`z<nit><ppp><aa><consecutivo>.zip` / `fv...xml`), ni cliente SOAP 1.2 para `SendTestSetAsync` (obligatorio en habilitación), `SendBillSync` / `SendBillAsync` (producción), `GetStatusZip`, `GetStatus` ni `GetNumberingRange`. Tampoco existe persistencia de `ZipKey`/`TrackId`, ni parseo de `ApplicationResponse` ni construcción de `AttachedDocument`.
- **Evidencia reproducible:** `git grep -n "zip::" -- backend/src/` confirma que `zip` solo se usa en `csv_import.rs` y `supplier_documents/xml_dian.rs` (lectura de facturas de compra), nunca en `fiscal/`.
- **Recomendación técnica:** Implementar el adaptador SOAP DIAN con ambientes separados (`vpfe-hab.dian.gov.co` y `vpfe.dian.gov.co`), registro inmutable por intento en BD (`fiscal_document_attempts`), consulta obligatoria por `TrackId`/`ZipKey` ante timeouts antes de retransmitir, y almacenamiento de XML firmado, `ApplicationResponse` y `AttachedDocument`.

#### [F-05] El XML generado por `invoice_xml.rs` no cumple el Anexo Técnico FEV 1.9 ni el XSD UBL 2.1 de la DIAN
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/src/fiscal/invoice_xml.rs:57-87,162-213`
- **Descripción:** El XML de `draft()` es un esqueleto mínimo que sería rechazado inmediatamente por el validador XSD y las reglas de negocio de la DIAN. Faltan elementos obligatorios:
  1. Declaración `<?xml version="1.0" encoding="UTF-8"?>` y namespaces `ext`, `sts`, `ds`, `xades`, `xades141`.
  2. `<ext:UBLExtensions>` con `<sts:DianExtensions>` (`InvoiceControl`, `InvoiceSource`, `SoftwareProvider`, `SoftwareSecurityCode`, `AuthorizationProvider`, `QRCode`) y espacio para `<ds:Signature>`.
  3. `<cbc:CustomizationID>`, `<cbc:ProfileID>` (`DIAN 2.1: Factura Electrónica de Venta`), `<cbc:LineCountNumeric>`.
  4. Datos obligatorios de `<cac:AccountingSupplierParty>`: `AdditionalAccountID`, `PartyName`, `PhysicalLocation` (municipio DANE, departamento, dirección, país), `RegistrationAddress`, `TaxLevelCode` (`O-48`, `R-99-PN`, etc.), `PartyLegalEntity`, `Contact`, atributos `schemeAgencyID="195"` y `schemeAgencyName`.
  5. Datos obligatorios de `<cac:AccountingCustomerParty>`: `AdditionalAccountID`, `PartyName`, `PartyTaxScheme` (`RegistrationName`, `CompanyID` con `schemeName`, `TaxLevelCode`, `TaxScheme`), `PartyLegalEntity`, `Contact`.
  6. `<cac:PaymentMeans>` (contado/crédito y medio de pago).
  7. En `<cac:InvoiceLine>`: `<cac:Item>/<cac:StandardItemIdentification>` y `<cac:Price>/<cbc:BaseQuantity>`.
  8. Formato de `<cbc:Percent>{rate}</cbc:Percent>` imprime `19` en vez de `19.00`.
  9. Solo valida que el XML sea bien formado (`roxmltree`), sin validación contra XSD UBL 2.1 / DIAN.
- **Evidencia reproducible:** Ejecutar `POST /v1/fiscal/preview` o `cargo test --offline fiscal::cufe::invoice_xml::mixed_rates_preview` e inspeccionar la plantilla en `invoice_xml.rs:58-75`.
- **Recomendación técnica:** Construir el serializador UBL 2.1 completo conforme al Anexo Técnico FEV 1.9 (y por separado DEE POS 1.0 y NC/ND 91/92/94) y validar automáticamente los XML generados contra los XSD oficiales de la DIAN en la suite de CI.

#### [F-06] Esquema de PostgreSQL insuficiente para datos fiscales del emisor, resoluciones DIAN, software y trazabilidad
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/supabase/migrations/20260924000100_core_tenancy.sql:95-102`
  - `backend/supabase/migrations/20261031162054_sales_cash_fiscal.sql:58-73,122-143`
  - `backend/supabase/migrations/20261102000200_platform_foundations.sql:230-232`
  - `backend/supabase/migrations/20261116000100_facturacion_electronica.sql:7-34`
- **Descripción:**
  - `tenants` solo almacena `name`, `nit`, `dv`, `business_name`, `iva_responsible`. Faltan: tipo de persona (`AdditionalAccountID`), responsabilidades fiscales (`TaxLevelCode`), régimen, CIIU, matrícula mercantil, código DANE de departamento/municipio, dirección, correo y teléfono fiscal.
  - No existe tabla de configuración DIAN por emisor y ambiente (`software_id`, `software_pin` cifrado/referencia, `test_set_id`, referencia a certificado `.p12`, fecha de expiración del certificado, ambiente `1`/`2`).
  - `document_sequences` carece de `range_from` (obligatorio en `<sts:From>`), `technical_key` (`ClTec`, obligatorio para CUFE en FEV), y su restricción `UNIQUE (branch_id, doc_type)` impide precargar una resolución siguiente sin sobrescribir la vigente. Además, `document_sequences_doc_type_check` no incluye `'FEV'` ni `'NOTA_DEBITO'` ni `'NOTA_CREDITO'` (usa `'DEVOLUCION'`).
  - `fiscal_documents` carece de `environment`, `cufe` (solo tiene `cude`), `track_id`/`zip_key`, `snapshot_json` inmutable, rutas/hashes de XML firmado, `ApplicationResponse` y `AttachedDocument`, y tabla de historial de intentos.
- **Evidencia reproducible:** Inspección directa de los DDL en las migraciones citadas.
- **Recomendación técnica:** Crear migraciones aditivas para `fiscal_issuers` (por `tenant_id` y `environment`), `fiscal_resolutions` (con `range_from`, `range_to`, `technical_key`, vigencia y soporte de múltiples resoluciones), snapshot inmutable en `fiscal_documents` y tabla `fiscal_transmission_attempts`.

#### [F-07] Sin snapshot fiscal inmutable al confirmar la venta (`build()` lee tablas mutables en diferido)
- **Gravedad:** `P0`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:155-201,225-288`
  - `backend/src/sales.rs:1664-1676`
- **Descripción:** Al cobrar la venta, `sales.rs` solo inserta `(tenant_id, branch_id, order_id, doc_type, prefix, number, status_id)` en `fiscal_documents`. Posteriormente, el worker reconstruye el documento leyendo tablas vivas (`products.sku`, `products.name`, `customers.*`, `branches.name`, `fiscal_settings.pos_address`, `tenants.*`). Si antes de transmitir (o al reintentar tras una caída) un usuario edita el nombre/SKU del producto, el NIT/correo del cliente o la razón social, el documento fiscal se genera con datos alterados que no corresponden al momento de la venta.
- **Evidencia reproducible:** `backend/src/fiscal/mod.rs:156-164` (`left join products p`), `185-187` (`join customers c`), `243` (`from branches`).
- **Recomendación técnica:** Congelar en un `snapshot_json` (JSONB inmutable) dentro de `fiscal_documents`, en la misma transacción de `sales::checkout` y `refunds::approve`, todos los datos fiscales de emisor, sede, comprador, líneas, impuestos, descuentos, pagos y fecha/hora local (`America/Bogota`).

### Gravedad P1 — Alto (errores funcionales graves, inconsistencias tributarias o de integración)

#### [F-08] Contradicción Frontend/Backend bloquea permanentemente las Notas Crédito
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:294-297`
  - `frontend/components/configuracion/fiscal-screen.tsx:168-174`
- **Descripción:** En `fiscal/mod.rs:294-297`, para cualquier proveedor distinto de `SIMULADO`, `build()` consulta `resolution(tx, d.branch_id, "DEVOLUCION")` y falla con `"falta cargar la numeración de notas crédito POS"` si `resolution_number` es `NULL`. Sin embargo, `fiscal-screen.tsx:168-174` omite `withResolution` (ocultando el campo `resolution_number`) e informa correctamente al usuario: *"Las notas crédito no necesitan resolución, solo un prefijo propio, por ejemplo NC"*. En la DIAN las notas crédito no requieren número de resolución.
- **Evidencia reproducible:** En `fiscal/mod.rs:295`: `if needs_resolution && res.is_none() { return Ok(Err(...)); }`. En `fiscal-screen.tsx:168-174`: `<NumberingCard ... />` sin prop `withResolution`.
- **Recomendación técnica:** Eliminar la exigencia de `resolution_number` para notas crédito en `fiscal/mod.rs:295`, exigiendo únicamente prefijo y consecutivo válido.

#### [F-09] Desfase de zona horaria (UTC vs. `America/Bogota`) en fecha de referencia de notas crédito y vencimiento de resoluciones
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:354`
  - `backend/src/sequences.rs:60`
- **Descripción:**
  1. `fiscal/mod.rs:354` calcula `ref_date: ref_at.date_naive()` sobre `DateTime<Utc>`. Para ventas realizadas entre las 19:00 y 23:59 hora Colombia (`-05:00`, horario pico de licorerías), la fecha UTC es del **día siguiente**, generando una `BillingReference` con fecha distinta a la de la factura original (causa rechazo DIAN).
  2. `sequences.rs:60` evalúa `valid_until < current_date` en PostgreSQL (zona horaria del servidor, normalmente UTC en Docker), bloqueando ventas 5 horas antes de la medianoche del último día de vigencia real en Colombia.
- **Evidencia reproducible:** `fiscal/mod.rs:35,354`: `ref_at: DateTime<Utc>` -> `ref_at.date_naive()`. `sequences.rs:60`: `coalesce(valid_until < current_date, false)`.
- **Recomendación técnica:** Convertir siempre a `America/Bogota` (`FixedOffset::west_opt(5 * 3600)` o `b.timezone` en SQL: `(now() at time zone b.timezone)::date`) y congelar `issue_date` e `issue_time` locales en el snapshot al crear la venta.

#### [F-10] `order_items` no persiste el código de impuesto (`tax_code`), imposibilitando discriminar IVA 0%, INC e ICL
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/supabase/migrations/20261103000100_fase1_pos_caja.sql:124-146`
  - `backend/src/sales.rs:735-762,1382-1405`
  - `backend/src/fiscal/mod.rs:51-59,156-167`
- **Descripción:** `sales.rs` conoce el código de impuesto (`IVA19`, `IVA5`, `INC8`, `EXENTO`) al cotizar, pero al insertar en `order_items` solo guarda `tax_rate` numérico (`0.19`, `0.05`, `0.08`, `0.00`) y `tax_amount`. Se pierde la naturaleza tributaria del impuesto: no se distingue IVA `01` de INC `04` ni exento de excluido, y no existe soporte para ICL (Impuesto al Consumo de Licores, tributo `22`), crítico para el vertical de licorerías de NEXA.
- **Evidencia reproducible:** `backend/src/sales.rs:1382`: columnas insertadas en `order_items` solo incluyen `tax_rate`, sin `tax_code`.
- **Recomendación técnica:** Persistir `tax_code` (y/o desglose `taxes_json` por línea cuando apliquen múltiples tributos como IVA + ICL o bolsa plástica) en `order_items` y en el snapshot fiscal.

#### [F-11] Confusión estructural entre Factura Electrónica de Venta (FEV `01`) y Documento Equivalente POS (`20`)
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `frontend/components/pos/checkout-dialog.tsx:170,667`
  - `backend/src/sales.rs:1665-1675`
  - `backend/src/fiscal/invoice_xml.rs:65`
- **Descripción:** En caja, `checkout-dialog.tsx:667` muestra el botón `"＋ El cliente solicita factura electrónica"`. Sin embargo, `sales.rs:1667` siempre crea `doc_type = 'POS'` (Documento Equivalente POS) y nunca permite elegir FEV (`01`) frente a DEE POS (`20`). Por el contrario, `invoice_xml.rs:65` emite `<cbc:InvoiceTypeCode>01</cbc:InvoiceTypeCode>` (FEV). En Colombia (Resolución 000165), FEV y DEE POS son documentos distintos, con resoluciones, prefijos, anexos técnicos, identificadores (CUFE vs CUDE) y validaciones de comprador diferentes.
- **Evidencia reproducible:** Comparar `checkout-dialog.tsx:667` con `sales.rs:1667` (`'POS'`) y `invoice_xml.rs:65` (`01`).
- **Recomendación técnica:** Separar explícitamente el tipo de documento en `SaleRequest`, `document_sequences`, `fiscal_documents` y UI de caja (`FEV` vs `DEE_POS`), validando los requisitos del adquirente según el documento solicitado.

#### [F-12] `invoice_xml.rs` rechaza casos legales comunes en comercios colombianos
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/src/fiscal/invoice_xml.rs:24,32,148-153,184-189`
- **Descripción:**
  1. `issuer.iva_responsible != Some(true)` (línea 24): bloquea a todos los emisores **No Responsables de IVA** y contribuyentes del Régimen Simple sin IVA.
  2. `!matches!(item.rate, 5 | 19)` (línea 186): rechaza productos con IVA `0%` (exentos/excluidos) e INC `8%`.
  3. `quantity: u32` (`1..=10000`, líneas 150, 184): rechaza ventas por peso/fracción (e.g., `0.5 kg`, `1.25 kg`), funcionalidad ya existente en NEXA POS.
  4. `!i.buyer.bytes().all(|b| b.is_ascii_digit())` (línea 32): rechaza identificaciones alfanuméricas válidas en DIAN (Pasaporte `41`, documento extranjero `42`, PPT `48`).
  5. Sin soporte para descuentos (`AllowanceCharge`), propinas ni múltiples medios de pago.
- **Evidencia reproducible:** `cargo test --offline fiscal::cufe::invoice_xml::mixed_rates_preview` incluye `assert!(compute(&[line("A", 1, 100, 8)]).is_err())` (línea 285).
- **Recomendación técnica:** Levantar estas restricciones en el motor productivo usando `Decimal` (o escalado fijo con 4-6 decimales para cantidades), soporte de tarifas `0%`, `5%`, `19%`, INC, exentos/excluidos, emisores no responsables de IVA (`TaxScheme ZZ`) y tipos de documento DIAN completos.

#### [F-13] Anulación de venta (`sales::void_tx`) crea huecos silenciosos en consecutivos fiscales
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/src/sales.rs:2253-2268,2302-2310`
- **Descripción:** Si una venta se anula mientras `fiscal_documents` está `PENDIENTE` o `RECHAZADO`, `void_tx` cambia su estado a `ANULADO`, pero el consecutivo `prefix-number` ya quedó consumido en `document_sequences`. Cuando la emisión real esté activa, esto deja huecos no explicados en el rango autorizado ante la DIAN (o anula localmente un documento que pudo haberse enviado por carrera con el worker si `next_attempt_at` ya había sido reclamado).
- **Evidencia reproducible:** `sales.rs:2263-2268` permite anular si `fs == "PENDIENTE" || fs == "RECHAZADO"`, y líneas 2302-2310 actualizan a `'ANULADO'` sin verificar si hay un intento en vuelo ni reutilizar/gestionar el rango.
- **Recomendación técnica:** En modo fiscal habilitado, impedir la anulación directa una vez reservado un consecutivo fiscal (exigir emisión + nota crédito de anulación) o bloquear la fila con estado `EN_VUELO` y documentar formalmente el manejo de rechazos.

#### [F-14] Riesgo de doble transmisión por liberación prematura de bloqueo y ventana fija de 2 minutos en el worker
- **Gravedad:** `P1`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:380-415`
  - `backend/supabase/migrations/20261116000100_facturacion_electronica.sql:45-68`
- **Descripción:** `private.fiscal_claim_due` reserva documentos moviendo `next_attempt_at` +2 minutos, sin cambiar `status_id` ni registrar un token de lock/intento. Luego `process_one()` hace `tx.commit()` **antes** de la llamada HTTP/SOAP (línea 397). Si la DIAN tarda > 2 min o el proceso muere tras enviar pero antes de persistir el `TrackId`, un segundo worker (`kick()` o réplica) volverá a tomar y retransmitir el mismo documento sin consultar estado previo.
- **Evidencia reproducible:** `fiscal/mod.rs:397` libera el `FOR UPDATE` antes del `match` de transmisión; `fiscal_claim_due` vuelve a seleccionar cualquier fila cuyo `next_attempt_at <= now()`.
- **Recomendación técnica:** Persistir un registro de intento (`SENDING` / `lease_until`) antes de la llamada de red, guardar el `TrackId`/`ZipKey` apenas responda la DIAN, y ante estado incierto consultar siempre `GetStatusZip`/`GetStatus` antes de reenviar.

### Gravedad P2 — Medio (defectos de UI/integración, inconsistencias de datos y sobrecarga)

#### [F-15] Polling continuo inútil tras cada venta en producción (30 peticiones HTTP por venta)
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `frontend/components/fiscal/fiscal-status.tsx:18,25-58`
  - `frontend/components/pos/checkout-dialog.tsx:941-948,1046-1048`
- **Descripción:** Al finalizar cada venta, `checkout-dialog.tsx` monta `useOrderFiscal(response.order.id)`. Como `sales.rs` crea el documento en estado `PENDIENTE` (y `WAITING` incluye `"PENDIENTE"`), el navegador dispara `GET /v1/fiscal/orders/{id}` **cada 4 segundos durante 2 minutos** (30 requests por venta) mostrando un spinner *"Por enviar a la DIAN"*, aun cuando la emisión está desactivada en el backend y el documento jamás cambiará de estado.
- **Evidencia reproducible:** `fiscal-status.tsx:18,46-47` y `checkout-dialog.tsx:942-948` (`doc.provider` es `NULL` en documentos `PENDIENTE`, por lo que `doc.provider !== "SIMULADO"` es `true`).
- **Recomendación técnica:** Devolver en `/v1/fiscal/orders/{id}` (o en la respuesta de venta) si la emisión de la sede está activa (`issuance_enabled: boolean`) y no iniciar polling ni mostrar spinner de envío cuando esté desactivada.

#### [F-16] Etiqueta incorrecta para Notas Crédito rechazadas en UI (`"DEVOLUCION"` vs. `"NOTA_CREDITO"`)
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `frontend/components/configuracion/fiscal-screen.tsx:386`
  - `frontend/lib/api/types.ts:2361`
  - `backend/src/refunds.rs:692`
- **Descripción:** `refunds.rs:692` inserta `doc_type = 'NOTA_CREDITO'` en `fiscal_documents`, pero `fiscal-screen.tsx:386` evalúa `d.doc_type === "DEVOLUCION" ? "Nota crédito" : "POS"` y `types.ts:2361` tipa `"POS" | "DEVOLUCION" | string`. Toda nota crédito rechazada se muestra erróneamente como `"POS"`.
- **Evidencia reproducible:** Comparar `refunds.rs:692` (`'NOTA_CREDITO'`) con `fiscal-screen.tsx:386` (`"DEVOLUCION"`).
- **Recomendación técnica:** Alinear el contrato en `types.ts` y `fiscal-screen.tsx` para mapear `"NOTA_CREDITO"` (y futuros `"FEV"`, `"DEE_POS"`, `"NOTA_DEBITO"`).

#### [F-17] Auto-creación silenciosa de secuencias `POS` sin resolución DIAN en la primera venta
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `backend/src/sequences.rs:43-53`
- **Descripción:** Si una sede nunca configuró numeración fiscal, `sequences::next_tx` crea automáticamente una fila en `document_sequences` con `prefix = 'POS'`, `next_number = 1`, `resolution_number = NULL`, `range_to = NULL`, `valid_until = NULL`. Esto mezcla recibos internos no fiscales con el rango de `fiscal_documents` que luego se intentaría emitir.
- **Evidencia reproducible:** `sequences.rs:44-46`: `insert into document_sequences ... values ($1, $2, $3, $4, 1) on conflict do nothing`.
- **Recomendación técnica:** Separar la numeración de tirilla interna/comercial de la numeración fiscal autorizada DIAN, y bloquear emisión fiscal (no crear consecutivo fiscal) si no existe resolución activa y vigente.

#### [F-18] Conciliación rota entre líneas y pagos cuando existen propinas (`tip_amount`) o líneas con `line_total = 0`
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:162,402`
  - `backend/src/sales.rs:181,1230,1482`
- **Descripción:** `load_lines_for_order` filtra `oi.line_total > 0` (omitiendo ítems bonificados/100% descontados que en DIAN requieren tratamiento de muestra/regalo o descuento 100%) y `mod.rs:402` suma solo `line_total + tax_amount`, ignorando `orders.tip_amount`. Si una venta incluye propina, la suma de `payments` superará el total calculado del documento.
- **Evidencia reproducible:** `fiscal/mod.rs:162` (`and oi.line_total > 0`) y `fiscal/mod.rs:402` (no incluye `tip_amount`).
- **Recomendación técnica:** Definir y probar explícitamente el tratamiento DIAN de propinas voluntarias (fuera de base gravable / `PrepaidPayment` o concepto excluido según anexo) y de ítems con descuento 100%, garantizando conciliación al centavo entre caja y XML.

#### [F-19] Parseo frágil de decimales en `InvoicePreview` del frontend y escape XML incompleto
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `frontend/components/configuracion/fiscal-screen.tsx:306,310`
  - `backend/src/fiscal/invoice_xml.rs:5-9`
- **Descripción:**
  1. `fiscal-screen.tsx:306,310`: `Number(pesos) * 100 + Number(fraction.padEnd(2, "0"))` falla si por alguna vía llegan más de 2 decimales (e.g., `"10.125"` -> `10*100 + 125 = 1125`, es decir `11.25`).
  2. `invoice_xml.rs:5-9`: `escape()` solo reemplaza `&`, `<`, `>`, sin escapar `"` ni `'`. Aunque hoy solo se usa en texto de nodos, si se reutiliza en atributos XML (como `schemeID` o `listID`) abriría inyección/corrupción XML.
- **Evidencia reproducible:** Evaluar en JS: `const [p, f=""] = "10.125".split("."); Number(p)*100 + Number(f.padEnd(2,"0")) === 1125`.
- **Recomendación técnica:** Validar y truncar/rechazar explícitamente `fraction.length > 2` con regex estricta en frontend; usar un escritor XML estructurado (`quick-xml` o escape completo de `& < > " '`) en backend.

#### [F-20] `private.fiscal_claim_due` (`SECURITY DEFINER`) otorgada al rol `authenticated` y `/v1/fiscal/test` sin restricción de rol admin
- **Gravedad:** `P2`
- **Archivos y líneas:**
  - `backend/supabase/migrations/20261116000100_facturacion_electronica.sql:45-70`
  - `backend/src/fiscal/mod.rs:915-931`
- **Descripción:**
  1. `private.fiscal_claim_due` es `SECURITY DEFINER` y opera sobre documentos de **todos los tenants**, pero tiene `GRANT EXECUTE ... TO authenticated`. Aunque el backend hoy es el único cliente de PostgreSQL, cualquier sesión o herramienta conectada como `authenticated` podría enumerar `tenant_id`/`branch_id` ajenos y retrasar sus reintentos.
  2. `POST /v1/fiscal/test` solo exige `Action::Read` (a través de `settings()`), permitiendo que un cajero invoque pruebas de conexión/estado del proveedor.
- **Evidencia reproducible:** `20261116000100_facturacion_electronica.sql:70` y `fiscal/mod.rs:920`.
- **Recomendación técnica:** Crear un rol de BD dedicado para workers (`nexa_worker`) y revocar `EXECUTE` de `authenticated`; restringir `POST /v1/fiscal/test` a `scope.is_admin()` (o eliminarlo si ya no se usa).

---

### Gravedad P3 — Bajo (deuda técnica, UX y limpieza)

#### [F-21] Pantalla de configuración solo muestra documentos `RECHAZADO` y omite cola `PENDIENTE`/`EN_PROCESO`/`ACEPTADO`
- **Gravedad:** `P3`
- **Archivos y líneas:** `frontend/components/configuracion/fiscal-screen.tsx:357-400`
- **Descripción:** `RejectedDocuments` solo consulta `status = "RECHAZADO"`, y cuando no hay rechazados muestra *"Todo lo que se envió fue aceptado o está en camino"*, mensaje engañoso mientras la emisión está desactivada y todos los documentos permanecen `PENDIENTE`. Además, en `sales-screen.tsx:435` / `fiscal-status.tsx:120-130` sigue activo el botón `"Corrige los datos, reintentar"` que hoy siempre devuelve error desde el backend.
- **Recomendación técnica:** Mostrar resumen de estados (`PENDIENTE`, `EN_PROCESO`, `ACEPTADO`, `RECHAZADO`) con filtro en `fiscal-screen.tsx` y deshabilitar/ocultar el botón de reintento cuando la emisión esté apagada.

#### [F-22] Código muerto y mock desalineado tras remoción de MATÍAS
- **Gravedad:** `P3`
- **Archivos y líneas:**
  - `backend/src/fiscal/mod.rs:551,915-931` (`POST /v1/fiscal/test`)
  - `frontend/lib/api/index.ts:415,3629-3635` (`provider: "SIMULADO"`, `api.fiscal.test`)
  - `backend/supabase/migrations/20261116000100_facturacion_electronica.sql:15` (`provider_client_id`)
- **Descripción:** Quedan remanentes del diseño anterior basado en proveedor externo.
- **Recomendación técnica:** Limpiar endpoints/campos sin uso al introducir el nuevo contrato del motor fiscal propio y actualizar `defaultFiscalSettings` a `provider: "NEXA"`.

#### [F-23] Documentación histórica contradictoria sobre MATÍAS
- **Gravedad:** `P3`
- **Archivos y líneas:** `docs/plan-venta/prompts/A1-matias-sandbox.md`, `docs/plan-venta/01-HOJA-DE-RUTA.md`, `docs/nexa-redisenio/BASE-TECNICA.md`
- **Descripción:** Varios documentos del repositorio aún instruyen probar o mantener `matias.rs`, lo cual contradice `docs/diseno/plan-fiscal-propio.md` y la eliminación de `matias.rs`.
- **Recomendación técnica:** Marcar explícitamente dichos documentos como históricos/supersedidos por `docs/diseno/plan-fiscal-propio.md`.

#### [F-24] Copias completas sin rastrear del frontend en el árbol de trabajo
- **Gravedad:** `P3`
- **Archivos y líneas:** `frontend/qa-panel-39948/`, `frontend/qa-panel-39948b/`
- **Descripción:** Existen dos copias temporales completas del directorio `frontend/` dentro del repositorio Git (sin rastrear), con archivos duplicados de `fiscal-screen.tsx` y `lib/api/`.
- **Recomendación técnica:** Eliminar esos directorios temporales o agregarlos a `.gitignore` para evitar confusiones y commits accidentales.

---

## 9. Diferencias entre el funcionamiento actual y el requerido para habilitación DIAN

| Requisito DIAN (Res. 000165 / FEV 1.9 / DEE POS 1.0) | Estado en NEXA POS hoy | Brecha |
|---|---|---|
| **1. Perfil completo del emisor (NIT, DV, razón social, tipo persona, responsabilidades `O-48`/`R-99-PN`, CIIU, municipio DANE, dirección, correo)** | Solo `name`, `business_name`, `nit`, `dv`, `iva_responsible` en `tenants` + `pos_address` en `fiscal_settings`. | **Crítica** (F-06) |
| **2. Configuración de software DIAN por emisor y ambiente (`SoftwareID`, `PIN`, `TestSetId`, `Ambiente 1/2`)** | No existe en BD ni backend ni UI. | **Crítica** (F-06) |
| **3. Resoluciones DIAN (`resolution_number`, `prefix`, `range_from`, `range_to`, `valid_from`, `valid_until`, `technical_key`)** | Falta `range_from`, `technical_key` y soporte de múltiples resoluciones por sede; `valid_until` usa UTC. | **Crítica** (F-06, F-09) |
| **4. Separación FEV (`01`) vs. DEE POS (`20`) y notas (`91`/`92`/`94`)** | Caja siempre encola `POS`; borrador genera `01`; no hay notas débito ni selección en caja. | **Alta** (F-11) |
| **5. Snapshot fiscal inmutable al confirmar la venta** | No existe; `build()` consulta tablas vivas. | **Crítica** (F-07) |
| **6. Cálculo de CUFE (FEV) y CUDE (DEE POS y Notas)** | CUFE implementado y probado (solo `Test` fuera de `cfg!(test)`); CUDE no implementado. | **Crítica** (F-01, F-02) |
| **7. XML UBL 2.1 conforme a XSD y reglas de negocio DIAN** | Solo borrador mínimo sin `UBLExtensions`, `DianExtensions`, `PaymentMeans`, datos completos de partes ni validación XSD. | **Crítica** (F-05) |
| **8. Impuestos colombianos (IVA 0/5/19%, exento/excluido, INC 8%, ICL licores, descuentos, cantidades decimales)** | `order_items` no guarda `tax_code`; `invoice_xml.rs` solo acepta IVA 5/19% y enteros sin descuentos. | **Alta** (F-10, F-12) |
| **9. Firma digital XAdES-EPES con certificado `.p12`/`.pfx` por emisor** | No implementada; sin custodia/cifrado de certificados. | **Crítica** (F-03) |
| **10. Empaquetado ZIP + SOAP WS-Security (`SendTestSetAsync`, `SendBillSync`, `GetStatusZip`)** | No implementado. | **Crítica** (F-04) |
| **11. Procesamiento de `ApplicationResponse`, `AttachedDocument`, PDF y QR oficial DIAN** | No implementado (solo renderizado de `qr_svg` si llega `qr_url`). | **Crítica** (F-04) |
| **12. Idempotencia de transmisión y recuperación ante timeouts** | Worker libera lock antes de red y no persiste estado en vuelo ni `TrackId`. | **Alta** (F-14) |
| **13. Contingencia y anulación conforme a normativa** | No hay contingencia; `void_tx` deja huecos en consecutivos. | **Alta** (F-13) |
| **14. Modelo legal multiempresa (Software Propio vs. Adquirido vs. Proveedor Tecnológico — Concepto DIAN 13246)** | Identificado en `docs/diseno/plan-fiscal-propio.md`, pendiente de cierre jurídico. | **Prerrequisito legal** |

---

## 10. Dependencias entre problemas

```mermaid
flowchart LR
    F06["F-06 Esquema BD<br/>Emisor/Software/Resoluciones"] --> F07["F-07 Snapshot inmutable"]
    F10["F-10 tax_code en order_items"] --> F07
    F11["F-11 Separar FEV vs DEE POS"] --> F07
    F09["F-09 Zona horaria COT"] --> F07
    F12["F-12 Reglas IVA/INC/Decimales"] --> F05["F-05 XML UBL 2.1 completo"]
    F07 --> F02["F-02 Conectar ventas -> Motor XML/CUFE"]
    F05 --> F02
    F02 --> F03["F-03 Firma XAdES-EPES + Certificados"]
    F03 --> F04["F-04 ZIP + SOAP WS-Security DIAN"]
    F14["F-14 Lock/TrackId idempotente"] --> F04
    F04 --> F01["F-01 Desbloquear motor por ambiente"]
    F08["F-08 Quitar resolución en NC"] --> F02
    F13["F-13 Huecos en anulación"] --> F01
    F17["F-17 Secuencia sin resolución"] --> F01
```

---

## 11. Orden recomendado de corrección

### Fase 0 — Higiene y correcciones inmediatas (bajo riesgo, sin activar emisión)
1. **F-15:** Evitar polling de 2 minutos en `checkout-dialog.tsx` / `useOrderFiscal` cuando la emisión esté desactivada.
2. **F-16, F-21:** Corregir etiqueta `NOTA_CREDITO` en `fiscal-screen.tsx` y `types.ts`, y alinear controles de reintento/estados en UI.
3. **F-19:** Corregir parseo decimal en `InvoicePreview` y escape XML completo.
4. **F-20, F-22, F-24:** Limpiar `POST /v1/fiscal/test` (o restringir a admin), alinear mock, y remover directorios temporales `frontend/qa-panel-39948*`.

### Fase 1 — Cimientos de dominio y base de datos multiempresa
5. **F-06:** Diseñar y migrar esquema fiscal completo (`fiscal_issuers`, `fiscal_resolutions` con `range_from` y `technical_key`, bóveda/referencia de certificados por `tenant_id` + `environment`, `fiscal_transmission_attempts`).
6. **F-10, F-09, F-18:** Persistir `tax_code` (y soporte multi-tributo) en `order_items`, corregir todas las fechas/vigencias a `America/Bogota`, y definir conciliación de propinas e ítems bonificados.
7. **F-11, F-17:** Separar explícitamente `FEV` vs. `DEE_POS` en caja y secuencias; evitar auto-crear secuencias fiscales sin resolución.
8. **F-07, F-08, F-13:** Congelar snapshot fiscal inmutable al confirmar ventas/devoluciones, eliminar la exigencia de resolución en notas crédito y blindar `sales::void_tx` frente a consecutivos fiscales.

### Fase 2 — Motor UBL 2.1 + CUFE/CUDE validado contra XSD
9. **F-05, F-12, F-02:** Implementar generador UBL 2.1 completo para **FEV 1.9** (primero, según `plan-fiscal-propio.md`), luego Notas Crédito/Débito (`91`/`92`) y posteriormente **DEE POS 1.0** (`20` + `94` con CUDE). Integrar validación XSD oficial DIAN en pruebas automatizadas.

### Fase 3 — Firma XAdES-EPES, custodia de certificados y transporte DIAN
10. **F-03:** Implementar y verificar independientemente firma XAdES-EPES y custodia segura de certificados `.p12`/`.pfx` por emisor y ambiente.
11. **F-04, F-14:** Implementar empaquetado ZIP, cliente SOAP WS-Security (`SendTestSetAsync`, `GetStatusZip`, `SendBillSync`), máquina de estados con `TrackId` y consulta obligatoria ante timeouts, almacenamiento de `ApplicationResponse` y generación de `AttachedDocument`, PDF y QR oficial.

### Fase 4 — Habilitación controlada (1 emisor piloto)
12. **F-01:** Retirar el candado `cfg!(test)` en favor de banderas por emisor y ambiente (`HABILITACION` → completar Set de Pruebas oficial DIAN → revisión tributaria/legal Concepto 13246 → autorización explícita para `PRODUCCION`).
