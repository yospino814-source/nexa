# Nexa POS — Documento Maestro Completo (Contexto para ChatGPT)

> **Propósito de este documento:** Explicar de forma completa, precisa y autocontenida qué es **Nexa POS**, cómo está construido, qué tiene implementado hoy, cómo funciona su arquitectura, cuáles son sus reglas de negocio y seguridad, y cuál es su estrategia comercial y hoja de ruta en Colombia.

---

## 1. ¿Qué es Nexa POS?

**Nexa POS** es un sistema de **punto de venta (POS) y gestión en la nube** diseñado específicamente para el mercado colombiano, enfocado inicialmente en **tiendas de barrio y licorerías**, y posteriormente en **restaurantes** (corrientazos y comidas rápidas).

El objetivo actual del proyecto es **salir a vender** a negocios reales para que lo usen todos los días, compitiendo contra soluciones locales como Alegra, Siigo, Treinta, Loggro, Bold POS y Fudo, evitando sus principales puntos de dolor (precios con trampas, topes ocultos de documentos, cobros por módulos básicos y mal soporte).

---

## 2. Estructura del Workspace y Repositorio

La carpeta de trabajo raíz (`desarrolloconjunto/`) contiene el producto y material de apoyo:

- **`nexa/`** — **El producto completo en un solo repositorio** (`github.com/yospino814-source/nexa`):
  - `backend/` — API en **Rust** y migraciones SQL para **Supabase (Postgres)**.
  - `frontend/` — Aplicación web en **Next.js**.
  - `despliegue/` — Archivos de Docker, Caddy (`Caddyfile`), scripts de respaldo y guía de instalación en VPS.
  - `docs/` — Plan de venta (`plan-venta/`), investigación de mercado (`00-HALLAZGOS.md`), hoja de ruta (`01-HOJA-DE-RUTA.md`), prompts de trabajo (`plan-venta/prompts/`) y matriz de roles y permisos (`roles-y-permisos.md`).
  - `antigravity/` — Especificaciones y reportes de módulos (`M01` a `M24`), guías de fases (`TERMINADA-fase-0` a `fase-2`, `fase-3` a `fase-8`, `fase-S`) y reglas estrictas de desarrollo (`00-LEEME.md`).
  - `CLAUDE.md` y `README.md` — Reglas del repositorio y resumen general.
- **`ventas/`** — Material comercial: análisis de mercado, prospectos, mensajes y presentaciones.
- **`prompts/` y `prompts-stitch/`** — Prompts de diseño de pantallas.
- **`respaldos/`** — Parches, logs y copias de seguridad.
- **`_archivo/`** — Material histórico sin uso (incluye copia comprimida de los antiguos repositorios separados `nexa-backend` y `nexa-frontend`).
- **`pos-prd.md`** — PRD inicial del frontend.

---

## 3. Stack Tecnológico

### Backend (`nexa/backend/`)
- **Lenguaje y Framework:** Rust (edición 2024) con **Axum 0.8** + **Tokio**.
- **Base de datos:** **Supabase Postgres** conectado mediante **sqlx 0.8** (soporte para UUID, Chrono, JSON y `rust_decimal`).
- **Precisión financiera:** `rust_decimal` (nunca `f64` para dinero).
- **Seguridad y utilidades:** `jsonwebtoken`, `argon2`, `hmac`, `sha2`, `tower-http`, `tower_governor` (rate limiting), `reqwest`, `qrcode`.
- **Pruebas:** `scripts/test.sh` levanta pruebas con Docker (Postgres 17 + shim de Supabase), además de pruebas unitarias e integración en `db_tests.rs`.

### Frontend (`nexa/frontend/`)
- **Framework:** **Next.js 16.4.6** (App Router) + **React 19.3.0** + **TypeScript 5**.
- **Estilos y UI:** **Tailwind CSS v4**, `shadcn`, `@base-ui/react`, `lucide-react`, `tw-animate-css`.
- **Estado y datos:** **Zustand 5** + `@supabase/ssr` y `@supabase/supabase-js` para autenticación.
- **Impresión y códigos:** `jsbarcode` para códigos de barras y `window.print()` (`PrintArea`) para tiquetes.
- **Capa de API única:** Todo acceso a datos pasa por `lib/api/index.ts` (con tipos en `lib/api/types.ts`), el cual soporta **modo real** (contra el backend Rust) y **modo demo** completo con mocks realistas en pesos colombianos (COP).

### Despliegue (`nexa/despliegue/`)
- Arquitectura en VPS (pensada para ~8 GB RAM y 4 vCPU):
  `Internet -> Caddy (HTTPS automático, puertos 80/443) -> Next.js -> API Rust -> Supabase`
- Ni el frontend ni la API Rust quedan expuestos directamente; Caddy gestiona el tráfico y los certificados TLS. La base de datos y autenticación viven en Supabase (Plan Pro recomendado para evitar pausas y tener backups).

---

## 4. Arquitectura y Reglas de Ingeniería (No Negociables)

El proyecto sigue reglas muy estrictas documentadas en `nexa/CLAUDE.md` y `nexa/antigravity/00-LEEME.md`:

1. **Multi-tenant con RLS (Row Level Security):**
   - Los negocios son `tenants` y las sedes son `branches`.
   - Toda consulta de usuario abre una transacción con `tenancy::begin(...)` o `tenancy::begin_in_branch(...)`, verifica permisos inmediatamente con `scope.require_permission("modulo:accion")`, y se aísla con políticas RLS (`public.in_scope(tenant_id, branch_id)` o `tenant_id = public.current_tenant_id()`).
   - Las funciones `security definer` van exclusivamente en el esquema `private`, nunca en `public`. Prohibido `grant` a `anon` o políticas `using (true)` en datos de negocio/personas.
   - Los procesos en segundo plano usan `db::begin_system_tx`.
2. **Dinero y cantidades exactas:**
   - Dinero en `numeric(14,2)` en Postgres y `rust_decimal::Decimal` en Rust (llega como `string` al frontend). Nunca flotantes (`f64`).
   - Cantidades en `numeric(14,4)` (permite ventas por peso/fracciones como `KG` y `G`).
   - Precios almacenados **sin IVA**; el impuesto se suma encima y se congela por línea al vender.
3. **Idempotencia obligatoria:**
   - Toda operación que mueve dinero o inventario por acción del cliente (ventas, devoluciones, gastos, compras, abonos, pagos) recibe un `id` UUID generado en el cliente/navegador.
   - Si llega repetido con el mismo cuerpo, devuelve el resultado guardado; si cambia el cuerpo, responde `409 IDEMPOTENCY_CONFLICT`.
4. **Concurrencia y bloqueos:**
   - Toda validación de saldo, cupo, límite o estado se hace bloqueando filas con `FOR UPDATE` dentro de la misma transacción.
5. **Trazabilidad y mutaciones centralizadas:**
   - **Stock:** Toda escritura de inventario pasa por `inventory::apply_delta_tx`.
   - **Caja:** Todo movimiento de efectivo pasa por `cash::record_movement_tx`.
   - **Numeración:** `sequences::next_tx(...)`.
   - **Auditoría:** `audit::record_tx(...)` registra acciones críticas con estado previo y posterior.
   - **Efectos externos:** Se encolan en la tabla `outbox` para ser procesados por un worker.
6. **Catálogos y estados:**
   - Catálogos fijos en `tbl_tipos_maestra` leídos con `public.tipo_id('CAB', 'COD')`.
   - Estados de tablas nuevas en `text` con `check (status in (...))`.
7. **Frontend y experiencia de usuario:**
   - Todo texto de la UI está en **español de Colombia con voseo** (*"Cobrá"*, *"Guardá"*), directo y claro para un tendero.
   - Lo que el usuario no tiene permiso de usar (`useSession().can("x:y")`) **no se muestra**.
   - El **modo demo** debe funcionar completo con datos colombianos en COP.
8. **Regla legal:**
   - El análisis funcional inicial se inspiró en caja negra de *vendix.online*, pero está estrictamente prohibido copiar código, SQL, textos o assets de Vendix.

---

## 5. Base de Datos: Cómo Funciona (PostgreSQL + Supabase + RLS)

La base de datos es **PostgreSQL alojado en Supabase**, gestionada mediante **24 archivos de migración secuenciales** en `nexa/backend/supabase/migrations/` (desde `20260924000100_core_tenancy.sql` hasta `20261120000300_cuentas_abiertas.sql`).

### Cómo se conecta el Backend y se aplica el aislamiento (RLS)
1. **Rol restringido obligatorio:** Al crear el pool de conexiones (`db::connect`), cada conexión ejecuta `set role authenticated` para que **siempre** apliquen las políticas de **Row Level Security (RLS)** (nunca se opera con un rol que se salte RLS).
2. **Contexto por transacción (`db::begin_scope_tx` y `tenancy::begin_in_branch`):**
   - Cada petición HTTP abre una transacción en Postgres y ejecuta `set local role authenticated`.
   - En un solo viaje a la base de datos configura variables de sesión locales a la transacción (`set_config(..., true)`):
     - `request.jwt.claims` (con `sub` y `app_metadata`).
     - `app.current_tenant_id` (el negocio resuelto por membresía).
     - `app.current_branch_id` (la sucursal activa, o vacío si la membresía abarca todas las sucursales).
   - Si no hay contexto (`''`), las políticas RLS fallan cerrado (*fail-closed*) y no devuelven nada.
3. **Procesos en segundo plano:** Trabajos sin sesión de usuario (como envío fiscal o workers) usan `db::begin_system_tx`, fijando explícitamente el `tenant` y `branch` ya resueltos.
4. **Esquema `private` vs `public`:** Las funciones `security definer` viven en el esquema `private`, nunca en `public`. Nunca se otorga acceso (`grant`) al rol `anon` ni se crean políticas `using (true)` en tablas de negocio o personas.
5. **Claves foráneas compuestas:** Todas las relaciones entre tablas de negocio usan claves foráneas compuestas con `tenant_id` (ej. `(tenant_id, branch_id)` o `(tenant_id, id)`), impidiendo a nivel de motor relacional que un registro apunte a otro negocio.
6. **Bloqueos transaccionales:** Validaciones de stock, saldos, cupos o estados se hacen bloqueando las filas con `FOR UPDATE` dentro de la misma transacción.

### Tablas principales por dominio

- **Tenencia, Usuarios y Seguridad:**
  - `tenants`, `branches`, `users`, `memberships`, `user_active_context`.
  - `permissions`, `role_permissions`, `tenant_role_overrides` (permisos base por rol + personalizaciones por negocio).
  - `invitations`, `login_attempts`, `branch_settings`, `audit_log`, `outbox` (cola de efectos externos), `document_sequences`, `tenant_counters`.
  - `user_pins`, `pin_failures`, `pin_authorizations` (autorizaciones con PIN del dueño/supervisor).
  - `tbl_tipos_maestra`: tabla maestra jerárquica para catálogos fijos (roles, impuestos, tipos de documento, etc.), consultada con `public.tipo_id('CAB', 'COD')`.
- **Catálogo, Precios y Modificadores:**
  - `product_categories`, `products`, `branch_products`, `product_images`.
  - `recipes`, `recipe_items` (recetas e insumos).
  - `option_groups`, `options`, `product_option_groups` (modificadores/adiciones con sobreprecio y descuento de insumo).
  - `price_tiers`, `product_tier_prices` (tarifas/listas de precios).
- **Inventario, Lotes y Compras:**
  - `locations` (bodegas/ubicaciones), `stock`, `stock_reservations`, `stock_alerts`, `inventory_movements` (kardex), `inventory_adjustments`.
  - `lots`, `cost_layers` (capas de costo FIFO / CPP).
  - `suppliers`, `supplier_products`, `purchase_receipts`, `purchase_receipt_items`, `purchase_receptions`, `purchase_reception_items`.
  - `payables`, `payable_payments` (cuentas por pagar a proveedores), `expense_categories`, `expenses` (gastos).
  - `import_sessions` (importación masiva por CSV).
- **Ventas, Caja, Cuentas Abiertas y Promociones:**
  - `cash_registers`, `cash_sessions` (turnos de caja), `cash_movements` (entradas/salidas de efectivo).
  - `orders`, `order_items`, `order_item_options`, `order_item_lots`, `payments`.
  - `restaurant_tables`, `kds_stations`.
  - `open_accounts`, `open_account_lines` (cuentas abiertas por mesa o por nombre en mostrador).
  - `refunds`, `refund_items` (devoluciones y anulaciones).
  - `promotions`, `promotion_targets`, `promotion_redemptions`, `coupons`, `coupon_targets`, `coupon_redemptions`.
- **Clientes, Crédito (Fiado) y Cartera:**
  - `customers`, `customer_wallets`, `wallet_movements`.
  - `receivables`, `receivable_installments`, `receivable_payments` (cartera / fiado y abonos).
  - `layaways`, `layaway_installments`, `layaway_payments` (plan separe), `quotes` (cotizaciones).
- **Fiscal y WhatsApp:**
  - `fiscal_settings`, `fiscal_documents` (documentos DIAN).
  - `whatsapp_bots`, `whatsapp_delivery_zones`, `whatsapp_conversations`, `whatsapp_messages`, `whatsapp_orders` (bot "Nexi").

---

## 6. ¿Qué tiene implementado Nexa hoy?

### Módulos del Backend (`nexa/backend/src/`)
- **Core y Seguridad:** `auth.rs`, `tenancy.rs`, `permissions.rs`, `pin.rs` (autorización con PIN sin cerrar sesión), `invitations.rs`, `users.rs`, `onboarding.rs`, `accounts.rs`, `audit.rs`, `security.rs`, `tiers.rs`, `settings.rs`, `locations.rs`.
- **Catálogo e Inventario:** `catalog.rs`, `products.rs`, `product_images.rs`, `options.rs` (modificadores con mínimo/máximo, sobreprecio y descuento de insumo), `pricing.rs`, `inventory.rs`, `csv_import.rs`, `procurement.rs`, `payables.rs`.
- **Ventas, Caja y Clientes:** `sales.rs`, `sales_history.rs`, `orders.rs` (incluye soporte en modelo para `table_id`, `waiter_id`, `tip_amount`, `inc_amount`), `registers.rs`, `cash.rs`, `refunds.rs`, `expenses.rs`, `customers.rs`, `credit.rs` (fiado), `receivables.rs` (cartera), `coupons.rs`, `promotions.rs`.
- **Reportes:** `reports/` (`dashboard.rs`, `metrics.rs`, `queries.rs`, `csv.rs`).
- **Bot de WhatsApp ("Nexi"):** `whatsapp/` (`engine.rs` puro y testeado, `cloud.rs`, `text.rs`). Permite tomar pedidos por WhatsApp.
- **Facturación Fiscal DIAN:** `fiscal/` (motor DIAN propio en Rust: `ubl/`, `cufe.rs`, `signer.rs`, `dian_client.rs`, `dian_worker.rs`, `representation.rs`; en proceso de habilitación DIAN).
- **Rutas HTTP (`routes/`):** `administracion`, `catalogo`, `clientes`, `compras`, `cuentas`, `inventario`, `ordenes`, `pin`, `reportes`, `ventas`.

### Pantallas del Frontend (`nexa/frontend/app/`)
Organizadas en grupos de rutas:
- **`(publico)/`:** `/login`, `/login/restablecer`, `/registro`, `/onboarding`.
- **`(operacion)/`:** `/pos` (punto de venta), `/caja` (apertura, movimientos, cierre), `/cuentas`.
- **`(admin)/`:**
  - `/panel` (dashboard con métricas reales)
  - `/ventas` y `/ventas/productos`
  - `/ordenes` y `/ordenes/devoluciones`
  - `/clientes`, `/clientes/[id]` y `/cartera`
  - `/inventario`, `/inventario/producto` (`nuevo`, `[id]`), `/inventario/ajustes`, `/inventario/movimientos`, `/inventario/etiquetas`, `/inventario/importar`, `/inventario/modificadores`, `/inventario/vencimientos`
  - `/compras`, `/compras/proveedores`, `/compras/por-pagar`
  - `/gastos`
  - `/marketing/cupones`, `/marketing/promociones`
  - `/modulos`, `/pedidos`
  - `/configuracion/` (`negocio`, `bodegas`, `cajas`, `usuarios`, `facturacion`, `whatsapp`, `tarifas`, `auditoria`)
- **`(conteo)/`:** `/conteo` (conteo físico de inventario).

### Estado de Fases y Módulos (`nexa/antigravity/modulos/00-INDICE.md`)
- **Terminadas y aprobadas:**
  - **Fase 0:** Plataforma base (multi-tenant, auth, RLS).
  - **Fase 1:** POS y caja.
  - **Fase 2 (2A y 2B):** Inventario, compras y proveedores.
  - **Fase 3 (M01–M09):** Clientes, venta a crédito (fiado), abonos, cartera e importación CSV. Aprobada el 2026-11-10.
  - **Fase S (M10–M17):** Salida a producción (onboarding, invitaciones, datos del negocio/sucursales, permisos y navegación por rol, vista de ventas, panel real, reportes y CSV). Aprobada en código el 2026-11-11.
- **Pendientes por ejecutar (`M18` a `M24`):**
  - `M18`: Correcciones del demo y datos de licorería.
  - `M19`: Despliegue en el VPS.
  - `M20`: Prueba por rol contra la base real (tras aplicar migraciones en Supabase).
  - `M21`–`M24`: Nueva matriz de roles y permisos (cierre ciego, costos ocultos), descuentos/promociones aprobados por el Dueño con PIN y fecha de fin, cuentas abiertas (por mesa y por nombre) con cobro compartido, y experiencia adaptada por tipo de negocio.
- **Pospuestas por decisión de producto:**
  - **Fase 4 (Facturación Electrónica DIAN):** La salida inicial va sin facturación electrónica, enfocada en negocios no obligados a facturar (no responsables de IVA). Cada venta sigue dejando su fila `PENDIENTE` en `fiscal_documents`.
  - **ICL (Impuesto a los Licores):** Pausado en facturación hasta confirmación contable; los productos solo guardan `alcohol_degrees` y `volume_ml`.
  - También pospuestas: Fases 5 y 6 completas (restaurante avanzado y tienda online/WhatsApp completo), Fase 7 parcial (IA/OCR) y Fase 8.

---

## 7. Matriz de Roles y Permisos (`nexa/docs/roles-y-permisos.md`)

En el borrador más reciente (borrador 3, base de `M21`–`M24`):
- **Roles siempre disponibles:** `Dueño`, `Administrador de caja (encargado)`, `Cajero`.
- **Roles opcionales:** `Repartidor` (común en licorerías), `Supervisor`, `Bodega`.
- **Roles condicionales por interruptor del negocio:** `Mesero` (si activa *"Usa mesas"*) y `Cocina` (si activa *"Usa cocina o barra"*).
- **Reglas operativas clave:**
  - **Cierre ciego:** El cajero cuenta y registra el efectivo sin ver cuánto esperaba el sistema; la diferencia solo la ve quien tiene `cash:see_expected`.
  - **Costos y márgenes ocultos:** Solo el `Dueño` ve costos de compra (`costs:read`) y utilidades/márgenes (`margins:read`).
  - **Descuentos y promociones:** Supervisor/Admin proponen; **solo el Dueño aprueba** (incluso desde su celular o con su PIN) y siempre con **fecha y hora de fin obligatoria**.
  - **PIN de autorización:** Permite autorizar anulaciones, devoluciones o descuentos sueltos en la misma caja sin cambiar de sesión, dejando rastro en auditoría.
  - **Cuentas abiertas:** Permiten atender por mesa o por nombre en mostrador; todos los roles de piso ven todas las cuentas abiertas y cualquiera con permiso puede cobrarlas, registrando quién abrió, quién agregó cada ítem y quién cobró.
  - **Fiado:** Aunque existe en código (`credit:*`), en la salida inicial se oculta mediante interruptor para priorizar cuentas abiertas y ventas de mostrador.

---

## 8. Contexto de Mercado en Colombia y Hoja de Ruta (`nexa/docs/plan-venta/`)

### Hallazgos del Mercado (`00-HALLAZGOS.md`)
- En Colombia hay ~450.000 tiendas de barrio (mueven ~48% del consumo masivo), y cerca del 85% aún no usa POS.
- **Competencia y sus fallas:**
  - *Alegra ($25.900+):* sube de plan si el negocio vende más de $10M/mes; lento con inventarios grandes.
  - *Siigo ($28.750+):* plan base limitado a 240 documentos/año; interfaz lenta y mal soporte.
  - *Treinta ($39.900+):* facturación electrónica solo en plan Pro ($79.900) y **no permite vender por peso**.
  - *Loggro ($54.990 tienda / $120.990 restobar):* topes de documentos, fallas de desconexión/comandas.
  - *Fudo ($62.900 base):* cobra mesas, cocina, Rappi y facturación aparte (termina costando $200k–$260k).
  - *Toteat ($139.900+):* cobra además un % sobre la venta neta.
- **Normativa DIAN:** Los no responsables de IVA (persona natural, <3.500 UVT, un solo local) no están obligados a emitir documento electrónico POS; las licorerías, minimercados y Régimen Simple sí. Esto permite ofrecer un **plan gratis sin facturación** y monetizar cuando el negocio crece o queda obligado.

### Hoja de Ruta para Salir a Vender (`01-HOJA-DE-RUTA.md`)
- **Etapa A (Lista para vender a tiendas y licoreras):**
  - `A1`: Completar **habilitación DIAN** del motor propio (`docs/auditoria/fiscal-gemini/11-PLAN-HABILITACION-DIAN.md`).
  - `A2`: **Link de pago Bold** para pedidos del bot de WhatsApp (procesar `WHATSAPP_PAYMENT_LINK`).
  - `A3`: Recordatorio de **fiado por WhatsApp** con link de pago.
  - `A4`: **Venta por peso y a granel** (aprovechando `KG`/`G` y `numeric(14,4)`).
  - `A5`: **Datáfono Bold integrado** (`POST /payments/app-checkout`) para enviar el monto directo sin digitarlo a mano.
- **Etapa B (Resiliencia):**
  - `B1`: **Modo offline (PWA + IndexedDB)** para vender sin internet y sincronizar al reconectar (ya tiene la base lista gracias a la idempotencia por UUID).
- **Etapa C (Restaurante mínimo — corrientazos y comidas rápidas):**
  - Ya existe gran parte de la base en código (`restaurant_tables`, `waiter_id`, `tip_amount`, `INC8`, `options.rs` con modificadores completos, `recipes`).
  - Falta: `C1` Menú del día/combos y descuento de insumos por receta al vender; `C2` Cuentas abiertas por mesa, precuenta y propina según Ley 1935; `C3` Comandas impresas por estación y vista de mesero en celular.
- **Etapa D (Post-primeros clientes):**
  - **Bre-B** con QR dinámico y confirmación automática (Kushki/Mono/Wompi).
  - Recargas y pago de servicios con **Puntored**.
  - Pantalla de cocina en tablet, plano gráfico de mesas, menú QR.
  - Integración con **Rappi / DiDi Food** y pedido sugerido a proveedores (BEES, Juntos+, Surtiapp).
  - **ICL** en factura cuando un contador valide la tarifa.

### Estrategia Comercial
1. **Precio transparente sin trampas:** Plan de ~$29.900–$39.900 COP/mes con documentos POS ilimitados y mismo precio al renovar.
2. **Plan gratis sin facturación** para tenderos no obligados a facturar.
3. **Canal de contadores** (15–20% de comisión recurrente + usuario gratis).
4. **Soporte humano por WhatsApp** (<1 hora de respuesta).
5. **Kit de hardware** (impresora + lector) en cuotas con plan anual.
6. **Control de costos de WhatsApp:** Considerando que desde octubre de 2026 Meta cobra los mensajes de utilidad dentro de la ventana de 24h (tras 1.000 respuestas de servicio gratis/mes).

---

## 9. Verificación, Despliegue y Flujo de Desarrollo

Antes de dar cualquier cambio por terminado, el proyecto exige pasar todas las comprobaciones:
- **Backend:**
  ```sh
  cd backend && ./scripts/test.sh
  # o manualmente:
  cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
  ```
- **Frontend:**
  ```sh
  cd frontend && npx tsc --noEmit && npx eslint . && npx next build
  ```
- **Codificación:** UTF-8 sin BOM, fin de línea LF, sin caracteres corruptos por encoding (`git grep -n 'Ã'` debe dar vacío).
- **Migraciones:** Cada cambio de esquema es un archivo nuevo `YYYYMMDDHHMMSS_nombre.sql`; las migraciones viejas nunca se editan y solo el dueño del proyecto (`Pedro`) las aplica a Supabase y hace `git push`.
- **Despliegue y respaldos (`nexa/despliegue/`):** Se ejecuta con Docker Compose (`backend.Dockerfile`, `frontend.Dockerfile` y `Caddyfile` en `/opt/nexa/despliegue`) e incluye scripts `respaldar.sh` / `restaurar.sh` para generar archivos `.dump` de Supabase antes de migrar.
