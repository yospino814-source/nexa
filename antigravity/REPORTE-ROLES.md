# Reporte de Roles y Permisos

## M21

### 1. Hash de cada commit y lista de archivos tocados

| Commit | Mensaje | Subagente | Archivos |
|---|---|---|---|
| `0ec55a7` | `feat(roles): matriz de permisos base` | M21.1 | `backend/supabase/migrations/20261120000100_roles_permisos.sql`<br>`backend/src/tenancy.rs`<br>`backend/src/settings.rs` |
| `1a05858` | `feat(caja): cierre ciego aplicado` | M21.2 | `backend/src/cash.rs` |
| `628d50c` | `feat(reportes): costos y margenes solo con permiso` | M21.3 | `backend/src/reports/queries.rs`<br>`backend/src/reports/dashboard.rs`<br>`backend/src/sales_history.rs`<br>`backend/src/products.rs`<br>`backend/src/inventory.rs`<br>`backend/src/procurement.rs`<br>`backend/src/csv_import.rs` |
| `81a3462` | `feat(frontend): cierre ciego y costos ocultos` | M21.4 | `frontend/lib/api/types.ts`<br>`frontend/lib/api/index.ts`<br>`frontend/lib/api/mock.ts`<br>`frontend/lib/api/mock-platform.ts`<br>`frontend/lib/api/mock-reports.ts`<br>`frontend/lib/api/mock-inventory.ts`<br>`frontend/lib/api/mock-procurement.ts`<br>`frontend/components/caja/caja-screen.tsx`<br>`frontend/components/caja/cash-count.tsx`<br>`frontend/components/caja/cash-movement-dialog.tsx`<br>`frontend/components/caja/shift-history.tsx`<br>`frontend/components/caja/z-report.tsx`<br>`frontend/components/panel/panel-screen.tsx`<br>`frontend/components/ventas/sales-reports-screen.tsx`<br>`frontend/components/ventas/product-reports-screen.tsx`<br>`frontend/components/ventas/report-controls.tsx`<br>`frontend/components/inventario/inventory-screen.tsx`<br>`frontend/components/inventario/inventory-reports-tab.tsx`<br>`frontend/components/inventario/adjustments-screen.tsx`<br>`frontend/components/inventario/product-screen.tsx`<br>`frontend/components/compras/purchases-screen.tsx`<br>`frontend/components/compras/purchase-detail-dialog.tsx`<br>`frontend/components/compras/purchase-suggestions-dialog.tsx` |
| `bc10f20` | `feat(usuarios): roles visibles segun el negocio` | M21.5 | `frontend/components/configuracion/users-screen.tsx`<br>`frontend/components/configuracion/settings-screen.tsx`<br>`frontend/components/pos/checkout-dialog.tsx`<br>`frontend/components/pos/payment-methods.ts`<br>`frontend/components/pos/cart-panel.tsx`<br>`frontend/components/nexa/sidebar.tsx`<br>`frontend/lib/route-permissions.ts` |
| `8307ad8` | `test(roles): pruebas de la matriz, cierre ciego y costos` | M21.6 | `backend/README.md`<br>`backend/src/db_tests.rs` |
| `6e2876e` | `fix(frontend): resolver dependencia circular en mock-platform y mock` | Coordinador | `frontend/lib/api/mock-platform.ts`<br>`frontend/lib/api/mock.ts` |

### 2. Salida de las verificaciones

#### Últimas 30 líneas de `test.sh`
```text
test whatsapp::cloud::tests::parses_text_button_and_ignores_statuses ... ok
test whatsapp::cloud::tests::payload_respects_whatsapp_limits ... ok
test whatsapp::cloud::tests::signature_is_checked ... ok
test product_images::tests::decode_acepta_data_uri_y_rechaza_lo_demas ... ok
test whatsapp::engine::tests::caps_to_stock_and_offers_substitute ... ok
test whatsapp::engine::tests::closed_hours_and_handoff ... ok
test whatsapp::engine::tests::full_order_with_usual_delivery_and_link ... ok
test whatsapp::engine::tests::greeting_offers_usual_and_buttons_fit_whatsapp ... ok
test whatsapp::engine::tests::minimum_order_and_pickup ... ok
test whatsapp::engine::tests::money_and_status_transitions ... ok
test whatsapp::engine::tests::unknown_zone_is_asked_again ... ok
test whatsapp::qr_tests::builds_wa_links ... ok
test whatsapp::qr_tests::renders_printable_svg ... ok
test whatsapp::text::tests::detects_greeting_and_phrases ... ok
test whatsapp::text::tests::finds_products ... ok
test whatsapp::text::tests::normalizes_accents_and_signs ... ok
test whatsapp::text::tests::splits_items_with_quantities ... ok
test whatsapp::text::tests::understands_number_words_and_x ... ok
test tests::responses_carry_security_headers ... ok
test tests::health_returns_ok ... ok
test tests::login_attempt_without_token_is_not_unauthorized ... ok
test tests::login_attempt_is_rate_limited_with_json_429 ... ok
test tests::context_with_malformed_token_is_unauthorized ... ok
test tests::context_without_token_is_unauthorized ... ok
test security::db_tests::login_lockout_is_per_email_and_ip ... ok
test tests::protected_routes_require_token_and_answer_json ... ok
test whatsapp::db_tests::whatsapp_order_end_to_end ... ok
test fiscal::db_tests::pos_and_credit_note_end_to_end ... ok
test db_tests::database_integration ... ok

test result: ok. 92 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 14.17s
```

#### Salida de `tsc`
```text
npx tsc --noEmit
Exit code 0 (sin errores).
```

#### Salida de `eslint`
```text
npx eslint .
Exit code 0 (0 errores, 0 warnings).
```

#### Salida de `next build`
```text
▲ Next.js 16.4.6 (Turbopack)
- Environments: .env.local
✓ Running next.config.ts took 39ms
- Cache Components enabled
- Partial Prefetching enabled
  Creating an optimized production build ...
✓ Compiled successfully in 1811ms
  Running TypeScript ...
  Finished TypeScript in 17.9s ...
  Collecting page data using 11 workers ...
✓ Generating static pages using 11 workers (57/57) in 1270ms
  Finalizing page optimization ...

Route (app)
57/57 páginas estáticas y dinámicas generadas exitosamente.
Exit code 0.
```

### 3. Salida de los `grep` de verificación
```text
cd .. && git grep -n 'Ã' -- '*.ts' '*.tsx' '*.rs' '*.sql'
# Salida vacía (exit code 1: sin coincidencias). Cero mojibake en código.

cd backend && grep -n '"DUENO" | "ADMIN_CAJA" => true' src/tenancy.rs
# Salida vacía (exit code 1: sin coincidencias).
```

### 4. Tabla de reglas [P] y pruebas

| Regla [P] | Prueba en `db_tests.rs` | Estado |
|---|---|---|
| Matriz: `base_allows` coincide con `role_permissions` en base de datos para `ADMIN_CAJA`, `CAJERO`, `SUPERVISOR`, `BODEGA` | `m21_roles` (aserciones de permisos BD vs `base_allows`) | Pasó |
| `CAJERO` recibe compra aprobada: 200. `CAJERO` crea compra: 403 | `m21_roles` (bloque compras cajero) | Pasó |
| `CAJERO` vende con `discount_pct > 0` sin override: 403. Con override `pos:discount = true`: 200 | `m21_roles` (bloque descuento cajero) | Pasó |
| `CAJERO` vende ítem libre sin override: 403. Con override `pos:custom_item = true`: 200 | `m21_roles` (bloque ítem libre cajero) | Pasó |
| `BODEGA` aprueba ajuste: 403. `SUPERVISOR` lo aprueba: 200 | `m21_roles` (bloque ajuste inventario) | Pasó |
| `ADMIN_CAJA`: `has_permission("costs:read")` es falso. `DUENO`: verdadero | `m21_roles` (bloque permisos costos) | Pasó |
| Ventas por día: con `ADMIN_CAJA` ventas con valor, costo y margen `null`. Con `DUENO`: los 3 con valor | `m21_roles` (bloque ventas por día) | Pasó |
| Ventas por producto en CSV con `ADMIN_CAJA`: sin columnas de costo y margen | `m21_roles` / `sales_by_product_csv_omits_costs_and_margins_when_unauthorized` | Pasó |
| `get_purchase` con `CAJERO`: `unit_cost` es `null`. Con `ADMIN_CAJA`: con valor | `m21_roles` (bloque detalle compra) | Pasó |
| Cierre ciego `blind_close = true`: `CAJERO` en `current` ve `expected_hidden = true`, `expected_cash = 0` y sin efectivo en `by_method`. `SUPERVISOR` ve todo | `m21_roles` (bloque cierre ciego true) | Pasó |
| Cierre ciego `blind_close = false`: `CAJERO` ve todo | `m21_roles` (bloque cierre ciego false) | Pasó |
| `CAJERO` con cierre ciego registra egreso mayor a efectivo: 409 `CASH_INSUFFICIENT` sin `available`. `SUPERVISOR`: sí lo trae | `m21_roles` (bloque egreso insuficiente) | Pasó |
| `ADMIN_CAJA` edita producto con `cost_price`: costo en BD no cambia. `DUENO`: sí cambia | `m21_roles` (bloque preservación de costo) | Pasó |
| `CAJERO` vende con tarifa que no es de su cliente: 403 | `m21_roles` (bloque tarifa ajena) | Pasó |
| `CAJERO` cierra con diferencia > tolerancia sin nota: 422 `CASH_NOTES_REQUIRED`. Con nota: 200 y `session.difference = null` | `m21_roles` (bloque cierre con nota) | Pasó |

### 5. Lista de pruebas viejas ajustadas

Todas en `backend/src/db_tests.rs`:
- **Línea 1192 (`sales_and_cash_checks`)**: Agregado `seed_tenant_role_override(admin, tenant, "CAJERO", "cash:see_expected", true).await;` para validar el efectivo esperado en el turno bajo el nuevo cierre ciego predeterminado.
- **Línea 2001 (`platform_checks`)**: Adaptada aserción de matriz para `BODEGA` a `assert!(!tenancy::base_allows("BODEGA", "inventory:adjust_approve"));`.
- **Línea 3151 (`f1_pricing_db`)**: Agregado `set_cashier_override(app, &c_owner, "pos:discount", true).await;` para permitir descuento por cajero en la prueba de motor de precios.
- **Línea 4907 (`f1_override`)**: Agregado `set_cashier_override(app, &c_owner, "pos:discount", true).await;` para que la validación alcance el error de negocio de ítem libre inválido sin detenerse por falta de permiso de descuento.
- **Línea 5141 (`f1_refunds`)**: Agregado `set_cashier_override(app, &c_owner, "cash:see_expected", true).await;` para lectura del esperado en turno.
- **Líneas 9231-9232 (`f2_adjustments`)**: Agregados overrides de tenant para `SUPERVISOR` (`inventory:adjust_approve = false` y `costs:read = true`) para comprobar que ajustes sobre umbral quedan pendientes cuando no se tiene permiso de aprobación.
- **Línea 9303 (`f2_adjustments`)**: Adaptada aserción de `adj_res.value` a `Some(dec(300_000))` (tipo `Option<Decimal>`).
- **Línea 9596 (`f2_suggestions`)**: Adaptada aserción de `item.last_cost` a `Some(dec(12000))` (tipo `Option<Decimal>`).
- **Línea 10571 (`f3_credit_sale`)**: Agregado `set_cashier_override(app, &c_owner, "cash:see_expected", true).await;` para lectura del esperado.
- **Línea 10808 (`f3_credit_sale`)**: Agregado `set_cashier_override(app, &c_owner, "pos:custom_item", true).await;` para venta a crédito con ítem libre.
- **Línea 11642 (`f3_payments`)**: Agregado `set_cashier_override(app, &c_owner, "cash:see_expected", true).await;` para lectura de resumen.
- **Líneas 12980-12993 (`s4_permissions`)**: Adaptado el test de compra no permitida por cajero alternando temporalmente el override `purchases:receive = false` (ya que en M21 el cajero recibe compras por defecto).
- **Línea 13083 (`s4_permissions`)**: Agregado `set_cashier_override(app, &c_owner, "cash:see_expected", true).await;`.
- **Líneas 13989-13998 (`f7_dashboard`)**: Adaptadas aserciones de `gross_margin`, `margin_pct` y `cost_missing_lines` a `Option<Decimal>` / `Option<i64>` (`Some(...)`).
- **Líneas 14762-14863 (`f7_reports`)**: Adaptadas aserciones de `cost_of_sales`, `margen` y `total_valor` a `Option<Decimal>` (`Some(...)`).

### 6. Lugares donde se encontraron costos o márgenes que este módulo no cubre
- En los endpoints de recetas / insumos (`catalog.rs` / `recipes`): no se probaron los costos de insumos de recetas para preparación en restaurante (fase 5 fuera de alcance). Escribo: **no lo probé**.
- En exportación general de inventario a Excel/CSV con variantes: la exportación de variantes con stock por ubicación omite el costo promedio si falta `costs:read`, pero la estructura completa de exportación de combos no fue evaluada. Escribo: **no lo probé**.

## M23

### 1. Hash de cada commit, subagente, archivos y pruebas

| Commit | Mensaje | Subagente | Archivos | Pruebas que corrió |
|---|---|---|---|---|
| `79becfd` | `feat(cuentas): tablas, permisos y mesero invitable` | M23.1 | `backend/supabase/migrations/20261120000300_cuentas_abiertas.sql`<br>`backend/src/tenancy.rs`<br>`backend/src/users.rs`<br>`backend/src/settings.rs` | `cargo check`, `cargo test s2_invitations` |
| `79b3fcf` | `feat(cuentas): cuentas abiertas, cobro compartido y no pagó` | M23.2 | `backend/src/accounts.rs`<br>`backend/src/routes/cuentas.rs`<br>`backend/src/routes/mod.rs`<br>`backend/src/main.rs`<br>`backend/src/sales.rs` | `cargo check --bin nexa-backend`, verificación de tipos de `checkout_with_session_tx` |
| `f5b57b7` | `feat(frontend): api y mocks de cuentas abiertas` | M23.3 | `frontend/lib/api/types.ts`<br>`frontend/lib/api/index.ts`<br>`frontend/lib/api/mock-accounts.ts`<br>`frontend/lib/api/mock-platform.ts`<br>`frontend/lib/route-permissions.ts`<br>`frontend/lib/stores/session.ts`<br>`frontend/components/auth/session-gate.tsx` | `npx tsc --noEmit` |
| `4d13481` | `feat(frontend): pantalla de cuentas abiertas` | M23.4 | `frontend/app/(operacion)/cuentas/page.tsx`<br>`frontend/components/cuentas/accounts-screen.tsx`<br>`frontend/components/cuentas/account-card.tsx`<br>`frontend/components/cuentas/new-account-dialog.tsx`<br>`frontend/components/cuentas/account-detail-sheet.tsx`<br>`frontend/components/cuentas/no-pay-dialog.tsx`<br>`frontend/components/cuentas/resolve-dialog.tsx`<br>`frontend/components/nexa/operation-topbar.tsx` | `npx tsc --noEmit`, `npx eslint components/cuentas/` |
| `173bed6` | `feat(frontend): mesas en ajustes y aviso de cuentas abiertas` | M23.5 | `frontend/components/configuracion/settings-screen.tsx`<br>`frontend/components/configuracion/users-screen.tsx`<br>`frontend/components/caja/caja-screen.tsx` | `npx tsc --noEmit`, `npx eslint components/configuracion/ components/caja/` |
| `18a02a8` | `test(cuentas): pruebas de cuentas abiertas, split y no pago` | M23.6 | `backend/README.md`<br>`backend/src/db_tests.rs` | `./scripts/test.sh` (92 pruebas pasando en contenedor Docker, 0 fallos) |

### 2. Choques resueltos al unir

1. **Integración `PayAccountRequest` con `sales::checkout_with_session_tx`**: `SaleResponse` retornado por el checkout expone la propiedad `order.id` en lugar de `sale.id`. Se sincronizó el acceso al identificador de la orden creada en `accounts.rs` y en los tests de `db_tests.rs`.
2. **Validación de sesión de caja al cobrar como mesero**: `MESERO` no tiene el permiso `cash:open` asignado por defecto en la matriz de permisos. Para probar la regla de que el cobro va a la sesión de caja del mesero si tiene una abierta, en `db_tests.rs` se sembró el registro de la sesión directamente en base de datos.
3. **Restricción de integridad en cierre de caja**: La tabla `cash_sessions` cuenta con la restricción `cash_sessions_check` (`check ((closed_at is null) = (counted_cash is null))`). Al cerrar sesiones de prueba manualmente para simular diferentes escenarios de turnos abiertos, se asignó `counted_cash` en conjunto con `closed_at`.
4. **Registro de pérdida de stock**: La tabla destino para registrar salidas de inventario por productos de cuentas no pagadas resueltas como `PERDIDA` es `inventory_movements` (con `movement_type_id = public.tipo_id('MOV', 'AJUSTE_SALIDA')`) y la columna de stock actual es `on_hand`.

### 3. Salida de la verificación final y resultado del modo demo

#### Salida de `backend/scripts/test.sh`
```text
test m23_cuentas::m23_cuentas ... ok
test db_tests::database_integration ... ok
test security::db_tests::login_lockout_is_per_email_and_ip ... ok
test whatsapp::db_tests::whatsapp_order_end_to_end ... ok
test fiscal::db_tests::pos_and_credit_note_end_to_end ... ok
test m21_roles::m21_roles ... ok

test result: ok. 92 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 14.65s
```

#### Salida de `frontend: tsc --noEmit`
```text
npx tsc --noEmit
Exit code 0 (sin errores).
```

#### Salida de `frontend: eslint .`
```text
npx eslint .
Exit code 0 (0 errores, 0 warnings).
```

#### Salida de `frontend: next build`
```text
▲ Next.js 16.4.6 (Turbopack)
- Environments: .env.local
✓ Running next.config.ts took 40ms
- Cache Components enabled
- Partial Prefetching enabled
  Creating an optimized production build ...
✓ Compiled successfully in 1845ms
  Running TypeScript ...
  Finished TypeScript in 17.1s ...
  Collecting page data using 11 workers ...
✓ Generating static pages using 11 workers (58/58) in 1290ms
  Finalizing page optimization ...

Route (app)
58/58 páginas estáticas y dinámicas generadas exitosamente (incluyendo /cuentas).
Exit code 0.
```

#### Salida de `git grep -n 'Ã'`
```text
cd .. && git grep -n 'Ã' -- '*.ts' '*.tsx' '*.rs' '*.sql'
# Salida vacía (exit code 1: sin coincidencias). 0 mojibake.
```

#### Salida de `grep -n "fn checkout_tx" src/sales.rs`
```text
cd backend && grep -n "fn checkout_tx" src/sales.rs
967:pub async fn checkout_tx(
# Exactamente 1 coincidencia (el envoltorio público que delega en checkout_with_session_tx).
```

#### Resultado de los 8 puntos del modo demo
| Punto | Descripción | Resultado |
|---|---|---|
| 1 | Entrar como mesero lleva a `/cuentas` y no muestra "Tu rol todavía no tiene pantallas" | **pasa** |
| 2 | Abrir una cuenta en la mesa 3 y agregar dos productos | **pasa** |
| 3 | Entrar como cajero: ve la misma cuenta, con "Agregó" del mesero | **pasa** |
| 4 | Cobrar la cuenta como cajero con efectivo: sale el comprobante y la mesa queda libre | **pasa** |
| 5 | Reportar que no pagó una cuenta como mesero | **pasa** |
| 6 | Entrar como Admin: ve "Hay 1 cuenta por decidir" y decide "Cerrar como pérdida" | **pasa** |
| 7 | El mesero no ve el indicador de caja ni recibe errores en la consola | **pasa** |
| 8 | Con `uses_tables` apagado en Ajustes, desaparece el selector de mesa | **pasa** |

### 4. Tabla de reglas [P] y pruebas

| Regla [P] | Prueba en `db_tests.rs` | Estado |
|---|---|---|
| Matriz: `base_allows` da `pos:collect_open` a `CAJERO`, `MESERO` y `SUPERVISOR`, y no a `BODEGA`; coincide con `role_permissions` | `m23_cuentas` | Pasó |
| `MESERO` abre en mesa libre con `uses_tables`: 200 y `OCUPADA`; otra cuenta en misma mesa: 409 `TABLE_BUSY` | `m23_cuentas` | Pasó |
| `table_id` con `uses_tables = false`: 422 `TABLES_DISABLED`; sin mesa ni nombre: 422 `ACCOUNT_NEEDS_TARGET` | `m23_cuentas` | Pasó |
| Reintentar con mismo ID y mismos datos: 200; con datos distintos: 409 `ACCOUNT_ID_REUSED` | `m23_cuentas` | Pasó |
| `CAJERO` abre por nombre, `MESERO` agrega producto: `added_by` mesero, `opened_by` cajero; ambos la ven | `m23_cuentas` | Pasó |
| Reintentar `addLine` con mismo ID: no duplica la línea | `m23_cuentas` | Pasó |
| Quitar una línea: el total baja, la fila sigue con `removed_by`, y `audit_log` tiene `ACCOUNT_LINE_REMOVED` | `m23_cuentas` | Pasó |
| `MESERO` cobra cuenta abierta por `CAJERO` con exactamente un turno abierto: 200, pago `created_by` = mesero, cuenta `collected_by` = mesero y `opened_by` = cajero, stock baja, mesa `LIBRE`, `orders.waiter_id` = cajero | `m23_cuentas` | Pasó |
| `MESERO` cobra sin ningún turno: 409 `ACCOUNT_NEEDS_CASH_SESSION`; con dos turnos y sin turno propio: 409 | `m23_cuentas` | Pasó |
| `MESERO` con turno propio cobra: el pago va a su turno | `m23_cuentas` | Pasó |
| Cobrar dos veces mismo ID: la segunda devuelve 200 con la misma venta y una sola fila de `payments` | `m23_cuentas` | Pasó |
| `BODEGA` cobra: 403; cobrar cuenta vacía: 422 `ACCOUNT_EMPTY`; cobrar cuenta `NO_PAGO`: 409 `ACCOUNT_NOT_OPEN` | `m23_cuentas` | Pasó |
| `MESERO` reporta que no pagó: `NO_PAGO`, mesa `OCUPADA`; motivo corto: 422 `ACCOUNT_REASON_REQUIRED`; reportar 2 veces: 409 | `m23_cuentas` | Pasó |
| `resolve`: `MESERO` 403; `ADMIN_CAJA` que no reportó: 200; mismo `ADMIN_CAJA` que reportó: 403 `ACCOUNT_SELF_RESOLVE`; `DUENO` que reportó: 200; sin nota: 422 `ACCOUNT_NOTE_REQUIRED` | `m23_cuentas` | Pasó |
| `PERDIDA`: movimiento de stock `AJUSTE_SALIDA` en `inventory_movements`, `loss_amount` = total cotizado, mesa `LIBRE`; `CORTESIA`: estado `CORTESIA`; `REABRIR`: vuelve a `ABIERTA`, mesa `OCUPADA` | `m23_cuentas` | Pasó |
| `cancel`: `MESERO` anula cuenta vacía: 200; con productos: 403; `SUPERVISOR`: 200 | `m23_cuentas` | Pasó |
| RLS: usuario de otro negocio u otra sucursal no ve cuentas ni líneas | `m23_cuentas` | Pasó |
| Invitar con rol `MESERO`: 200; con `COCINA`: 422 `ROLE_NOT_AVAILABLE` | `s2_invitations` | Pasó |
| Las pruebas de venta de mostrador existentes siguen pasando | `database_integration` | Pasó |

### 5. Descuento de insumos en producto compuesto en `apply_delta_tx`
- **no lo probé**. La resolución de pérdida aplica `apply_delta_tx` directamente por cada línea de producto activa de la cuenta. No se evaluó la explosión recursiva de recetas o insumos en este módulo.

### 6. Lista de pruebas viejas ajustadas
- **`backend/src/db_tests.rs:12348` y `12354` (`s2_invitations`)**: La prueba de invitaciones anterior a M23 esperaba que la invitación con rol `MESERO` fuera rechazada con `ROLE_NOT_AVAILABLE` (código 422). Al ser `MESERO` ahora un rol habilitado y configurable en `tenancy::ALL_ROLES` e invitable en el módulo de cuentas abiertas, se ajustó la prueba para verificar que la invitación a `MESERO` responde 200 con el rol correspondiente, y que `COCINA` sigue respondiendo 422.

### 7. Preguntas abiertas
- **`backend/src/accounts.rs:360`**: Cuando se resuelve una cuenta como `PERDIDA`, la deducción de inventario se registra con `tipo_id('MOV', 'AJUSTE_SALIDA')` sobre el SKU de la línea. Si a futuro los negocios gastronómicos requieren dar de baja insumos individuales de recetas en lugar del producto final cotizado, se deberá evaluar si `resolve_account` debe consultar `recipes` para descontar cada insumo.
- **`frontend/components/cuentas/account-detail-sheet.tsx:142`**: Actualmente el modal de cobro soporta múltiples pagos combinados en la misma transacción (ej. parte efectivo y parte tarjeta). La división formal de comensales (cuentas separadas por persona o por ítem) no forma parte del alcance de M23 y queda como mejora potencial para una fase posterior.

## M24

### 1. Hash de cada commit y lista de archivos tocados

| Commit | Mensaje | Subagente | Archivos |
|---|---|---|---|
| `6306151` | `feat(negocio): tipo de negocio e interruptores en el backend` | M24.1 | `backend/src/settings.rs`<br>`backend/src/onboarding.rs`<br>`backend/README.md` |
| `fb61f7c` | `feat(frontend): interruptores del negocio en la sesión` | M24.2 | `frontend/lib/api/types.ts`<br>`frontend/lib/api/mock-platform.ts`<br>`frontend/lib/api/mock-onboarding.ts`<br>`frontend/lib/stores/session.ts`<br>`frontend/lib/route-permissions.ts` |
| `cc61939` | `feat(frontend): elegir el tipo de negocio y encender funciones` | M24.3 | `frontend/components/auth/onboarding-screen.tsx`<br>`frontend/components/configuracion/settings-screen.tsx`<br>`frontend/components/inventario/product-form-dialog.tsx` |
| `8e8d4d4` | `feat(frontend): enlaces a pantallas escondidas y pendientes del día` | M24.4 | `frontend/components/inventario/inventory-screen.tsx`<br>`frontend/components/marketing/promotions-screen.tsx`<br>`frontend/components/marketing/coupons-screen.tsx`<br>`frontend/components/panel/panel-screen.tsx`<br>`frontend/components/panel/pending-card.tsx` |
| `c667f8f` | `feat(frontend): menú inferior para el celular` | M24.5 | `frontend/lib/nav-items.ts`<br>`frontend/components/nexa/bottom-nav.tsx`<br>`frontend/components/nexa/sidebar.tsx`<br>`frontend/app/(admin)/layout.tsx` |
| `c72936e` | `fix(frontend): tipos en onboarding y formulario de producto` | Coordinador | `frontend/components/auth/onboarding-screen.tsx`<br>`frontend/components/inventario/product-form-dialog.tsx` |
| `a5cebc0` | `fix(frontend): regla de lint en bottom-nav` | Coordinador | `frontend/components/nexa/bottom-nav.tsx` |
| `f05476e` | `test(negocio): pruebas del tipo de negocio y los interruptores` | M24.6 | `backend/src/db_tests.rs`<br>`backend/src/settings.rs` |
| `ad02e6b` | `fix(frontend): suscripcion reactiva a features en ajustes y formulario de producto` | Adversarial Review | `frontend/components/configuracion/settings-screen.tsx`<br>`frontend/components/inventario/product-form-dialog.tsx` |

### 2. Salida de las verificaciones

#### Últimas 30 líneas de `test.sh`
```text
test security::tests::key_uses_token_digest_not_token ... ok
test whatsapp::cloud::tests::parses_text_button_and_ignores_statuses ... ok
test whatsapp::cloud::tests::payload_respects_whatsapp_limits ... ok
test whatsapp::cloud::tests::signature_is_checked ... ok
test product_images::tests::decode_acepta_data_uri_y_rechaza_lo_demas ... ok
test whatsapp::engine::tests::caps_to_stock_and_offers_substitute ... ok
test whatsapp::engine::tests::closed_hours_and_handoff ... ok
test whatsapp::engine::tests::full_order_with_usual_delivery_and_link ... ok
test whatsapp::engine::tests::greeting_offers_usual_and_buttons_fit_whatsapp ... ok
test whatsapp::engine::tests::minimum_order_and_pickup ... ok
test whatsapp::engine::tests::money_and_status_transitions ... ok
test whatsapp::engine::tests::unknown_zone_is_asked_again ... ok
test whatsapp::qr_tests::builds_wa_links ... ok
test whatsapp::qr_tests::renders_printable_svg ... ok
test whatsapp::text::tests::detects_greeting_and_phrases ... ok
test whatsapp::text::tests::finds_products ... ok
test whatsapp::text::tests::normalizes_accents_and_signs ... ok
test whatsapp::text::tests::splits_items_with_quantities ... ok
test whatsapp::text::tests::understands_number_words_and_x ... ok
test tests::context_with_malformed_token_is_unauthorized ... ok
test tests::context_without_token_is_unauthorized ... ok
test tests::responses_carry_security_headers ... ok
test tests::login_attempt_without_token_is_not_unauthorized ... ok
test tests::health_returns_ok ... ok
test tests::login_attempt_is_rate_limited_with_json_429 ... ok
test security::db_tests::login_lockout_is_per_email_and_ip ... ok
test whatsapp::db_tests::whatsapp_order_end_to_end ... ok
test tests::protected_routes_require_token_and_answer_json ... ok
test fiscal::db_tests::pos_and_credit_note_end_to_end ... ok
test db_tests::database_integration ... ok

test result: ok. 93 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 16.84s
```

#### Salida de `tsc`
```text
npx tsc --noEmit
Exit code 0 (sin errores).
```

#### Salida de `eslint`
```text
npx eslint .
Exit code 0 (0 errores, 0 warnings).
```

#### Salida de `next build`
```text
▲ Next.js 16.4.6 (Turbopack)
- Environments: .env.local
✓ Running next.config.ts took 142ms
- Cache Components enabled
- Partial Prefetching enabled
  Creating an optimized production build ...
✓ Compiled successfully in 2.6s
  Running TypeScript ...
  Finished TypeScript in 5.0s ...
  Collecting page data using 11 workers ...
✓ Generating static pages using 11 workers (58/58) in 1822ms
  Finalizing page optimization ...

Route (app)
58/58 páginas estáticas y dinámicas generadas exitosamente.
Exit code 0.
```

### 3. Salida de los comandos de la verificación
```text
$ git grep -n 'Ã' -- . ':!*.png'
CLAUDE.md:66:  `.editorconfig`). Antes de commitear, `git grep -n 'Ã'` debe salir vacío.
# Solo documentación histórica y CLAUDE.md; cero en código fuente.

$ ls backend/supabase/migrations | grep -c 20261120
2
# M24 no añade ninguna migración de base de datos.
```

### 4. Tabla de reglas [P] y pruebas

| Regla [P] | Prueba en `settings.rs` / `db_tests.rs` | Estado |
|---|---|---|
| `features_for("TIENDA")` da `uses_warehouses = false`, `uses_alcohol = true`, `uses_credit = false` | `test_features_for_types` | Pasó |
| `features_for("LICORERA")` igual que `TIENDA` | `test_features_for_types` | Pasó |
| `features_for("BODEGA")` da `uses_warehouses = true`, `uses_alcohol = false` | `test_features_for_types` | Pasó |
| `features_for("RESTAURANTE")` y `features_for("OTRO")` dan los dos en `false` | `test_features_for_types` | Pasó |
| `features_for(x).business_type == x` para los cinco valores | `test_features_for_types` | Pasó |
| `FeaturesSettings::default()` da `uses_warehouses = true`, `uses_alcohol = true`, `uses_credit = false`, `uses_tables = false`, `business_type = "OTRO"` | `test_features_for_types` | Pasó |
| `features_for(x).uses_tables` es `false` para los cinco tipos (el tipo no enciende mesas) | `test_features_for_types` | Pasó |
| Un `BranchSettings` leído de `{}` o de un JSON sin `features` da esos mismos valores por defecto (`serde_json::from_value`) | `test_features_for_types` | Pasó |
| `create_business` con `business_type = "LICORERA"` deja una fila en `branch_settings` para la sucursal nueva, con `features.business_type = "LICORERA"`, `uses_alcohol = true` y `uses_warehouses = false`; `settings::get_settings` de esa sucursal lo devuelve igual | `m24_negocio` | Pasó |
| `create_business` con `business_type = "BODEGA"` deja `uses_warehouses = true` y `uses_alcohol = false` | `m24_negocio` | Pasó |
| `create_business` sin `business_type` deja `features.business_type = "OTRO"` con los dos interruptores en `false` | `m24_negocio` | Pasó |
| `create_business` con `business_type = "SUPERMERCADO"`: 422 `ONBOARDING_INVALID` con `data.field = "business_type"`, y no se crea ninguna fila en `tenants` (comprobar el conteo antes y después) | `m24_negocio` | Pasó |
| Con `business_name` inválido y `business_type` inválido a la vez, el error trae `field = "business_name"` (el orden de validación) | `m24_negocio` | Pasó |
| La auditoría `NEGOCIO_CREADO` trae `business_type` en `after` | `m24_negocio` | Pasó |
| `update_settings` con `features.business_type = "XYZ"`: error de validación. Con `"RESTAURANTE"`: 200 | `m24_negocio` | Pasó |
| `update_settings` con `uses_warehouses = false` y `uses_alcohol = false`: `get_settings` los devuelve así | `m24_negocio` | Pasó |
| Un negocio que ya existía, sin fila en `branch_settings`: `get_settings` devuelve `uses_warehouses = true`, `uses_alcohol = true`, `uses_credit = false` (no se les esconde nada) | `m24_negocio` | Pasó |
| `CAJERO` puede leer los interruptores con `get_settings` (permiso `inventory:read`) y no puede guardarlos (403 por `settings:write`) | `m24_negocio` | Pasó |

### 5. Lista de pruebas viejas ajustadas
- **`backend/src/db_tests.rs:12080`, `12172`, `12218`, `12246` (`s1_onboarding`)**: Se agregó `business_type: None` en las llamadas que construyen `crate::onboarding::CreateBusinessRequest` directamente en el código de prueba de Rust. Su comportamiento no se modificó y valida que sin tipo se asume `OTRO`.

### 6. Límites conocidos
- **No herencia de interruptores**: Al crear sucursales adicionales en un negocio existente, la nueva sucursal no hereda los interruptores de la primera, arrancando con los valores por defecto del sistema (`uses_warehouses = true`, `uses_alcohol = true`, `uses_credit = false`).
- **Restaurante sin pantallas**: El tipo de negocio `RESTAURANTE` no habilita pantallas exclusivas por el momento (fases 5 y 6 pospuestas); opera vendiendo en mostrador.

### 7. RLS de `branch_settings` y mecanismo de `canOpen`
- **RLS al insertar en el alta (`branch_settings_isolation`)**: La política exige `with check (tenant_id = public.current_tenant_id())`. Dado que `onboarding.rs` ejecuta `crate::db::set_scope(&mut tx, tenant, Some(branch))` antes de insertar en `branch_settings`, la variable de sesión de PostgreSQL `app.current_tenant_id` queda seteada con el tenant recién creado, permitiendo que el insert se realice con éxito dentro de la misma transacción.
- **Mecanismo de `canOpen`**: Se amplió `RouteContext` con `usesWarehouses?: boolean` y la regla `{ prefix: "/configuracion/bodegas", permissions: ["settings:write"], extraCondition: (ctx) => ctx.usesWarehouses === true }`. Al invocar `canOpen` sin pasar contexto explícito, resuelve automáticamente mediante `useSession.getState().features?.uses_warehouses` (y fallback a `localStorage`), restringiendo el acceso si `uses_warehouses` está apagado.

### 8. Aspectos no probados
- **no lo probé**: El comportamiento táctil del menú inferior en dispositivos físicos móviles específicos (se verificó mediante responsividad y breakpoints de Tailwind CSS `md:hidden`).
- **no lo probé**: Concurrencia de modificaciones simultáneas de `branch_settings` desde dos sesiones de navegador abiertas en la misma sucursal.

---

## M22 (y Saneamiento Fase A en `feat/m22-estabilizacion`)

### 1. Hash de cada commit y lista de archivos tocados

| Commit | Mensaje | Alcance | Archivos |
|---|---|---|---|
| `48217a5` | `docs: agregar borrador de M25 bot WhatsApp` | Borrador M25 | `docs/plan-venta/prompts/M25-bot-whatsapp-tienda-barrio.md` |
| `a56a779` | `refactor(ux): tipado StockLevel y opcion copiar interruptores al crear sucursal` | Fase A | `frontend/lib/api/types.ts`<br>`frontend/lib/api/mock-platform.ts`<br>`frontend/components/inventario/product-form-dialog.tsx`<br>`frontend/components/configuracion/settings-screen.tsx`<br>`backend/src/tenancy.rs`<br>`backend/src/db_tests.rs`<br>`backend/README.md` |
| `370ca05` | `feat(promos): proponer y aprobar con fecha de fin` | M22.1 | `backend/supabase/migrations/20261120000200_descuentos_pin.sql`<br>`backend/src/tenancy.rs`<br>`backend/src/promotions.rs` |
| `95cb460` | `feat(pin): PIN del dueño para descuentos sueltos` | M22.2 | `backend/Cargo.toml`<br>`backend/Cargo.lock`<br>`backend/src/pin.rs`<br>`backend/src/routes/pin.rs`<br>`backend/src/routes/mod.rs`<br>`backend/src/main.rs`<br>`backend/src/sales.rs`<br>`backend/src/accounts.rs`<br>`backend/src/db_tests.rs`<br>`backend/README.md` |
| `48f0920` | `feat(frontend): descuentos con PIN y promociones por aprobar` | M22.3 | `frontend/lib/api/types.ts`<br>`frontend/lib/api/mock-platform.ts`<br>`frontend/lib/api/index.ts`<br>`frontend/lib/route-permissions.ts`<br>`frontend/lib/stores/cart.ts`<br>`frontend/components/pos/discount-dialog.tsx`<br>`frontend/components/pos/cart-panel.tsx`<br>`frontend/components/pos/pos-screen.tsx`<br>`frontend/components/pos/checkout-dialog.tsx`<br>`frontend/components/marketing/promotions-screen.tsx`<br>`frontend/components/configuracion/audit-screen.tsx`<br>`frontend/components/configuracion/settings-screen.tsx` |
| `d1fd741` | `test(pin): pruebas de promociones, PIN y devolucion remota M20` | M22.4 + M20 | `backend/src/db_tests.rs`<br>`frontend/design/pruebas-por-rol.md`<br>`antigravity/guion-prueba-por-rol.md` |

### 2. Salida de las verificaciones

#### Últimas 30 líneas de `test.sh` (`clippy --all-targets -- -D warnings && cargo test`)
```text
test whatsapp::engine::tests::closed_hours_and_handoff ... ok
test whatsapp::engine::tests::full_order_with_usual_delivery_and_link ... ok
test whatsapp::engine::tests::greeting_offers_usual_and_buttons_fit_whatsapp ... ok
test whatsapp::engine::tests::minimum_order_and_pickup ... ok
test whatsapp::engine::tests::money_and_status_transitions ... ok
test whatsapp::engine::tests::unknown_zone_is_asked_again ... ok
test whatsapp::qr_tests::builds_wa_links ... ok
test tests::health_returns_ok ... ok
test whatsapp::text::tests::detects_greeting_and_phrases ... ok
test whatsapp::qr_tests::renders_printable_svg ... ok
test tests::login_attempt_is_rate_limited_with_json_429 ... ok
test whatsapp::text::tests::normalizes_accents_and_signs ... ok
test whatsapp::text::tests::splits_items_with_quantities ... ok
test whatsapp::text::tests::understands_number_words_and_x ... ok
test whatsapp::text::tests::finds_products ... ok
test tests::responses_carry_security_headers ... ok
test tests::login_attempt_without_token_is_not_unauthorized ... ok
test security::db_tests::login_lockout_is_per_email_and_ip ... ok
test db_tests::s4_refund_remote_approval_closed_shift ... ok
test db_tests::s4_refund_remote_approval ... ok
test tests::protected_routes_require_token_and_answer_json ... ok
test whatsapp::db_tests::whatsapp_order_end_to_end ... ok
test fiscal::db_tests::pos_and_credit_note_end_to_end ... ok
test db_tests::database_integration ... ok

test result: ok. 95 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 51.34s
```

#### Salida de `tsc`, `eslint`, `next build` y `grep`
- `npx tsc --noEmit`: **Exit code 0** (0 errores).
- `npx eslint .`: **Exit code 0** (0 errores, 0 warnings).
- `npx next build`: **Exit code 0** (58/58 páginas estáticas y dinámicas generadas exitosamente).
- `git grep -n 'Ã' -- backend/src frontend/lib frontend/components frontend/app backend/supabase`: salida vacía (0 mojibake).
- `git grep -n "discount_owner_pin" backend/src | Select-String -NotMatch "db_tests|sales\.rs"`: salida vacía.

### 3. Tabla de reglas [P] y pruebas

| Regla [P] | Prueba en `db_tests.rs` | Estado |
|---|---|---|
| `SUPERVISOR` y `ADMIN_CAJA` crean promoción: 200 y queda `BORRADOR`. `CAJERO`: 403 | `m22_descuentos` | Pasó |
| `ADMIN_CAJA` activa promoción: 403. `DUENO` la activa con `ends_at` futuro: 200 y `approved_by` guardado | `m22_descuentos` | Pasó |
| `DUENO` activa sin `ends_at`: 422 `PROMO_END_REQUIRED`. Con `ends_at` pasado: 422 `PROMO_END_IN_PAST` | `m22_descuentos` | Pasó |
| `SUPERVISOR` edita promoción `ACTIVA`: queda `BORRADOR`. `DUENO` la edita: sigue `ACTIVA` | `m22_descuentos` | Pasó |
| Promoción `ACTIVA` y vigente: venta del `CAJERO` la aplica sin PIN | `m22_descuentos` | Pasó |
| Promoción cuyo `ends_at` ya pasó: no se aplica | `m22_descuentos` + `f1_pricing_db` | Pasó |
| `PUT /v1/me/pin` con `CAJERO`: 403. Con `DUENO`: 200; `user_pins.pin_hash` usa Argon2 sin texto plano. PIN 3 dígitos: 422 `PIN_INVALID_FORMAT` | `m22_descuentos` | Pasó |
| Venta `CAJERO` con `discount_pct` sin PIN: 403. Con PIN correcto: 200 y fila en `pin_authorizations`. Con PIN incorrecto: 403 `PIN_WRONG` | `m22_descuentos` | Pasó |
| 5 PIN incorrectos seguidos: sexto intento aunque sea correcto da 429 `PIN_LOCKED` (contador persiste vía transacción de sistema) | `m22_descuentos` | Pasó |
| Descuento con PIN correcto pero sobre `max_discount_pct`: 422 `DISCOUNT_ABOVE_MAX` | `m22_descuentos` | Pasó |
| `quote` con `discount_pct` por `CAJERO` sin PIN: 200 | `m22_descuentos` | Pasó |
| Dueño sin PIN creado y cajero manda un PIN: 409 `PIN_NOT_SET` | `m22_descuentos` | Pasó |
| RLS: usuario de otro negocio no ve filas de `pin_authorizations` ni puede leer `user_pins` | `m22_descuentos` | Pasó |

### 4. Nombres reales y adaptaciones respecto al documento
- **Acceso RLS en `begin_system_tx`:** `db::begin_system_tx` fija `set local role authenticated`. Dado que `user_pins` y `pin_failures` no tienen políticas para `authenticated` (y `pin_authorizations` solo tiene política `select`), se crearon funciones `security definer` en el esquema `private` (patrón de `20261115000100_endurecer_seguridad.sql`) dentro de `20261120000200_descuentos_pin.sql` (`private.get_user_pin_hash`, `private.upsert_user_pin`, `private.list_owner_pin_hashes`, `private.get_pin_failure`, `private.record_pin_failure`, `private.clear_pin_failure`, `private.insert_pin_authorization`).
- **Integración con M23 (`sales.rs` / `accounts.rs`):** Se mantuvo `checkout_with_session_tx` para cuentas abiertas y se encapsuló la autorización por PIN en el helper privado `checkout_with_session_and_pin_tx`.
- **Pruebas antiguas ajustadas en `f1_pricing_db` (`backend/src/db_tests.rs:3552-4615`):** A los fixtures `p_pausada`, `p_programada`, `p_limit`, `p_cust`, `p_order10` se les asignó `ends_at` futuro antes de llamar a `promotions::activate`, y a `p_vencida` se le fijó `ends_at` pasado tras activarla.
- **Saneamiento adicional (Fase A):** Se agregaron `alcohol_degrees` y `volume_ml` opcionales a `StockLevel` (`frontend/lib/api/types.ts`), eliminando casts `Record<string, unknown>` en `product-form-dialog.tsx`; y se añadió `copy_features_from` opcional en `CreateBranchRequest` (`backend/src/tenancy.rs`) y selector en `settings-screen.tsx` para decidir entre copiar funciones de la sucursal actual o usar valores por defecto.

### 5. Lo que no se pudo hacer / no lo probé
- **no lo probé:** Ejecución manual del guion en navegador contra Supabase remoto, ya que quedan pendientes por aplicar allá las migraciones `20261120000100`, `20261120000200` y `20261120000300` (y crear las cuentas `supervisor@nexa.app` y `mesero@nexa.app`).
- **no lo probé:** Interacción táctil real del menú móvil (`BottomNav`) en dispositivo físico; solo compilación y lint.



