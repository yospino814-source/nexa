# Correcciones de uso y seguridad de la demo — plan de implementación

> Plan para ejecución posterior, tarea por tarea. No modifica la app ni la base de datos.

**Objetivo:** resolver los hallazgos reproducidos, aclarar la identificación fiscal del comprador, proteger los datos de ventas en espera y ofrecer un cambio deliberado de tipo de negocio en la versión real.

**Arquitectura:** conservar el selector rápido exclusivamente en la demo. En modo real, usar el tipo elegido en el alta y mover los cambios posteriores a Configuración, con confirmación visible y autorización del dueño también en el servidor. Corregir aparte los datos iniciales del demo, el cajón móvil y la persistencia de borradores.

**Tecnologías:** Next.js 16, React 19, TypeScript, CSS y API mock existente.

**Evidencia:** [recorrido del 6 de diciembre](../../auditoria/demo-2026-12-06.md).

## Restricciones

- Conservar el modo demo y los permisos actuales. No aplicar migraciones ni ejecutar SQL remoto.
- No leer ni copiar archivos `.env`, instalar dependencias, modificar contratos de API ni tocar producción.
- Hacer cambios puntuales en la rama de trabajo; preservar los cambios ajenos sin confirmar.
- Verificar a 360, 768 y 1280 px mediante DOM y navegación por teclado, sin capturas automáticas.
- El tipo se guarda hoy por sucursal en `branch_settings.data`. La regla histórica M24 decía que se elegía solo en el alta; esta decisión del usuario la reemplaza para cambios posteriores. No convertir ni borrar ventas, productos o cuentas existentes al cambiarlo.

## Tareas ordenadas

### 0. Identificación del comprador y tipo de documento — FIS-01

**Archivos:** `frontend/components/pos/customer-dialog.tsx`, `frontend/components/pos/checkout-dialog.tsx`, `frontend/components/clientes/customer-form-dialog.tsx`, `backend/src/sales.rs`, `backend/src/fiscal/` y pruebas del flujo fiscal.

- Mantener la asignación rápida de cliente o alias como función comercial. Al solicitar un documento a nombre del comprador, elegir y mostrar explícitamente si se emitirá factura electrónica de venta o documento equivalente electrónico POS. El botón actual promete factura electrónica, mientras el backend solo prepara `POS`.
- Antes de ofrecer factura electrónica de venta, implementar y verificar ese tipo de documento de extremo a extremo. Hasta entonces, no presentar la asignación de cliente como una solicitud de factura electrónica atendida.
- En el paso fiscal, mostrar «Nombre completo» para persona natural o «Razón social» para persona jurídica. Pedir tipo y número de identificación; usar NIT cuando corresponda. No pedir ambos nombres. Permitir consumidor final cuando el comprador no pide el documento a su nombre.
- Ofrecer entrega por correo o representación gráfica impresa. Exigir correo solo cuando el comprador elige entrega digital. No condicionar la expedición a teléfono, RUT, dirección de facturación, CIIU o responsabilidades fiscales de la ficha comercial. Mantener esos datos separados para otras funciones legítimas y opcionales; revisar aparte si la dirección del lugar de entrega aplica a operaciones fuera del establecimiento según el artículo 1.5.1.2.2.1.
- Verificar en UI y servidor los casos persona natural con cédula, persona natural con NIT, persona jurídica con NIT, consumidor final y comprador sin correo que elige impresión. Comprobar que el tipo de documento enviado y el comunicado al comprador coinciden.
- Fuente normativa: [Resolución DIAN 000227 de 2025, artículos 1.5.1.12.3 y 1.5.1.2.2.1](https://normograma.dian.gov.co/dian/compilacion/docs/resolucion_dian_0227_2025.htm).

### 1. Cambio deliberado de tipo en modo real

**Archivos:** `frontend/components/configuracion/settings-screen.tsx`, `frontend/components/auth/onboarding-screen.tsx`, `backend/src/settings.rs` y pruebas de permisos/configuración existentes. Conservar `DemoBusinessPick` en `frontend/components/nexa/design-shell.tsx` bajo `USE_MOCKS`.

- Fijar el alcance antes de implementar: hoy el ajuste es **por sucursal**. Si el producto debe tener un único tipo para todo el negocio, diseñar ese cambio de modelo por separado; no simularlo actualizando sucursales una por una sin una operación segura.
- Mostrar el tipo actual en Configuración y ofrecer «Cambiar tipo de negocio» solo al dueño. Presentar el tipo nuevo y una vista previa de navegación, funciones recomendadas y funciones que seguirán activas. Dejar explícito que productos, ventas, cuentas y facturas no se borran.
- Pedir una confirmación específica del cambio con tipo anterior, tipo nuevo y sucursal afectada. Cancelar no escribe nada. No cambiar interruptores operativos de forma silenciosa: el dueño revisa y acepta sus ajustes por separado.
- En `PUT /v1/settings`, si `features.business_type` difiere del valor guardado, exigir rol `DUENO` además de `settings:write`. Mantener el permiso existente para otros ajustes que el rol pueda editar. Registrar anterior y nuevo tipo en la auditoría existente. Un cliente que llame directo a la API debe recibir 403 si no es dueño.
- Probar con dueño y otro rol autorizado para `settings:write`: cambio de tipo permitido solo al dueño; cambios ordinarios siguen funcionando; cancelación no muta; al recargar se ve el tipo persistido y el menú correspondiente. La demo conserva el selector rápido y el alta sigue ofreciendo una sola elección inicial.

### 2. Primera venta de Tienda — UX-01

**Archivos:** `frontend/lib/api/mock-platform.ts`, prueba de comportamiento del mock y, si hace falta, `frontend/components/pos/pos-screen.tsx`.

- Crear una prueba que inicie la demo sin selección previa y compruebe `business_type=TIENDA`, `uses_tables=false` y venta directa visible.
- Alinear los ajustes iniciales de Sede Centro con el selector existente; conservar mesas activas al elegir Restaurante.
- En navegador nuevo, abrir `/panel` y `/pos` antes y después de cambiar de Tienda a Restaurante y volver. La venta directa debe estar disponible al inicio; el salón debe aparecer solo en el negocio que usa mesas.

### 3. Cajón móvil accesible — ACC-01

**Archivos:** `frontend/components/nexa/design-shell.tsx`, `frontend/app/design-shell.css`.

- Hacer que el cajón cerrado quede fuera del foco y del árbol de accesibilidad, y que el botón «Abrir menú» comunique el estado con `aria-expanded` y `aria-controls`.
- Al abrir, llevar el foco al menú; al cerrar con botón, Escape, enlace o fondo, devolverlo al botón de apertura. Evitar cambios en la navegación de escritorio.
- Probar tabulación y Escape en panel, POS y cuentas a 360 y 768 px; a 1280 px la navegación lateral debe seguir disponible.

### 4. Privacidad de ventas en espera — SEC-01

**Archivos:** `frontend/components/pos/held-sales.tsx`, `frontend/lib/stores/cart.ts`, `frontend/lib/stores/session.ts`; backend solo si se decide recuperar borradores entre cajeros.

- Definir la regla de producto: borrador privado del cajero o recuperable por otros cajeros de la misma sucursal. Registrar esa decisión antes de elegir almacenamiento.
- Reproducir en entorno local con dos usuarios de la misma sucursal: pausar una venta con nombre, teléfono y dirección; cerrar sesión; entrar con el otro usuario.
- Para borradores privados, separar por usuario/negocio/sucursal, limpiar al cerrar sesión y establecer expiración. Para borradores compartidos, diseñar una API autorizada y auditada; no usar `localStorage` como fuente compartida.
- Repetir la prueba con cambio de usuario, sucursal y negocio; comprobar que nadie ve datos ajenos y que el dueño del borrador no pierde trabajo de forma sorpresiva.

### 5. Datos representativos del demo — UX-02

**Archivos:** `frontend/lib/api/mock.ts` y funciones mock de catálogo; no cambiar el catálogo real.

- Definir muestras y categorías iniciales para Tienda, Licorería, Mercado y Restaurante con precios coherentes en COP. Mantener una forma de encontrar el catálogo completo si se necesita para probar funciones.
- Al elegir cada tipo, comprobar que el POS presenta primero productos representativos y que buscar, agregar y cobrar sigue funcionando.
- Revisar que el cambio de tipo no altere permisos, impuestos o stock de un negocio real.

### 6. Retirar promociones sin perder historial — UX-03

**Archivos:** `frontend/components/marketing/promotions-screen.tsx`, `frontend/lib/api/index.ts`, `frontend/lib/api/types.ts`, `backend/src/promotions.rs`, ruta backend de promociones y migración nueva si se agrega estado o fecha de archivo.

- Añadir «Eliminar» para borradores sin usos, con confirmación y permiso comprobado por el servidor. Si hubo canjes, rechazar el borrado aunque la interfaz esté desactualizada.
- Añadir «Archivar» para promociones usadas o publicadas: detener su aplicación, conservar los canjes y ocultarlas de la vista normal. Ofrecer filtro «Archivadas» para consulta.
- Mantener el historial fiscal y de ventas; registrar quién retiró la promoción y cuándo. Probar que una venta antigua sigue mostrando su descuento y que una promoción archivada no vuelve a aplicarse.
- Probar roles con y sin autorización, doble solicitud, promoción activa, borrador usado y borrador sin usos. Conservar la rama mock para la demo.

## Comprobación final

- Repetir el flujo de venta ficticia completo, de agregar producto a comprobante, en Tienda y Mercado; probar apertura de cuenta en Restaurante y catálogo de Licorería.
- Probar que el selector lateral de negocios existe en demo y no en modo real, y que el cambio real solo aparece en Configuración para el dueño con confirmación antes de guardar.
- Ejecutar `npx tsc --noEmit`, `npx eslint .` y `npx next build` desde `frontend` si el entorno puede obtener sus recursos de compilación.
- Validar seguridad de API y RLS por rol en un entorno local con Auth y base de pruebas antes de declarar resuelta la seguridad del sistema completo. La demo por sí sola no permite esa conclusión.
