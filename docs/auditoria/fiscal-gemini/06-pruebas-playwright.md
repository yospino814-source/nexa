# Auditoría QA End-to-End y UX con Playwright — Módulo Fiscal NEXA POS

**Fecha:** 2026-12-15  
**Entorno de prueba aislado:**
- Base de datos: **PostgreSQL 18 efímero temporal** (`temporary-postgres.mjs`), 33 migraciones aplicadas, destruido automáticamente al finalizar. **No se tocó producción ni datos reales.**
- Backend: `nexa-backend.exe` recién compilado desde el código actual (`cargo build --offline`), puerto local `18085`, `FISCAL_WORKER=0`, `AUTH_AUTO_VERIFY_EMAIL=1`.
- Frontend: Next.js `16.4.6` (`next dev --port 13205`), `NEXT_PUBLIC_USE_BACKEND=true`, `BACKEND_URL=http://127.0.0.1:18085`.
- Navegador real: **Chromium** (`playwright-core` 1.66.0, build `chromium-1223`).
- Datos 100% sintéticos: `ana.qa@ejemplo.test` (Dueño), `cajero.qa@ejemplo.test` (Cajero), `"Licorera QA Sintetica S.A.S."`, NIT `900123456` (DV `8`), `"Carlos Sintetico QA"`.

**Evidencias visuales capturadas:** `docs/auditoria/fiscal-gemini/06-evidencias/` (12 capturas PNG) y datos crudos en `docs/auditoria/fiscal-gemini/06-qa-results.json`.

---

## 1. Resultados de los 25 flujos End-to-End

| # | Flujo probado | Estado real | Evidencia y hallazgo observado en navegador |
|---:|---|---|---|
| 1 | Registro de cuenta (`/registro`) | **PASS** | Cuenta sintética `ana.qa@ejemplo.test` creada correctamente. |
| 2 | Inicio de sesión (`/login`) | **PASS** | Autenticación con cookie HttpOnly + JWT Bearer; redirige a `/panel` (o `/onboarding`). |
| 3 | Creación del negocio (`/onboarding`) | **PASS** | Flujo 2 pasos ("Revisar datos" → "Crear negocio") muestra "Tu negocio está listo". |
| 4 | Selección del tipo de negocio | **PASS** | `radiogroup` accesible (`role="radio"`, `aria-checked`) permite elegir "Licorera". |
| 5 | Configuración tributaria (`/configuracion/negocio`) | **PARCIAL (UX-02)** | Razón social guardada, pero el enlace desde Facturación abre la pestaña `POS` por defecto en vez de `Datos del Negocio`. |
| 6 | Registro del NIT | **PASS** | NIT `900123456` guardado y reflejado en la tarjeta "Emisor del negocio" en `/configuracion/facturacion`. |
| 7 | Verificación del dígito de verificación | **PASS** | UI auto-calcula `DV = 8` en vivo (`01-negocio-tributario.png`) y `PUT /v1/business` rechaza `dv = "0"` con **HTTP 422**. |
| 8 | Selección de sede | **PASS** | Al crear segunda sede ("Sede Norte QA", HTTP 201), aparece `BranchPicker` en `SessionGate` y el selector de 2 sedes en `/configuracion/facturacion`. |
| 9 | Configuración de resolución | **PARCIAL (UX-01)** | Resolución `187640000001` y vigencias **sí se guardan en BD** (confirmado en F23), pero el mensaje `"Guardado."` desaparece al instante porque `key` remonta `SettingsForm`. |
| 10 | Configuración de prefijo | **PARCIAL (UX-01)** | Prefijos `POSQ` y `NCQ` guardados y persistidos (sin feedback visible por `UX-01`). |
| 11 | Configuración de consecutivos | **PARCIAL (UX-01)** | `next_number=1` y `range_to=5000` guardados; al recargar el campo queda bloqueado (`disabled`) como corresponde. |
| 12 | Registro de clientes (`/clientes`) | **PASS (con brecha UX-10)** | Cliente creado (HTTP 201), pero API devuelve `missing_fiscal: ["municipio", "dirección de facturación"]`, contradiciendo Res. 000202/2025. |
| 13 | Registro de productos | **PARCIAL** | Pantalla `/inventario/producto/nuevo` accesible; payload mínimo de API devolvió `422` por campos adicionales requeridos por contrato. |
| 14 | Configuración de impuestos | **VERIFICADO EN UI** | Catálogo soporta `IVA19`, `IVA5`, `INC8`, `EXENTO`; `InvoicePreview` solo ofrece `19 %` y `5 %`. |
| 15 | Generación de borrador fiscal | **PASS (con hallazgo UX-03)** | Con `Responsable de IVA = Sí`, genera `Base $ 21010.00 · IVA $ 3850.50 · Total COP $ 24860.50` (`03-borrador-xml-generado.png`). Cuando `IVA = Pendiente`, falla con mensaje técnico opaco `"validation: Revisar emisor y producto"` (`UX-03`). |
| 16 | Agregar múltiples líneas | **PASS** | Botón `+ Agregar producto` sube de 2 a 3 filas dinámicamente. |
| 17 | Eliminar líneas | **PASS** | Botón `Quitar último` reduce de 3 a 2 filas y limpia resultados previos. |
| 18 | Cambiar cantidades | **PASS** | Inputs `type="number"` (`min=1`, `max=10000`) actualizan cantidades sin error. |
| 19 | Cambiar tarifas | **PASS** | Selectores de IVA (`19 %`, `5 %`) funcionan correctamente. |
| 20 | Visualizar XML | **PASS** | Al expandir `"Ver XML sin firma"` se visualiza el XML UBL completo con `CUFE-SHA384` en `<pre>` (`03-borrador-xml-generado.png`). |
| 21 | Intentar guardar información incorrecta | **FALLO DE VALIDACIÓN (UX-04)** | Escribir `0` en `Rango hasta` lo convierte silenciosamente en `null` (`fiscal-screen.tsx:212`) y guarda sin advertir error. |
| 22 | Cambiar de sede | **PASS** | Cambiar de sede borra inmediatamente el estado de `InvoicePreview` (`key={branchId}`) y carga la configuración vacía de la Sede 2 (`prefix=''`). |
| 23 | Recargar la página | **PASS** | Tras `page.reload()` y confirmar sede, el prefijo `POSQ` y la resolución persisten desde PostgreSQL. |
| 24 | Cerrar y volver a iniciar sesión | **PASS** | `POST /api/v1/auth/logout` (HTTP 204) limpia sesión; re-login restaura acceso completo a `/configuracion/facturacion`. |
| 25 | Revisar permisos según el rol (`CAJERO`) | **PASS (UI) / VERIFICADO** | Al navegar como `CAJERO` a `/configuracion/facturacion`, el frontend bloquea la vista con **"No tienes permiso para ver esta pantalla — Pídele al dueño que te dé acceso"** (`06-cajero-acceso-facturacion.png`). En backend, `PUT /v1/fiscal/settings` y `POST /v1/fiscal/preview` exigen `scope.is_admin()` (403), pero `POST /v1/fiscal/test` solo exige `Action::Read` (`F-20`). |

---

## 2. Pruebas visuales en 6 resoluciones

Evaluadas sobre `/configuracion/facturacion` con capturas completas en `06-evidencias/`:

| Resolución | Captura | Desbordamiento horizontal (`scrollWidth > innerWidth`) | Botones recortados | Objetivos táctiles < 36 px (`smallTargets`) | Observaciones visuales |
|---|---|---:|---:|---|---|
| **1920×1080** | `vp-1920x1080-facturacion.png` | No (`1920 / 1920`) | 0 | `+ Agregar producto` (`132×20`), `Quitar último` (`87×20`), `Mi cuenta` (`186×31`) | Layout 2 columnas limpio y legible; doble título apilado (`Configuración` + `Facturación electrónica`). |
| **1366×768** | `vp-1366x768-facturacion.png` | No (`1366 / 1366`) | 0 | Igual (altura `20 px` en botones de líneas) | Buena legibilidad y contraste en tarjetas blancas sobre fondo slate claro. |
| **1280×720** | `vp-1280x720-facturacion.png` | No (`1280 / 1280`) | 0 | Igual | Correcto sin scroll horizontal. |
| **1024×768** | `vp-1024x768-facturacion.png` | No (`1024 / 1024`) | 0 | Igual | Sidebar + contenido se ajustan sin colisión. |
| **768×1024** | `vp-768x1024-facturacion.png` | No (`768 / 768`) | 0 | `+ Agregar producto` (`20 px`), `Quitar último` (`20 px`), cerrar menú `×` (`31×39`) | Transición a diseño de 1 columna correcta. |
| **390×844** (móvil) | `vp-390x844-facturacion.png` | No (`390 / 390`) | 0 | Igual (`20 px` en acciones de borrador) | **Problema visual (`UX-05`):** el botón flotante `"Pregúntele a NEXI"` se superpone sobre los inputs del formulario en la zona inferior derecha. |

---

## 3. Evaluación transversal de UX, accesibilidad, consola y red

- **Prevención de doble clic:** `SettingsForm` (`disabled={saving}`) e `InvoicePreview` (`<fieldset disabled={busy}>` + guard `if (busy) return`) previenen correctamente envíos duplicados.
- **Estados de carga y vacíos:** Spinner `Loader2` con `sr-only` presente en carga; sin embargo, el estado vacío de `RejectedDocuments` dice *"Ninguno. Todo lo que se envió fue aceptado o está en camino"*, lo cual contradice el aviso superior de emisión desactivada (`UX-09`).
- **Navegación por teclado y semántica:** Uso adecuado de `<fieldset>`, `<legend className="sr-only">`, `role="status"`, `role="alert"` y `aria-hidden` en iconos. El botón `Guardar` y los inputs mantienen foco visible (`focus:ring-4`).
- **Errores de consola detectados:**
  - `Next.js 16` emite repetidamente `Error: Route "/configuracion/facturacion": Could not validate that a segment in your UI has instant navigation (Dropped segment)` en todas las rutas bajo `(admin)` (`UX-07`).
  - Dos solicitudes `GET /api/v1/branches` devuelven **HTTP 403** durante `/login` y `/onboarding` antes de que exista un negocio asociado (`UX-08`).
- **Errores JS no capturados (`pageerror`):** `0`.

El catálogo priorizado de los **11 problemas UX/UI** con archivo, línea y solución concreta está en [06-problemas-ux.csv](file:///c:/Users/pedro/Documents/universidad/desarrolloconjunto/nexa/docs/auditoria/fiscal-gemini/06-problemas-ux.csv).
