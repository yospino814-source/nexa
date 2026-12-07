# Prompt para Codex: entrega 2, alertas de stock bajo y de margen

Trabajás en el repositorio `nexa/`, en la rama `feat/captura-facturas` (la entrega 1, captura de facturas, ya está commiteada ahí). Implementá la **entrega 2: alertas de stock bajo y de margen, con resumen diario para el Dueño**.

## Leé primero
1. `CLAUDE.md`: reglas del proyecto. Son obligatorias.
2. `docs/diseno/captura-facturas-y-alertas.md`, sección «Entrega 2»: es el diseño que hay que construir.
3. Código que se reutiliza:
   - `backend/src/procurement.rs`: `get_purchase_suggestions_tx` (línea ~2756, sugerencias agrupadas por proveedor), `create_purchase_tx` y la vista previa de margen.
   - `backend/src/supplier_documents/validate.rs`: `cost_alert` (aviso de costo al leer una factura).
   - `backend/src/supplier_documents/service.rs`: el `confirm` de la factura.
   - `backend/src/fiscal/mod.rs` y `backend/src/supplier_documents/worker.rs`: patrón de worker con `db::begin_system_tx` y `FOR UPDATE SKIP LOCKED`.
   - `inventory.rs`: `min_qty` y los estados AGOTADO, BAJO y OK.
   - `public.branch_settings.data` (jsonb): ahí van las preferencias, sin crear otra tabla de configuración.
   - Frontend: `components/panel/pending-card.tsx` (Pendientes), `components/compras/purchases-screen.tsx` y las piezas de `components/nexa/nx.tsx` con `app/design-inv.css`.

## Qué construir

### 1. Migración nueva `backend/supabase/migrations/20261206000100_alertas_stock_margen.sql`
- Tabla `stock_alerts` con:
  - columnas: `id`, `tenant_id`, `branch_id`, `product_id`, `kind`, `status`, `qty_on_hand`, `min_qty`, `suggested_qty`, `supplier_id`, `avg_cost`, `sale_price`, `margin_pct`, `suggested_price`, `detail` (jsonb), `created_at`, `seen_at`, `resolved_at`;
  - `kind` y `status` en `tbl_tipos_maestra`, con las cabeceras `ALERTA_TIPO` (`STOCK_BAJO`, `AGOTADO`, `SUBIO_COSTO`, `MARGEN_BAJO`, `BAJO_COSTO`, `SIN_MOVIMIENTO`) y `ALERTA_ESTADO` (`ABIERTA`, `VISTA`, `RESUELTA`);
  - índice único parcial que permita **una sola alerta no resuelta por (branch_id, product_id, kind)**;
  - RLS por tenant igual que las demás tablas: sin `grant` a `anon` y sin `using (true)`. Las funciones `security definer`, si hacen falta, van en `private`.
- Tabla `alert_digests`: un registro por sede y día ya enviado, para que el resumen no salga dos veces.
- No la apliques a Supabase.

### 2. Backend, módulo `backend/src/alerts/`
- **Cálculo** en funciones puras con pruebas unitarias:
  - Stock: AGOTADO si `qty <= 0`; STOCK_BAJO si `qty <= min_qty`. Solo vuelve a avisar si empeora (de bajo a agotado). La alerta se marca RESUELTA sola cuando el stock se recupera.
  - Cantidad sugerida = `max(min_qty × 2 − en_mano − pedido_sin_recibir, 0)`, redondeada hacia arriba a la presentación del proveedor (`supplier_products.pack_factor`). Lo que ya está pedido y no ha llegado se descuenta, para no pedir dos veces.
  - Margen = `(precio − costo) / precio`. Los precios van **sin IVA**. Con costo 0, el producto se marca «sin costo» en vez de mostrar 100 %.
  - Precio sugerido = `costo / (1 − margen_objetivo)`, redondeado hacia arriba a $100.
- **Momentos en que se calcula:**
  1. Al confirmar una factura (`supplier_documents::service::confirm`) y al recibir una compra: SUBIO_COSTO si el costo sube más del % configurado; MARGEN_BAJO si el margen queda por debajo del crítico; BAJO_COSTO si el costo supera el precio. Todo en la misma transacción.
  2. Después de cada movimiento de stock que baja existencias (venta, ajuste, traslado): stock bajo o agotado. Que sea barato: solo los productos que se movieron.
  3. Worker nocturno con el patrón de `fiscal::spawn_worker`: ventas por debajo del costo del día y SIN_MOVIMIENTO a N días (solo una vez por semana).
- **Resumen diario**: el worker revisa cada 5 minutos qué sedes tienen su hora (`branch_settings.data.alerts.digest_hour`, por defecto 7, hora de Colombia) y no tienen fila en `alert_digests` para hoy, arma el resumen y guarda la fila. Por ahora el resumen solo se muestra en la app. No mandes WhatsApp desde el servidor: eso depende de Meta, que configura Pedro.
- **Configuración** en `branch_settings.data.alerts`: `target_margin_pct` (por defecto 30), `critical_margin_pct` (15), `cost_rise_pct` (8), `idle_days` (30), `digest_hour` (7), y márgenes objetivo opcionales por categoría.
- **Endpoints**: todos dentro de `tenancy::begin_in_branch`, con el permiso comprobado justo después.

| Método | Ruta | Permiso | Qué hace |
|---|---|---|---|
| GET | `/v1/alerts?branch_id=&status=&kind=` | `inventory:read`; los de margen y costo además `costs:read` | Lista. Sin `costs:read`, solo stock y sin montos |
| GET | `/v1/alerts/digest?branch_id=` | igual | «Por pedir» agrupado por proveedor (proveedor, teléfono, líneas con producto, cantidad sugerida y presentación) más los avisos de margen |
| POST | `/v1/alerts/{id}/seen` | igual | Marca VISTA |
| POST | `/v1/alerts/order` | `purchases:create` | `{ id, branch_id, supplier_id, lines:[{product_id, qty}] }`: crea la compra en **borrador** con `create_purchase_tx`. Idempotente por `id` |
| GET / PUT | `/v1/alerts/settings?branch_id=` | lectura `inventory:read`; escritura `settings:write` | Preferencias |

  Cada endpoint lleva su tipo en `frontend/lib/api/types.ts`, su función con mock en `frontend/lib/api/index.ts` y su fila en `backend/README.md`. Errores con `DomainError::Coded`.
- **Pruebas de base de datos** en un archivo nuevo, `backend/src/alerts_db_tests.rs`:
  - una sola alerta abierta por producto y tipo;
  - se resuelve sola al reponer stock;
  - el pedido sin recibir se descuenta;
  - el redondeo a la presentación;
  - sin `costs:read` no aparecen montos ni alertas de margen;
  - el resumen no se repite el mismo día;
  - RLS: otro tenant no ve nada.

### 3. Frontend
- **Pendientes** (`pending-card.tsx`): tarjeta «Por pedir (N)» y, solo con `costs:read`, «Revisá precios (N)».
- Pantalla nueva **Compras › Por pedir** (`app/(admin)/compras/por-pedir/page.tsx`, registrada en `lib/screens.ts` y `lib/route-permissions.ts`):
  - Una tarjeta por proveedor, con los productos, la cantidad sugerida editable y la presentación («3 cajas × 12 = 36 und»).
  - Botón **«Crear pedido»**: crea la compra en borrador y lleva a la compra.
  - Botón **«Enviar por WhatsApp»**: abre `https://wa.me/57XXXXXXXXXX?text=...` con el teléfono del proveedor y el pedido en texto, **sin costos**, por ejemplo «Hola, soy Tienda X. Te pido: 3 cajas Aguardiente 750 ml…». Si el proveedor no tiene teléfono, el botón no aparece.
- Pantalla **Precios a revisar**, solo con `costs:read`: producto, costo antes y ahora, precio, margen y precio sugerido, con el botón «Usar precio sugerido», que actualiza el precio por el endpoint que ya existe. Los productos con costo 0 dicen «Sin costo».
- **Configuración › Alertas**, solo el Dueño: los cinco valores, con textos cortos.
- Mocks de demo realistas, con datos colombianos en COP (licorera y tienda), para que el modo demo funcione completo.
- Textos en español de Colombia con voseo, cortos («Pedí», «Revisá»). Lo que el usuario no puede usar no se muestra (`useSession().can(...)`).

## Restricciones
- No apliques migraciones a Supabase. No leas ni edites `backend/.env` ni `frontend/.env.local`. No hagas push.
- No toques estos archivos: `backend/src/db_tests.rs`, `backend/src/promotions.rs`, `backend/src/reports/dashboard.rs`, `backend/src/reports/queries.rs`, `frontend/public/plantilla-productos.csv` y `diseno-final/capturas/`. Tienen cambios de Pedro sin commitear.
- **No corras `cargo fmt` sobre todo el proyecto**: reformatea archivos ajenos. Formateá solo tus archivos con `rustfmt --edition 2024 <archivo>`.
- `db_tests.rs` sin commitear no compila. Para correr las pruebas, copiá `backend/` a una carpeta temporal, poné ahí el `db_tests.rs` de HEAD (`git show HEAD:backend/src/db_tests.rs`) y corré `sh scripts/test.sh` desde la copia, con Docker.
- No se borra nada del frontend sin mostrarle antes a Pedro la lista exacta.
- No mates procesos en los puertos 3000, 3100 ni 3200. Si necesitás levantar el frontend para sacar capturas, usá el 3300 y apagalo al terminar.
- Codificación UTF-8 sin BOM y LF. Antes de commitear, `git grep -n 'Ã'` no debe mostrar nada nuevo.

## Cómo terminar
1. Backend, en la copia temporal: `sh scripts/test.sh clippy --all-targets -- -D warnings` y `sh scripts/test.sh test`. Todo en verde, con las pruebas de base de datos corriendo de verdad: que no aparezca «sin DATABASE_URL».
2. Frontend: `npx tsc --noEmit && npx eslint . && npx next build`.
3. Capturas en celular (390×844) y escritorio (1440×900) de Pendientes, Por pedir, Precios a revisar y Configuración › Alertas, en modo demo.
4. Commits chicos en español, en este orden: migración, backend, frontend. Cada uno termina con la línea `Co-Authored-By` que use el equipo.
5. Informe final con:
   - qué hiciste;
   - los resultados exactos de las pruebas;
   - las capturas;
   - lo que no probaste;
   - cualquier punto donde te apartaste de este prompt, y por qué.
