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
