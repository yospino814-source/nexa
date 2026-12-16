# Auditoría PostgreSQL, Aislamiento Multiempresa, Permisos y Migraciones — NEXA POS

**Fecha:** 2026-12-16  
**Entorno:** PostgreSQL 18 efímero local (`temporary-postgres.mjs`) + `nexa-backend.exe` local (`127.0.0.1:18091`), utilizando exclusivamente registro y login normales (`POST /v1/auth/register`, `POST /v1/auth/login`, JWT Bearer) y datos 100% sintéticos.  
**Script reproducible:** `docs/auditoria/fiscal-gemini/pruebas_multiempresa_concurrencia.mjs`  
**Resultados crudos:** `docs/auditoria/fiscal-gemini/07-resultados-crudos.json`  
**Matriz completa de 54 pruebas RBAC/cross-tenant:** `docs/auditoria/fiscal-gemini/07-matriz-permisos.csv`

**Comando de reproducción:**
```bash
node nexa/docs/auditoria/fiscal-gemini/pruebas_multiempresa_concurrencia.mjs
```

---

## 1. Resumen ejecutivo

La capa de aislamiento multiempresa y multisede en PostgreSQL (**Row-Level Security con `SET LOCAL ROLE authenticated` + `public.in_scope(tenant_id, branch_id)`**) demostró ser **sólida y libre de fugas cross-tenant** en todas las pruebas ejecutadas sobre 3 negocios sintéticos (`Negocio A` con 2 sedes, `Negocio B` con 2 sedes, `Negocio C` con 1 sede) y 4 roles (`DUENO`, `ADMIN_CAJA`, `CAJERO`, `MESERO`).

Se verificaron **cero fugas de clientes, configuraciones fiscales, numeraciones, documentos ni credenciales/secretos** entre negocios o entre sedes. No obstante, se confirmaron empíricamente **2 hallazgos de permisos/diseño** que deben corregirse antes de habilitar emisión real:

1. **`PERM-01` (P2 — Confirmado en vivo):** `POST /v1/fiscal/test?branch_id=...` responde **HTTP 200** a `CAJERO` y `MESERO`, porque `fiscal/mod.rs:915-931` valida únicamente `Action::Read` en lugar de `scope.is_admin()`.
2. **`PERM-02` (P3 — Comportamiento observado):** `POST /v1/fiscal/documents/{id}/retry` responde **HTTP 409** (`"Emisión electrónica desactivada"`) a usuarios de otros tenants (`B_DUENO`, `C_DUENO`) porque el chequeo `if !cfg!(test)` ocurre antes de la consulta protegida por RLS (sin fuga ni mutación).

---

## 2. Validación de migraciones (base vacía vs. base histórica MATÍAS)

| Escenario | Migraciones aplicadas | Resultado | Evidencia verificada |
|---|---|---|---|
| **Base vacía** (`nexa_empty`) | `00_bootstrap_postgres.sql` + **34 migraciones** | **PASS** | 0 errores SQL. RLS activo (`relrowsecurity = true`) en `tenants`, `branches`, `document_sequences`, `fiscal_documents`, `fiscal_settings`, `customers` y `orders`. |
| **Base histórica con MATÍAS** (`nexa_hist`) | 32 migraciones previas → siembra sintética (`fiscal_settings` con `provider='MATIAS', enabled=true, provider_client_id='matias-cli-99'` + `fiscal_documents` `HIST-42` `ACEPTADO` `MATIAS` con CUDE 96 hex) → aplicación de `20261215000100_nexa_fiscal.sql` + `20261215000200_dispatch.sql` | **PASS** | - `fiscal_settings` migrado limpiamente a `NEXA \| false \| NULL`.<br>- Documento histórico preservado íntegro: `HIST-42 \| ACEPTADO \| MATIAS \| 96`.<br>- `UPDATE fiscal_settings SET provider='NEXA', enabled=true` **rechazado** por `fiscal_settings_provider_check`. |

---

## 3. Aislamiento multiempresa, multisede y separación de datos

| Control evaluado | Evidencia reproducible (`07-resultados-crudos.json`) | Resultado |
|---|---|---|
| **Aislamiento de `fiscal_settings` entre negocios** | `B_DUENO` y `C_DUENO` → `GET`/`PUT` sobre sede `A1`: **HTTP 403**. `A_DUENO` → `PUT` sobre sede `B1`: **HTTP 403**. | **PASS** |
| **Aislamiento de sedes dentro del mismo negocio** | `A1` (`POS`, `next_number=2`, `Dir A1 Edit`) vs. `A2` (`A2P`, `next_number=100`, `Dir A2`) persisten independientes. `A_ADMIN`, `A_CAJERO` y `A_MESERO` (asignados solo a `A1`) reciben **HTTP 403** en `GET /v1/fiscal/settings?branch_id=A2`. | **PASS** |
| **Separación de documentos fiscales** | `B_DUENO` y `C_DUENO` → `GET /v1/fiscal/documents?branch_id=A1`: **HTTP 403**. `GET /v1/fiscal/orders/{orderAId}`: **HTTP 200 con cuerpo `null`** (RLS oculta la fila sin exponer existencia). | **PASS** |
| **Separación de clientes** | `GET /v1/customers` en `A` no contiene `"Cliente Secreto B"`; en `B` no contiene `"Cliente Secreto A"`; en `C` devuelve `0` registros. | **PASS** |
| **Separación de numeraciones con mismo prefijo** | `A1` y `B1` configurados ambos con prefijo `"POS"` cobran en paralelo (`POS-000015` en `A1`, `POS-000002` en `B1`) sin colisión. | **PASS** |
| **Protección de documentos históricos** | `HIST-42` `ACEPTADO` permanece inalterado tras `20261215000100_nexa_fiscal.sql`. | **PASS** |

---

## 4. Integridad referencial, restricciones, auditoría y secretos

| Control | Prueba ejecutada | Resultado |
|---|---|---|
| **Restricción `UNIQUE` en `fiscal_documents`** | Inserción duplicada `(branch_id, 'POS', 'POS', 1)` | **PASS** — Bloqueada por `fiscal_documents_branch_id_doc_type_prefix_number_key`. |
| **Llave foránea `FK` en `fiscal_documents`** | Inserción con `order_id` UUID inexistente | **PASS** — Bloqueada por `fiscal_documents_tenant_id_order_id_fkey`. |
| **Restricción `CHECK` en `fiscal_settings`** | `UPDATE fiscal_settings SET provider='NEXA', enabled=true` | **PASS** — Bloqueada por `fiscal_settings_provider_check`. |
| **Auditoría de modificaciones (`audit_log`)** | Verificación de `audit_log` tras cambios en `tenants` y `fiscal_settings` | **PASS** — `15` registros auditados con `action`, `entity`, `before`, `after`, `user_id` y `at`. |
| **Ausencia de credenciales/secretos** | Inspección de respuestas HTTP (`/v1/fiscal/preview`, `/v1/fiscal/settings`) y `audit_log` | **PASS** — `leaksSecretsOrKeys = false` (ni `AUTH_JWT_SECRET` ni `"NEXA-SOLO-BORRADOR"` aparecen en respuestas ni logs). |
| **Limitación de tasa en autenticación** | Ráfaga de registros/logins locales | **PASS** — `tower_governor` devolvió `HTTP 429` protegiendo `/v1/auth/*`. |

---

## 5. Resumen de la matriz de permisos (`07-matriz-permisos.csv`)

Se ejecutaron **54 pruebas reales** (6 actores × 9 acciones fiscales y tributarias). Resumen:
- **Aislamiento cross-tenant (`B_DUENO`, `C_DUENO` sobre `A`):** **100% bloqueado** (sin lectura ni escritura de datos ajenos).
- **Roles internos (`DUENO`, `ADMIN_CAJA`, `CAJERO`, `MESERO`):**
  - `PUT /v1/fiscal/settings` y `POST /v1/fiscal/preview`: correctamente restringidos a `DUENO` y `ADMIN_CAJA` (`403` para `CAJERO` y `MESERO`).
  - **`POST /v1/fiscal/test`:** **FALLO (`PERM-01`)** — permitió `HTTP 200` a `CAJERO` y `MESERO`. **Acción recomendada:** añadir `if !scope.is_admin() { return Err(Forbidden); }` o retirar el endpoint si está obsoleto.
  - **`PUT /v1/business`:** `settings.rs:453` restringe cambios en `business_name`, `nit`, `dv` e `iva_responsible` a `DUENO`; `ADMIN_CAJA` solo puede actualizar `name` comercial si no altera los campos fiscales.
