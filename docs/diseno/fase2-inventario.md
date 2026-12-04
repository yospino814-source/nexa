# Fase 2 · Inventario del diseño definitivo (licorería y tienda)

Traspaso para un chat nuevo de Claude Code. Leé primero `nexa/CLAUDE.md` y
`nexa/frontend/AGENTS.md` (la versión de Next cambia APIs).

## Dónde estamos (2026-12-04, rama `feat/m22-estabilizacion`, sin push)

- **Diseño fuente de verdad:** `nexa/diseno-final/index.html`, el prototipo
  «NEXA · POS multinegocio». El usuario quiere el frontend **idéntico** a ese
  diseño. Hay 198 capturas de referencia en `nexa/diseno-final/capturas/`
  (`licor__*.png`, `mercado__*.png`, etc.; no están en git).
- **Fase 1 hecha (d65ffd2, bc0302b):** menú lateral del diseño
  (`components/nexa/design-shell.tsx`, `lib/design-nav.ts`,
  `app/design-shell.css`).
- **Fase 2 hecha hasta ahora:**
  - Inicio (009abbc): `components/inicio/home-screen.tsx`.
  - POS y cobro (29ea091): `components/pos/*`, `app/design-pos.css`.
  - Backend del POS (2e74a7e, 645b8d3, 92b1c74): transferencia, observaciones
    y domicilio desde el POS. Falta que Pedro aplique la migración
    `20261204000100`.
- **Lo que sigue (este chat):** las pantallas de Inventario para licorería y
  tienda. Después vienen Compras, Caja y personal, Clientes, etc. La fase 3
  construye las pantallas del diseño que no tienen backend.

## Cómo se pasa una pantalla al diseño (lo aprendido)

1. **CSS del prototipo copiado tal cual**, con sus mismos nombres de clase,
   en archivos `app/design-*.css`. Se importan en los layouts
   `app/(admin)/layout.tsx` y `app/(operacion)/layout.tsx`. No reescribir esas
   reglas a mano ni traducirlas a Tailwind. No copiar reglas genéricas
   (`button`, `input`, `#edit`), porque rompen las pantallas que todavía no
   se migraron.
2. **Ese CSS no está en capas y le gana a Tailwind.** Por ejemplo,
   `.pv button{color:inherit}` pisa `text-white`. Dentro de `.nx` o `.pv` hay
   que usar clases del diseño, no utilidades de Tailwind.
3. **El reset de Tailwind** quita el `margin:auto` de `<dialog>`, las
   negritas de los `h2`/`h3` y pone `svg{display:block}`. El diseño cuenta con
   los valores del navegador, así que hay que reponerlos.
4. **Variables:** `.pv` define `--pv`, `--ink`, `--mut`, `--line`, etc. Las
   pantallas de gestión usan `.nx`, con las variables `--nx-*` de
   `app/design-nx.css`.
5. **Componentes base:**
   - `NxPage` (`components/nexa/nx.tsx`): miga «Sede / Tipo de negocio»,
     título, subtítulo y acciones. `kind="pv"` para el POS.
   - `NxIcon`: trazos del prototipo.
   - `NxEmpty`: estado vacío.
   - `PvModal` (`components/pos/pv-modal.tsx`): diálogo del diseño.
6. **Para leer el diseño:** el prototipo se abre con playwright-core y el
   Chrome del sistema (`C:/Program Files/Google/Chrome/Application/chrome.exe`).
   - Cambiar de negocio: `mxSwitch('licor'|'mercado'|'rest'|'pan')`.
   - Abrir una vista: `openView('<id>')`.
   - Sacar el HTML de `#ops` para copiar el marcado exacto.
7. **Para comparar:** levantar la app en modo demo y capturar la misma vista.
   - Puerto 3005, con `NEXT_PUBLIC_USE_BACKEND=false` y las variables de
     Supabase vacías.
   - La primera pantalla pide sede: elegir «Sede Centro» y «Continuar».
   - En Git Bash, anteponer `MSYS_NO_PATHCONV=1`.
   - Hay scripts de ejemplo en el chat anterior: `app-shots.mjs`,
     `pos-app.mjs` y `dom.mjs`. Si el scratchpad se borró, se rehacen en pocas
     líneas.
8. **No se pierde ninguna función actual.** Si el diseño no la dibuja, se
   agrega con el mismo lenguaje visual y en un bloque de CSS marcado como
   «Agregados de Nexa».
9. **Textos que no se copian del diseño:**
   - «Precios finales con impuestos incluidos»: los precios se guardan **sin
     IVA** y el impuesto se suma encima.
   - Textos de demo o de prueba, y «Negocio de demostración».
   - La UI va en español de Colombia con **voseo**.

## Vistas de Inventario del diseño y su ruta en la app

| Vista del diseño (id) | Captura | Ruta / componente actual |
|---|---|---|
| Productos y códigos (`catalog`) | `licor__catalog.png`, `mercado__catalog.png` | `/inventario` → `components/inventario/inventory-screen.tsx`; `/inventario/producto*` → `product-screen.tsx`, `product-form-dialog.tsx`, `stock-dialog.tsx`, `tier-prices-dialog.tsx` |
| Existencias (`inv0`) | `*__inv0.png` | pestaña o vista dentro de `inventory-screen.tsx` (revisar) |
| Lotes y vencimientos (`lots`) | `*__lots.png` | `/inventario/vencimientos` → `expiring-lots-screen.tsx` |
| Movimientos (`inv4`) | `*__inv4.png` | `/inventario/movimientos` → `kardex-screen.tsx` |
| Pérdidas y sobrantes (`inv5`) | `*__inv5.png` | `/inventario/ajustes` → `adjustments-screen.tsx` |
| Conteo físico (`inv6`) | `*__inv6.png` | `/conteo` → `count-screen.tsx` (ojo: está en `app/(conteo)/`, con su propio layout fuera del menú) |
| Traslados (`inv7`) | `*__inv7.png` | `transfer-dialog.tsx` (no tiene ruta propia) |
| Alertas (`inv8`) | `*__inv8.png` | sin pantalla: va en fase 3 si no hay backend |
| sin vista en el diseño | — | modificadores, etiquetas, importar, `/configuracion/tarifas` (`components/configuracion/tiers-screen.tsx`) y `/configuracion/bodegas` (`locations-screen.tsx`): llevarlos al sistema `.nx` |

## Reparto en agentes (lo pidió el usuario para avanzar más rápido)

**Paso 0, lo hace el chat principal antes de lanzar agentes.** Es lo único
que comparten todos.

1. Extraer del prototipo las reglas de las vistas de inventario
   (tablas, pestañas, filtros, formularios de página, `.mxform`, `.tfgrid`,
   `.settoggle`, `.setactions`, etc.). Copiarlas en `app/design-inv.css`, con
   el mismo criterio de `design-pos.css`, e importarlo en el layout admin.
2. Si hacen falta piezas comunes (tabla, pestañas, barra de filtros),
   crearlas una sola vez en `components/nexa/nx.tsx`.
3. Commit. Así los agentes no se pisan.

**Después, 4 agentes en paralelo, cada uno con archivos distintos:**

- **A · Productos y códigos + Existencias:**
  - archivos: `inventory-screen.tsx`, `product-screen.tsx`,
    `product-form-dialog.tsx`, `stock-dialog.tsx`, `tier-prices-dialog.tsx`;
  - referencia: capturas `catalog` e `inv0` de licor y mercado.
- **B · Lotes y vencimientos + Movimientos + Traslados:**
  - archivos: `expiring-lots-screen.tsx`, `kardex-screen.tsx`,
    `transfer-dialog.tsx`;
  - referencia: capturas `lots`, `inv4` e `inv7`.
- **C · Pérdidas y sobrantes + Conteo físico:**
  - archivos: `adjustments-screen.tsx`, `count-screen.tsx`;
  - referencia: capturas `inv5` e `inv6`.
- **D · Pantallas sin vista en el diseño, llevadas al sistema `.nx`:**
  - archivos: `modifiers-screen.tsx`, `labels-screen.tsx`, `import-screen.tsx`
    y `components/configuracion/tiers-screen.tsx` y `locations-screen.tsx`.

**Reglas para cada agente** (ponerlas en su prompt):

- Tocar solo sus archivos. Si necesita CSS que no está en `design-inv.css`,
  agregarlo al final en un bloque con su letra.
- Copiar el marcado del prototipo (`openView` + `#ops`) y comparar contra
  su captura.
- No perder funciones, permisos (`can()`) ni mocks.
- No commitear. Al terminar, correr `npx tsc --noEmit` y `npx eslint` sobre
  sus archivos.
- Devolver la lista de archivos tocados y las diferencias que no pudo
  igualar.

**Al final, el chat principal:**

1. Une los cambios y corre `npx tsc --noEmit && npx eslint . && npx next build`.
2. Captura cada vista en el demo y la compara con el diseño.
3. Hace commits chicos, en español, terminados en
   `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Reglas del proyecto que no se rompen

- No aplicar migraciones ni hacer `supabase db push`, y **no hacer push**:
  eso lo hace Pedro.
- No leer ni editar `backend/.env` ni `frontend/.env.local`.
- **No commitear:**
  - `backend/src/db_tests.rs`: tiene cambios ajenos y no compila, porque le
    falta `discount_owner_pin` en unos 50 literales;
  - el borrado de `frontend/public/plantilla-productos.csv`;
  - `diseno-final/capturas/`.
- Antes de borrar archivos del frontend, mostrar la lista exacta y esperar el
  visto bueno.
- UTF-8 sin BOM y LF. `git grep -n 'Ã'` no debe mostrar texto (los PNG viejos
  no cuentan).

## Preguntas abiertas para Pedro (vienen del POS)

1. Impuesto del cobro del domicilio: va exento hasta que opine el contador.
2. Código DIAN de Transferencia: se usó el 47, igual que Nequi/QR.
3. Cancelar un domicilio del POS en el tablero no anula la venta. ¿Se queda
   así?
4. Borrar los archivos sin uso `components/nexa/operation-topbar.tsx`,
   `sidebar.tsx` y `bottom-nav.tsx`.
