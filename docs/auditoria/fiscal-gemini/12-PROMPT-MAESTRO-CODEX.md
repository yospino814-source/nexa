# Prompt Maestro para Codex — Ejecución de Correcciones e Implementación Fiscal DIAN en NEXA POS

> **Instrucción de uso:** Copia y pega el bloque íntegro debajo de la línea divisoria directamente en Codex apuntando a la raíz del repositorio `nexa/`. Ejecuta por etapas y no avances de etapa sin cumplir los criterios de salida verificables.

---

```markdown
Eres el ingeniero principal de software encargado de corregir los hallazgos de la auditoría integral del módulo de facturación electrónica de NEXA POS y llevar el sistema hasta la preparación técnica para el Set de Pruebas oficial de habilitación DIAN (Colombia).

## 1. Contexto obligatorio (leer antes de editar código)
Lee primero en el repositorio:
1. `AGENTS.md` y `README.md`.
2. `docs/auditoria/fiscal-gemini/00-RESUMEN-EJECUTIVO.md`
3. `docs/auditoria/fiscal-gemini/09-BACKLOG-CODEX.md`
4. `docs/auditoria/fiscal-gemini/10-MATRIZ-CUMPLIMIENTO-FINAL.csv`
5. `docs/auditoria/fiscal-gemini/11-PLAN-HABILITACION-DIAN.md`
6. Según la tarea en curso, consulta el informe específico con evidencia y líneas afectadas:
   - Arquitectura y flujo fiscal: `docs/auditoria/fiscal-gemini/01-auditoria-general.md`
   - Normativa DIAN y SaaS: `docs/auditoria/fiscal-gemini/02-requisitos-dian.md` y `02-matriz-cumplimiento.csv`
   - Precisión matemática (10.000 casos): `docs/auditoria/fiscal-gemini/04-auditoria-matematica.md` y `generador_auditoria_matematica.py`
   - Repositorios reutilizables y XSD DIAN 2026: `docs/auditoria/fiscal-gemini/05-comparativa-repositorios.md`, `05-validacion-xml.md` y `05-componentes-reutilizables.csv`
   - QA Playwright / UX: `docs/auditoria/fiscal-gemini/06-pruebas-playwright.md` y `06-problemas-ux.csv`
   - PostgreSQL multiempresa, RBAC y concurrencia: `docs/auditoria/fiscal-gemini/07-postgresql-multiempresa.md`, `07-matriz-permisos.csv`, `07-pruebas-concurrencia.md` y `pruebas_multiempresa_concurrencia.mjs`

## 2. Reglas inquebrantables (Guardrails)
1. **Nunca** modifiques, conectes ni ejecutes scripts contra la base de datos de producción ni contra el VPS. Usa exclusivamente PostgreSQL local/efímero (`temporary-postgres.mjs` o Docker local).
2. **Nunca** uses datos reales de clientes, NITs reales no autorizados ni certificados `.p12` productivos en tests o commits.
3. **Nunca** expongas ni imprimas en logs llaves privadas, passphrases `.p12`, `software_pin`, `technical_key` ni secretos de entorno.
4. **No** introduzcas `f32`/`f64` (Rust) ni aritmética decimal en `float64` (TypeScript) para cálculos de dinero o impuestos. Usa `rust_decimal::Decimal` o centavos enteros `i64`/`u64`.
5. **Preserva** las fortalezas confirmadas por la auditoría:
   - Aislamiento RLS por `organization_id` (0 fugas cross-tenant).
   - Concurrencia exacta de consecutivos sin duplicados ni huecos.
   - Preservación íntegra de documentos históricos `ACEPTADO` en migraciones.
6. **No** declares que NEXA está "listo para DIAN" ni "habilitado" hasta que exista evidencia oficial de estado `Habilitado` en el portal DIAN (Set de Pruebas `T-10`).
7. **No** copies código externo sin auditarlo línea por línea ni mezcles licencias incompatibles.
   - **Permitido (Apache-2.0, tras revisión):**
     - `VulnerablePlanet/Dian-Service` (commit `dd59b993`): `crypto-signer` (`c14n.rs`, `xades.rs`, `wssec.rs` — **verificando el SHA-256 real del PDF de Política de Firma DIAN v2**) y `dian-soap-client` (`client.rs`, `soap.rs`). **NO copiar** su `cufe.rs` (usa `f64`).
     - `alvarojhr/facturacion-dian-api` (commit `d155047c`): portar a Rust fórmulas/vectores de CUDE (sec. 11.1.4), CUDE eventos (sec. 11.5), `SoftwareSecurityCode`, nomenclatura ZIP/XML, reglas DEE POS (`DEAN02`), parser `ApplicationResponse` y estructura `AttachedDocument`.
   - **Prohibido copiar:** `apidian` (contradicción de licencia MIT vs. LGPL-3.0), `PyDian` (stub vacío) y `dian-kit/cufe.ts` (bug en tarifas mixtas + `float64`).

## 3. Orden estricto de ejecución por etapas

Ejecuta **una tarea (o sub-lote coherente) a la vez**, creando pruebas automatizadas para cada tarea antes de pasar a la siguiente:

### Etapa 0 — Correcciones rápidas y saneamiento (Quick Wins, sin riesgo)
1. **`T-11` (P1):** Corregir `backend/src/routes/customers.rs:51-77` (`compute_missing_fiscal`) para cumplir Res. DIAN 000202/2025 (no exigir `city_code` ni `billing_address`).
2. **`T-12` (P1):** Eliminar exigencia de `resolution_number` para Notas Crédito en `backend/src/fiscal/mod.rs:294-297`.
3. **`T-13` (P1):** Cambiar UTC a `America/Bogota` (`-05:00`) en `backend/src/fiscal/mod.rs:354` (`ref_date`) y `backend/src/routes/sequences.rs:60` (`valid_until`).
4. **`T-24` (P2):** Restringir `POST /v1/fiscal/test` a `scope.is_admin()` (o eliminarlo) y crear rol BD `nexa_worker` revocando `EXECUTE` de `authenticated` sobre `private.fiscal_claim_due`.
5. **`T-20` y `T-21` (P1):** Corregir en `frontend/components/configuracion/fiscal-screen.tsx` y `settings-screen.tsx`:
   - Desaparición de `"Guardado."` por remount del `key` en línea 73 (`UX-01`).
   - Enlace `"Revisar datos del negocio →"` → `/configuracion/negocio?tab=negocio` y lectura de `?tab=` (`UX-02`).
   - Error opaco `"validation: Revisar emisor y producto"` → `field_errors` claros (`UX-03`).
   - `Rango hasta = 0` rechazado con error explícito en UI y HTTP 422 en backend (`UX-04`).
   - Parseo `unit_cents` con >2 decimales (`"200.842"` nunca debe convertirse en `$208.42`).

### Etapa 1 — Fundamentos de datos, precisión tributaria y snapshot inmutable
6. **`T-01` (P0):** Migración aditiva con RLS para `fiscal_issuers`, `fiscal_resolutions` (`range_from`, `range_to`, `technical_key`), `fiscal_certificates` y `fiscal_transmission_attempts`.
7. **`T-03` (P0):** Persistir `tax_code` en `order_items` y levantar restricciones de `invoice_xml.rs` (IVA `0/5/19%`, INC `04`, ICL, descuentos, cantidades `Decimal`, emisores no responsables IVA, IDs alfanuméricos).
8. **`T-16` (P1):** Aplicar `money()` a `PromoKind::Fijo` (`backend/src/pricing.rs:341,431`), unificar redondeo fiscal a `MidpointNearestEven` (`ROUND_HALF_EVEN`) y validar tolerancia DIAN `<= $2.00` por grupo.
9. **`T-15` (P1):** Corregir impuesto de devoluciones parciales en `backend/src/routes/refunds.rs:256-263` (`round_half_even(refund_line_total * tax_rate)` con cierre exacto en última devolución parcial).
10. **`T-17` (P1):** Conciliar `orders.tip_amount` (excluida de `LineExtensionAmount`/`PayableAmount`) e ítems gratuitos (`line_total = 0` con `PricingReference`) en `backend/src/fiscal/mod.rs:162,402`.
11. **`T-14` (P1):** Separar `FEV (01)` vs. `DEE POS (20)` vs. `INTERNAL_RECEIPT` en caja, `document_sequences` y `fiscal_documents`; impedir auto-creación de secuencias fiscales sin resolución en `sequences.rs:43-53`.
12. **`T-02` (P0):** Congelar `snapshot_json` inmutable en `fiscal_documents` dentro de la transacción de venta/devolución; leer exclusivamente del snapshot al emitir/reintentar.

### Etapa 2 — Motor UBL 2.1, CUFE/CUDE y validación XSD oficial DIAN 2026
13. **`T-04` (P0):** Exponer `Environment::Production` fuera de `#[cfg(test)]` en `cufe.rs` e implementar CUDE (sec. 11.1.4), CUDE eventos (sec. 11.5) y `SoftwareSecurityCode`.
14. **`T-26` (P2) + `T-05` (P0):** Reemplazar concatenación manual y `escape()` por `quick-xml::Writer` e implementar serializador UBL 2.1 completo para FEV (`01`), NC (`91`) y ND (`92`) cumpliendo las 15 reglas faltantes de `05-validacion-xml.md` (`UBLExtensions`, `DianExtensions`, `PaymentMeans`, datos completos de partes, fabricante NEXA Art. 11 num. 18, `BillingReference`, QR oficial). Integrar validación XSD automática en CI contra `Caja-de-herramientas-FE_V19_v2026.zip`.

### Etapa 3 — Firma XAdES-EPES, SOAP WS-Security, Worker idempotente y Conservación
15. **`T-06` (P0):** Implementar firma `XAdES-EPES` (C14N 1.0, RSA-SHA256, SHA-256 verificado del PDF de Política de Firma DIAN v2) + bóveda cifrada AES-256-GCM para `.p12`/`.pfx` por emisor y ambiente.
16. **`T-07` (P0):** Implementar empaquetado ZIP DIAN, cliente SOAP 1.2 WS-Security (`SendTestSetAsync`, `SendBillSync`, `GetStatusZip`, `GetStatus`, `GetNumberingRange`) y parser `ApplicationResponse`.
17. **`T-08` (P0):** Eliminar candado `cfg!(test)` en `backend/src/fiscal/mod.rs:412`, controlar emisión por `emission_mode` (`DISABLED`/`HABILITACION`/`PRODUCCION`), implementar lease `EN_PROCESO` y recuperación idempotente por `TrackId` + `GetStatusZip`.
18. **`T-18` (P1):** Bloquear `sales::void_tx` sobre ventas con documento fiscal emitido (forzar Nota Crédito) e implementar contingencias DIAN tipo `03`/`04`.
19. **`T-19` (P1):** Implementar DEE POS v1.0 (Caja v1.3, tipo `20`, CUDE, regla `DEAN02` contado, Nota de Ajuste `94`) y representación gráfica PDF + tirilla térmica 80mm con QR oficial.
20. **`T-09` (P0):** Implementar `fiscal_artifacts` (XML firmado, `ApplicationResponse`, `AttachedDocument` validado contra `UBL-AttachedDocument-2.1.xsd`, PDF + SHA-256) y entrega por correo reintentable.

### Etapa 4 — Pulido P2/P3 y verificación integral
21. **`T-22`, `T-23`, `T-25`, `T-27`, `T-28` (P2):** Eliminar polling innecesario en `useOrderFiscal`, corregir `"DEVOLUCION"` → `"NOTA_CREDITO"`, quitar `float64` en checkout/API, corregir solapamiento FAB NEXI + botones `>= 44px`, eliminar errores de consola Next.js 16 y 403 en `/api/v1/branches`.
22. **`T-29`, `T-30`, `T-32` (P3):** Mejoras UX menores, limpieza de `provider_client_id`/mocks MATÍAS/`qa-panel-39948*`, y `404` antes de `409` en `/retry`. (`T-31` opcional tras habilitación).

## 4. Comandos obligatorios de verificación (Definition of Done por tarea)
Antes de dar por cerrada cada etapa, ejecuta y reporta el resultado real de:
1. **Backend Rust:**
   - `cargo check --offline`
   - `cargo test --offline fiscal -- --nocapture`
   - Tests nuevos específicos de la tarea (CUFE/CUDE, XAdES, mock SOAP, snapshot inmutable, `refunds.rs`, `pricing.rs`).
2. **Frontend TypeScript:**
   - `npx tsc --noEmit`
   - `npm run lint`
3. **Precisión matemática (tras Etapa 1):**
   - `python docs/auditoria/fiscal-gemini/generador_auditoria_matematica.py` (semilla `20261215`, 10.000 casos) — objetivo: `0` discrepancias injustificadas.
4. **Validación XSD oficial DIAN 2026 (tras Etapa 2):**
   - Validar los XML generados (`01`, `91`, `92`, `20`, `94`, `AttachedDocument`) contra los XSD oficiales vigentes con `0` errores.
5. **Multiempresa, Migraciones, RBAC y Concurrencia (tras Etapa 0, 1 y 3):**
   - Ejecutar `node docs/auditoria/fiscal-gemini/pruebas_multiempresa_concurrencia.mjs` contra PostgreSQL efímero — objetivo: `54/54` RBAC PASS, `13/13` infra+concurrencia PASS, `0` fugas cross-tenant.
6. **Playwright E2E + 6 resoluciones (tras Etapa 0 y 4):**
   - Verificar `0` errores de consola, `0` 403/500 inesperados, `0` solapamientos de FAB y `100%` de los flujos de configuración y borrador fiscal aprobados.

## 5. Formato de reporte por cada tarea completada
Para cada `T-XX` completada, reporta de forma concisa:
- ID de tarea y archivos modificados/creados.
- Migración SQL creada (si aplica) y verificación sobre BD vacía + BD con datos históricos.
- Salida exacta de las pruebas ejecutadas (aprobadas / fallidas).
- Confirmación explícita de no regresión en RLS, concurrencia y aritmética decimal.
```