# Auditoría de Concurrencia, Secuencias e Integridad Transaccional — NEXA POS

**Fecha:** 2026-12-16  
**Entorno:** PostgreSQL 18 efímero + `nexa-backend.exe` local (`127.0.0.1:18091`), peticiones HTTP concurrentes reales con `Promise.all`.  
**Script reproducible:** `docs/auditoria/fiscal-gemini/pruebas_multiempresa_concurrencia.mjs`  
**Evidencia cruda:** `docs/auditoria/fiscal-gemini/07-resultados-crudos.json`

---

## 1. Resumen de escenarios ejecutados

| # | Escenario de concurrencia / transacción | Resultado | Evidencia medida en PostgreSQL 18 |
|---:|---|---|---|
| 1 | **Dos cajeros cobrando simultáneamente** (`CAJA-1` + `CAJA-2` en sede `A1`) | **PASS** | Ambos obtuvieron `HTTP 201` con consecutivos distintos y contiguos: `POS-000002` y `POS-000003`. |
| 2 | **Diez ventas concurrentes** (`Promise.all` de 10 `POST /v1/sales` en `A1`) | **PASS** | `10/10` respuestas `HTTP 201`, `10` consecutivos únicos y estrictamente secuenciales: `POS-000004` a `POS-000013`. |
| 3 | **Solicitudes repetidas por doble clic** (5 `POST /v1/sales` simultáneos con el mismo UUID `id`) | **PASS** | Respuestas `[201, 200, 200, 200, 200]`, un único comprobante (`POS-000014`), **`docsCreated = 1`** en `fiscal_documents` y **`stockDelta = 1`** (inventario descontado una sola vez). |
| 4 | **Dos negocios usando el mismo prefijo (`"POS"`) simultáneamente** (`A1` y `B1`) | **PASS** | `A1` recibió `POS-000015` (`HTTP 201`) y `B1` recibió `POS-000002` (`HTTP 201`). Cero colisiones ni mezcla entre negocios. |
| 5 | **Agotamiento del último consecutivo** (`range_to = 16`, 5 ventas concurrentes) | **PASS** | Exactamente **`1` venta aprobada (`HTTP 201`, `POS-000016`)** y **`4` rechazadas (`HTTP 409`, `authorized numbering range exceeded`)**, `0` errores 500, `next_number` quedó en `17`. |
| 6 | **Cancelación / Rollback antes del commit** (transacción SQL `ROLLBACK` + venta inválida `HTTP 422`) | **PASS** | `nextBefore = 17`, `nextAfter = 17` (`gapFree = true`). Ni el rollback SQL ni el rechazo de pago insuficiente consumieron consecutivo. |
| 7 | **Verificación global de continuidad en `A1`** | **PASS** | `16` documentos totales en `fiscal_documents`, rango `1..16`, `strictlyContiguousWithoutGapsOrDups = true` (**0 duplicados, 0 huecos**). |

---

## 2. Evaluación técnica del mecanismo transaccional

### Fortalezas verificadas
1. **Bloqueo de fila atómico en `document_sequences` (`backend/src/sequences.rs:56-65`):** `UPDATE document_sequences SET next_number = next_number + 1 ... RETURNING` serializa correctamente las ventas concurrentes por `(branch_id, doc_type)` sin bloquear otros negocios ni otras sedes, y revierte el consecutivo automáticamente si cualquier paso de la transacción falla.
2. **Idempotencia robusta por UUID (`orders.id` + `client_request`):** ante 5 peticiones concurrentes idénticas (doble clic o reintento de red), exactamente una crea la orden/consecutivo/stock y las demás devuelven `HTTP 200` con el mismo recibo.
3. **Outbox fiscal en la misma transacción:** cada venta exitosa deja exactamente una fila en `fiscal_documents` con el mismo `(prefix, number)` que `orders`.

### Riesgos de concurrencia pendientes para emisión DIAN real (ya identificados en auditoría general)
1. **Worker fiscal (`backend/src/fiscal/mod.rs:380-415`):** `process_one()` hace `tx.commit()` antes de la llamada de red externa y `private.fiscal_claim_due` solo desplaza `next_attempt_at` +2 minutos sin estado `SENDING` ni `TrackId` persistido (`F-14`). Al activar transmisión DIAN real, esto debe reforzarse con un lease explícito y consulta previa (`GetStatusZip`) ante timeouts.
2. **Anulación posterior (`sales::void_tx`):** aunque el rollback *antes* del commit no deja huecos (probado en escenario 6), anular una venta *después* del commit marcando `fiscal_documents` como `ANULADO` sí deja huecos en la numeración (`F-13`).
3. **Vigencia de resolución (`sequences.rs:60`):** `valid_until < current_date` evalúa la fecha en zona horaria del servidor PostgreSQL (UTC) en vez de `America/Bogota` (`F-09`).
