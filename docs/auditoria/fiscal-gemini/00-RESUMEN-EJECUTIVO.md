# Resumen Ejecutivo — Auditoría Integral de Facturación Electrónica NEXA POS

**Fecha:** 2026-12-16  
**Alcance consolidado:** Auditoría general de arquitectura (`01`), requisitos normativos DIAN y modelo SaaS (`02`), precisión matemática con 10.000 casos (`04`), comparativa de 5 repositorios públicos + validación XSD oficial DIAN 2026 (`05`), QA E2E/UX con Playwright en 6 resoluciones (`06`), y pruebas defensivas PostgreSQL multiempresa, RBAC, migraciones y concurrencia (`07`).  
**Restricción cumplida:** Ningún archivo de código productivo fue modificado durante la auditoría.

---

## 1. Veredicto ejecutivo

**NEXA POS NO está listo para habilitación ni emisión electrónica ante la DIAN.**

- **Cumplimiento estricto frente a los 25 requisitos DIAN verificados:** **0.0% (0 / 25)** (`5` parciales = `20.0%`, `20` no cumplidos = `80.0%`; índice ponderado técnico `10.0%`).
- **Motivo principal:** La dependencia externa de MATÍAS fue retirada correctamente del código activo (`backend/src/fiscal/matias.rs` eliminado), y el motor propio actual consiste únicamente en un prototipo aislado de CUFE (`cufe.rs`) y borrador XML en memoria (`POST /v1/fiscal/preview`), desconectado del flujo de ventas, con el worker bloqueado en `cfg!(test)` y sin firma XAdES-EPES, certificados `.p12`, transporte SOAP/WS-Security, CUDE, notas débito ni conservación documental.
- **Fortalezas confirmadas que sí deben conservarse:**
  1. **Aislamiento multiempresa/multisede en PostgreSQL (RLS):** 0 fugas cross-tenant verificadas en 54 pruebas HTTP/JWT reales sobre 3 negocios y 4 roles.
  2. **Integridad transaccional y concurrencia en caja:** 100% de las pruebas de concurrencia aprobadas sobre PostgreSQL 18 (2 cajeros simultáneos, 10 ventas concurrentes, doble clic idempotente, mismo prefijo en 2 negocios, agotamiento exacto del último consecutivo y rollback sin huecos).
  3. **Migraciones limpias y preservación histórica:** 34 migraciones aplican sin error; `20261215000100_nexa_fiscal.sql` migra configuraciones MATÍAS a `NEXA` apagado preservando intactos los documentos históricos `ACEPTADO`.
  4. **Aritmética decimal/entera en backend:** `cufe.rs` (centavos `u64`, pasa vector oficial DIAN FEV 1.9 sec. 11.2) y `pricing.rs` (`rust_decimal::Decimal`) evitan `f64` en el núcleo de cálculo.

---

## 2. Consolidación cuantitativa (sin duplicados)

| Indicador | Valor verificado |
|---|---:|
| **Número total de problemas/tareas únicas consolidadas** | **32** (`T-01` a `T-32`) |
| **Problemas críticos / bloqueantes (`P0`)** | **10** (`T-01` a `T-10`) |
| **Alta prioridad (`P1`)** | **11** (`T-11` a `T-21`) |
| **Prioridad media (`P2`)** | **7** (`T-22` a `T-28`) |
| **Mejoras posteriores / limpieza (`P3`)** | **4** (`T-29` a `T-32`) |
| **Errores reales en código existente** | **21** |
| **Funcionalidades faltantes para habilitación DIAN** | **8** |
| **Mejoras opcionales / limpieza** | **3** |

### Resumen de pruebas ejecutadas

| Suite | Aprobadas | Fallidas / Hallazgos | Bloqueadas (sin implementación) |
|---|---:|---:|---:|
| Backend Rust + PostgreSQL 18 efímero (`fiscal`) | 9 | 0 | Transmisión real DIAN (bloqueada en `cfg!(test)`) |
| Validación XSD oficial DIAN 2026 (`UBL-Invoice-2.1.xsd`) | 2 (XSD + control negativo) | 15 reglas de negocio DIAN FEV 1.9 | Firma XAdES-EPES y `ApplicationResponse` |
| Motor matemático independiente (`10.000` casos, semilla `20261215`) | 10.000 ejecutados | 12 categorías de divergencia (`10.356` registros) | Precios IVA incluido, INC/ICL en XML, retenciones |
| Playwright E2E (25 flujos + 6 resoluciones en Chromium) | 18 flujos PASS + 6/6 sin overflow X | 11 problemas UX/UI (`UX-01` a `UX-11`) | Emisión real en caja |
| PostgreSQL Multiempresa, Migraciones, RBAC y Concurrencia | 13/13 infra+concurrencia + 49/54 RBAC | 2 fallos reales RBAC (`PERM-01` en `/v1/fiscal/test`) + 3 notas | Worker real con `TrackId` DIAN |

---

## 3. Decisión sobre reutilización de repositorios externos

- **Reutilizar en Rust tras auditoría y pruebas independientes:** `VulnerablePlanet/Dian-Service` (`dd59b993`, Apache-2.0) únicamente para `crypto-signer` (`c14n.rs`, `xades.rs`, `wssec.rs` — verificando el SHA-256 real del PDF de Política de Firma v2) y `dian-soap-client` (`client.rs`, `soap.rs`). **No** copiar su `cufe.rs` (usa `f64`).
- **Portar fórmulas, reglas y vectores a Rust:** `alvarojhr/facturacion-dian-api` (`d155047c`, Apache-2.0) para CUDE (sec. 11.1.4), CUDE eventos (sec. 11.5), `SoftwareSecurityCode`, nomenclatura de archivos ZIP/XML, reglas DEE POS (`DEAN02`), parseo SOAP y `AttachedDocument`.
- **Desarrollar internamente en Rust/PostgreSQL:** modelo de datos multiempresa (`fiscal_issuers`, `fiscal_resolutions`, `fiscal_certificates`, `fiscal_transmission_attempts`), snapshot inmutable, serializador UBL 2.1 con `Decimal`/centavos, worker idempotente y UI.
- **Descartar:** `PyDian` (esqueleto vacío), `apidian` (contradicción de licencia MIT vs. LGPL-3.0, PHP y POS excluido) y `dian-kit/cufe.ts` (bug en tarifas mixtas + `float64`).

---

## 4. Prerrequisito legal SaaS (Concepto DIAN 013246 de 2025)

Antes de comercializar emisión directa a múltiples negocios:
- **Confirmado:** El software adquirido se habilita por cada cliente bajo Art. 28 Res. 000165/2023 y cada cliente firma con su propio certificado digital ONAC (Art. 11 num. 14).
- **Requiere concepto jurídico formal:** Confirmar que el modelo SaaS multi-tenant (y la eventual custodia de archivos `.p12` de terceros en infraestructura de NEXA) encuadra como licenciamiento de software adquirido y no como Proveedor Tecnológico sin habilitación (Art. 616-4 E.T. y Art. 55 Res. 000165/2023).

---

## 5. Próximas 10 tareas prioritarias para Codex

1. **`T-01` (P0):** Migración del esquema fiscal multiempresa (`fiscal_issuers`, `fiscal_resolutions`, `fiscal_certificates`, `fiscal_transmission_attempts`).
2. **`T-02` (P0):** Congelar `snapshot_json` inmutable en `fiscal_documents` al confirmar ventas y devoluciones.
3. **`T-03` (P0):** Persistir `tax_code` en `order_items` y eliminar restricciones de `invoice_xml.rs` (IVA 0%, INC, ICL, decimales, descuentos, no responsables IVA).
4. **`T-11` (P1 — inmediato):** Corregir `compute_missing_fiscal` en `customers.rs` según Res. 000202/2025 (no exigir municipio ni dirección).
5. **`T-12` y `T-13` (P1 — inmediato):** Quitar exigencia de resolución en Notas Crédito y corregir zona horaria UTC → `America/Bogota` en `fiscal/mod.rs` y `sequences.rs`.
6. **`T-04` (P0):** Extender `cufe.rs` con `Environment::Production`, CUDE (sec. 11.1.4), CUDE eventos (sec. 11.5) y `SoftwareSecurityCode`.
7. **`T-05` (P0):** Implementar generador XML UBL 2.1 completo (FEV `01`, NC `91`, ND `92`) validado en CI contra los XSD oficiales DIAN 2026.
8. **`T-06` (P0):** Implementar firma digital `XAdES-EPES` y bóveda cifrada de certificados `.p12`/`.pfx` por emisor y ambiente.
9. **`T-07` y `T-08` (P0):** Implementar empaquetado ZIP + cliente SOAP WS-Security (`SendTestSetAsync`, `GetStatusZip`, `SendBillSync`) + worker idempotente con `TrackId` y desbloqueo por ambiente.
10. **`T-09` y `T-10` (P0):** Implementar conservación documental + `AttachedDocument`/PDF/QR oficial y ejecutar el Set de Pruebas oficial DIAN (8 FEV + 1 ND + 1 NC) con 1 emisor piloto.
