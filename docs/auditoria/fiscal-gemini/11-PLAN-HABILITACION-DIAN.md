# Plan Técnico de Habilitación DIAN — NEXA POS

**Objetivo:** Alcanzar la habilitación verificable ante la DIAN para **1 emisor piloto** en Factura Electrónica de Venta (**FEV v1.9**) primero, y posteriormente habilitar Documento Equivalente Electrónico POS (**DEE v1.0 / Caja v1.3**) y expansión multiempresa controlada.

> **Regla de oro:** No declarar NEXA listo para producción ni activar emisión a clientes sin evidencia documental del cambio de estado a **"Habilitado"** en `catalogo-vpfe-hab.dian.gov.co`, cierre de concepto jurídico (Concepto DIAN 013246/2025) y revisión tributaria.

---

## Ruta crítica por etapas (con puertas de salida verificables)

```mermaid
flowchart LR
    E0["Etapa 0<br/>Correcciones rápidas<br/>T-11..T-13, T-20..T-28"] --> E1["Etapa 1<br/>BD Multiempresa y Snapshot<br/>T-01, T-02, T-03, T-14..T-18"]
    E1 --> E2["Etapa 2<br/>Motor UBL 2.1 + CUFE/CUDE + XSD<br/>T-04, T-05"]
    E2 --> E3["Etapa 3<br/>Firma XAdES-EPES + SOAP DIAN<br/>T-06, T-07, T-08"]
    E3 --> E4["Etapa 4<br/>Conservación + Piloto Habilitación FEV<br/>T-09, T-10 (8 FEV + 1 ND + 1 NC)"]
    E4 --> E5["Etapa 5<br/>DEE POS 1.0 + Producción Piloto<br/>T-19 + Monitoreo"]
```

### Etapa 0 — Estabilización inmediata y cumplimiento básico (sin activar emisión)
- **Tareas:** `T-11`, `T-12`, `T-13`, `T-20`, `T-21`, `T-22`, `T-23`, `T-24`, `T-25`, `T-26`, `T-27`, `T-28`.
- **Puerta de salida:** `cargo test --offline` verde, `npx tsc --noEmit` + `npm run lint` verdes, 0 polling inútil en ventas con emisión apagada, `customers.rs` conforme a Res. 000202/2025, `POST /v1/fiscal/test` bloqueado a no-admins, `0` bugs de UX `UX-01`..`UX-08`.

### Etapa 1 — Cimientos de base de datos multiempresa y precisión monetaria
- **Tareas:** `T-01`, `T-02`, `T-03`, `T-14`, `T-15`, `T-16`, `T-17`, `T-18`.
- **Migraciones requeridas:** Tablas `fiscal_issuers`, `fiscal_resolutions`, `fiscal_certificates`, `fiscal_transmission_attempts`, columnas `order_items.tax_code` y `fiscal_documents.snapshot_json` / `environment` / `track_id` / `cufe`.
- **Puerta de salida:** Migraciones aplicadas sobre base vacía y base histórica MATÍAS sin pérdida; 10.000 casos del motor matemático con `0` discrepancias internas no justificadas; aislamiento RLS verificado para las nuevas tablas con `pruebas_multiempresa_concurrencia.mjs`.

### Etapa 2 — Motor UBL 2.1 FEV 1.9 + CUFE/CUDE validado por XSD en CI
- **Tareas:** `T-04`, `T-05`.
- **Puerta de salida:**
  - Vectores oficiales DIAN aprobados para CUFE (sec. 11.2), CUDE (sec. 11.1.4), CUDE eventos (sec. 11.5) y `SoftwareSecurityCode`.
  - XMLs generados para `Invoice (01)`, `CreditNote (91)` y `DebitNote (92)` validan con **0 errores** contra `Caja-de-herramientas-FE_V19_v2026.zip` (`SHA-256: 868BC7AC...77E5`) y cumplen las 15 reglas de negocio FEV 1.9 previamente fallidas.

### Etapa 3 — Firma XAdES-EPES, custodia de certificados y cliente SOAP DIAN
- **Tareas:** `T-06`, `T-07`, `T-08`.
- **Puerta de salida:**
  - SHA-256 real del PDF oficial de Política de Firma DIAN v2 verificado y fijado en código.
  - Firma XAdES-EPES verificada por implementador independiente (`xmlsec1` / validador externo); XML alterado, certificado vencido o NIT distinto fallan determinísticamente.
  - Pruebas de contrato SOAP (`SendTestSetAsync`, `GetStatusZip`, `SendBillSync`) contra servidor mock + pruebas de timeout/idempotencia sin doble transmisión.

### Etapa 4 — Conservación documental, cierre legal y Set de Pruebas oficial FEV (1 emisor piloto)
- **Tareas:** `T-09`, `T-10`.
- **Puerta de salida obligatoria antes de producción:**
  1. Concepto jurídico escrito sobre encuadre SaaS (`Concepto DIAN 013246/2025` vs. `Art. 616-4 E.T.`) y política de custodia de certificados `.p12`.
  2. Emisor piloto con RUT actualizado, certificado ONAC vigente, `SoftwareID`, `PIN` y `TestSetId` en ambiente `2` (`vpfe-hab.dian.gov.co`).
  3. Envío y validación consecutiva sin error de **8 Facturas Electrónicas, 1 Nota Débito y 1 Nota Crédito** con `ApplicationResponse` `"Documento validado por la DIAN"` archivado junto al XML firmado, `AttachedDocument` y PDF con QR oficial.
  4. Estado **"Habilitado"** confirmado en portal DIAN + resolución de numeración definitiva en MUISCA.

### Etapa 5 — Documento Equivalente Electrónico POS (DEE 1.0) y escalado controlado
- **Tareas:** `T-19`, `T-29`, `T-30`, `T-31`, `T-32`.
- **Puerta de salida:** Validación contra Caja de Herramientas DEE v1.3, regla `DEAN02` (contado), Nota de Ajuste tipo `94`, set de pruebas DEE POS aprobado en habilitación, y monitoreo operativo + respaldos restaurables probados antes de incorporar un segundo emisor.
