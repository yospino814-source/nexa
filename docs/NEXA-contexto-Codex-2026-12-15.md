# NEXA · Contexto para corregir código en Codex Cloud

Guía del 15 de diciembre de 2026. Esta recopilación contiene las ocho notas de producto y arquitectura de docs/obsidian. Conservan sus fechas originales y los enlaces internos de Obsidian. Las rutas de cada nota se interpretan desde su carpeta original.

## Alcance del trabajo

Trabaja solo en el repositorio NEXA y en la rama elegida por Pedro. Limita los cambios al fallo solicitado y sus pruebas. No accedas al VPS, n8n, Evolution API ni a bases reales. No despliegues, publiques flujos ni uses secretos. No necesitas SSH.

1. Comprueba la rama, el commit y los archivos disponibles. Lee AGENTS.md en la raíz y en el directorio afectado si existen, CLAUDE.md y los índices de antigravity.
2. Reproduce el fallo con una prueba que falle por el motivo esperado. Usa datos sintéticos y servicios simulados. Si no se puede reproducir, documenta el bloqueo.
3. Corrige la causa con cambios pequeños. Conserva permisos, aislamiento por negocio y sede, contratos de API y modo demo.
4. Ejecuta la prueba y las regresiones relevantes. Resume archivos, resultados y pruebas pendientes. No presentes como verificado algo que solo se simuló.

## Mapa del repositorio y cambios posteriores a las notas

- frontend/ contiene Next.js, React y TypeScript. Revisa frontend/lib/api/ y frontend/AGENTS.md. Para el chat consulta frontend/components/nexi/nexi-web-screen.tsx.
- backend/ contiene Rust, Axum y PostgreSQL. Existe autenticación propia en backend/src/authn.rs y migraciones en backend/supabase/migrations/. El nombre de la carpeta no demuestra qué servicio está desplegado.
- Diferencia el asistente integrado en backend/src/assistant/ del servicio independiente en nexi/. El adaptador remote.rs conecta ambos. soporte/ es otro servicio Rust.
- despliegue/n8n/ contiene material de integración y pruebas. Las funciones publicadas pueden diferir de lo guardado en Git. Usa solo los archivos y simulaciones locales.
- Para reglas de negocio consulta docs/roles-y-permisos.md, backend/README.md y las pruebas. Para antecedentes técnicos consulta backend/docs/notas_proyecto/Index.md.
- El entorno local incorporó pruebas con PostgreSQL desechable mediante backend/scripts/test-local.mjs y NEXA_TEST_DATABASE_URL. Verifica su presencia en la rama antes de utilizarlas. No reinicies bases de desarrollo.
- El historial del asistente integrado puede invertir pregunta y respuesta cuando ambas tienen la misma fecha. Si se solicita corregirlo, revisa backend/src/assistant/conversation.rs y las pruebas de orden y paginación. La revisión de este contexto no autoriza por sí sola ninguna modificación.

## Cómo interpretar el material histórico

Las notas originales son del 7 de diciembre. No des por vigentes los pendientes de autenticación, los resultados de pruebas, los identificadores de versión ni el estado del despliegue. Las propuestas de producto no equivalen a requisitos de implementación. Si falta un archivo en Cloud, indica la diferencia y no supongas que el repositorio incluye los cambios locales.

---

**Fuente original** · docs/obsidian/Inicio.md

# NEXA: contexto de trabajo

Actualizado: 2026-12-07. Comprobar el estado del código y de las pruebas antes de tomar decisiones.

## Proyecto

- `backend/`: API Rust y migraciones PostgreSQL en `supabase/migrations/`.
- `frontend/`: aplicación Next.js; las llamadas de datos pasan por `lib/api/`.
- `despliegue/`: configuración de despliegue existente.
- Las reglas de permisos, sucursales y negocios deben verificarse con pruebas de aislamiento.

## Decisiones y pendientes

- Se quiere usar PostgreSQL en el VPS y dejar de depender de Supabase para las cuentas. La autenticación propia aún no está implementada ni verificada.
- No hay datos de clientes reales que migrar. La base nueva debe conservar y probar las reglas de acceso existentes.
- La última versión publicada como punto de partida es `b8ac83e`; verificar Git antes de trabajar.
- La prueba del backend en el VPS quedó detenida porque PostgreSQL no podía leer el directorio temporal de migraciones. Falta ejecutarla y revisar el resultado.
- Hay cambios locales no confirmados en las pruebas del backend y una eliminación local de la plantilla CSV; revisarlos antes de sustituirlos.

## Consultas de código

Desde la carpeta `nexa`, usar `codegraph.cmd query NOMBRE` para buscar símbolos, `codegraph.cmd callers NOMBRE` para localizar llamadas y `codegraph.cmd sync` para actualizar el índice después de cambios. El índice `.codegraph/` es local y se regenera con `codegraph.cmd init --yes .`.

La instrucción en `AGENTS.md` pide sincronizar antes de consultar el índice y después de modificar código. El servidor MCP de Codegraph también puede vigilar archivos mientras está ejecutándose, pero su conexión a Codex aún no está configurada.

Para usar estas notas en Obsidian, abrir `nexa/docs/obsidian` como bóveda existente. No guardar contraseñas ni tokens en las notas.

## Mapa de esta bóveda

Abrí la vista **Grafo** de Obsidian: los enlaces internos conectan las notas. Este índice conserva el contexto técnico anterior y añade el mapa de producto.

- [[Qué es NEXA]] — propósito, alcance y lenguaje común.
- [[Tipos de negocio]] — cómo se usaría NEXA según el negocio.
- [[Barbería y belleza]] — servicios, disponibilidad por WhatsApp y portafolio por profesional.
- [[Servicios y estado]] — catálogo de capacidades con su estado comprobable.
- [[Nexi]] — identidad, funciones actuales y diseño de la asistente.
- [[Brechas y decisiones]] — mejoras priorizadas y preguntas para Pedro.
- [[Fuentes y actualización]] — procedencia y reglas para mantener el contexto confiable.

**Regla de lectura:** una propuesta en estas notas no equivale a una función lista para vender. Verificá código, pruebas, configuración y operación real antes de afirmarlo.

---

**Fuente original** · docs/obsidian/Qué es NEXA.md

# Qué es NEXA

Actualizado: 2026-12-07 · Estado: definición de producto en evolución.

**NEXA POS** es una plataforma colombiana para vender y administrar negocios con una o varias sedes. Su núcleo actual une punto de venta, caja, productos, inventario, compras, clientes y reportes. La meta inmediata documentada es que tiendas de barrio y licorerías puedan usarla todos los días. Se añadió a la visión el perfil de barberías y salones de belleza, basado en servicios, profesionales, disponibilidad y portafolio; requiere desarrollo. La expansión gastronómica y digital también requiere entregas adicionales.

## Problema que resuelve

El dueño necesita saber qué vendió, qué tiene, qué debe comprar, cuánto dinero entró y quién hizo cada operación. El personal necesita cobrar rápido con permisos acordes a su trabajo. NEXA debe mantener una sola historia coherente de venta, pago, stock y caja por negocio y sede.

## Conceptos

| Término | Significado en estas notas |
|---|---|
| Negocio | Comercio que administra sus datos y usuarios; en el código, `tenant`. |
| Sede | Local físico u operación diferenciada dentro del negocio; en el código, `branch`. |
| Canal | Lugar donde nace el pedido o venta: mostrador, WhatsApp o, a futuro, web. |
| Módulo | Capacidad que el negocio puede usar según disponibilidad, configuración y permisos. |
| Tipo de negocio | Perfil inicial de lenguaje, accesos y sugerencias; no restringe por sí mismo cómo puede vender el comercio. |
| Capacidad | Forma de operar que se configura cuando existe: mesas, fiado, venta por peso, cocina o domicilios, entre otras. |
| Sección del surtido | Grupo de productos que vende un comercio, como abarrotes, fruver o carnicería; varios grupos pueden convivir en una sede. |
| Profesional | Persona que presta servicios en una sede, como barbero o estilista; puede tener agenda y trabajos publicados. |
| Servicio | Valor ofrecido al comercio, que puede combinar varios módulos y trabajo humano. |
| Nexi | Identidad de la asistente de NEXA; hoy aparece en varias experiencias con alcances distintos. |

Una sucursal no es otro negocio. Compartir usuario entre negocios tampoco autoriza compartir sus datos. La operación vigente depende de internet; el POS sin conexión sigue en la hoja de ruta.

**Modelo acordado:** NEXA parte de un núcleo común y se adapta por surtido y capacidades. “Tienda”, “minimercado”, “fruver”, “carnicería”, “licorería” y “bar” son descripciones iniciales, no compartimentos cerrados. Un minimercado puede vender abarrotes, frutas y carnes en la misma caja; una licorería puede activar mesas y operar como bar. El tipo de negocio no debe bloquear una capacidad compatible. Activar una opción depende de que la función exista y esté verificada.

## Cómo leer el producto

[[Tipos de negocio]] describe flujos concretos. [[Servicios y estado]] distingue lo construido de lo propuesto. [[Nexi]] define cómo acompaña a cada usuario. [[Brechas y decisiones]] recoge lo que falta decidir o mejorar.

## Fuentes principales

Ver [[Fuentes y actualización]]. Resumen del repositorio: `../../README.md` y `../../CLAUDE.md`. Visión posterior: `../nexa-redisenio/PRODUCTO.md`. La visión posterior expresa alcance deseado, no certificación de funcionamiento.

---

**Fuente original** · docs/obsidian/Tipos de negocio.md

# Tipos de negocio

Actualizado: 2026-12-07 · Modelo acordado: **perfil inicial + capacidades configurables**.

El nombre del negocio orienta el inicio y el vocabulario. No determina todo lo que puede hacer. Una misma sede puede combinar abarrotes, fruver y carnicería; también mostrador, productos por peso, mesas y domicilios si esas capacidades están implementadas y habilitadas. Otra sede del mismo negocio puede operar distinto. Ver [[Qué es NEXA]] y [[Servicios y estado]].

## Núcleo común

Todos necesitan, según permisos, ventas o servicios, pagos, caja, clientes, personal y reportes. Los comercios que venden bienes agregan catálogo físico, inventario y compras; los que prestan servicios agregan agenda, duración y disponibilidad. Un mismo negocio puede hacer ambas cosas. Las diferencias principales son **qué ofrece, cómo se atiende y cómo se entrega**.

| Dimensión | Opciones que debemos modelar | Ejemplo |
|---|---|---|
| Surtido o secciones | Abarrotes, frutas y verduras, carnes, bebidas u otras categorías en un mismo catálogo. | Un minimercado vende arroz, tomates y carne en la misma caja. |
| Oferta de servicios | Servicio, duración y profesional que puede prestarlo. | Un salón ofrece corte y color con profesionales distintos. |
| Forma de venta del producto | Unidad, peso, presentación, receta o combinación. | La tienda vende arroz empacado y queso por gramos. |
| Atención | Mostrador, mesa, cuenta abierta o pedido a distancia. | La licorería vende botellas en caja y sirve bebidas en mesas. |
| Preparación | Producto listo o preparación con insumos y cocina/barra. | El bar prepara cocteles; una tienda puede preparar café. |
| Entrega | Inmediata, recogida o domicilio. | El restaurante atiende mesas y también envía pedidos. |
| Relación comercial | Pago inmediato, fiado autorizado, promociones. | La tienda activa fiado; el bar puede dejarlo apagado. |
| Organización | Una o varias sedes, bodegas, cajas y roles. | Dos locales comparten el negocio, pero cada uno controla su caja. |
| Agenda y presencia pública | Horarios de profesionales y trabajos publicados. | Nexi informa por WhatsApp cuándo hay barberos disponibles; la página muestra sus cortes. |

Las secciones del surtido se expresan en el catálogo; la unidad de venta y reglas de inventario corresponden a cada producto. Las formas de atención y organización se configuran por sede cuando corresponda. Esto es un modelo de **producto**, no una afirmación de que todos los interruptores existan hoy en la interfaz. El código actual ya guarda un `business_type` y opciones como `uses_tables`, `uses_credit`, `uses_warehouses` y `uses_alcohol` por sede; la venta por peso de extremo a extremo y otras capacidades necesitan validación o desarrollo.

## Perfiles iniciales, combinables

| Perfil elegido al empezar | Sugerencia inicial | Combinaciones válidas |
|---|---|---|
| Comercio de productos | Mostrador, catálogo y reposición. Puede comenzar como tienda, minimercado, fruver o carnicería. | En el mismo local puede tener abarrotes, fruver y carnicería; vender por unidad y peso; activar fiado, domicilios o mesas si corresponde. |
| Licorería/bar | Bebidas, mostrador, pedidos y control de existencias. | Con mesas activas atiende salón; sin mesas funciona como licorería de mostrador. Puede activar preparación de bebidas o cocina si corresponde. |
| Restaurante/comidas rápidas/cafetería | Preparación y pedidos; mesas según operación real. | Puede trabajar solo por mostrador, solo con mesas o con ambos. |
| Barbería/salón de belleza | Servicios, profesionales y atención por cita o llegada. | Nexi informa disponibilidad por WhatsApp; la página muestra trabajos por profesional. Puede vender productos además de servicios. Ver [[Barbería y belleza]]. |
| Otro | Núcleo común y preguntas de configuración. | Se compone con las capacidades que necesite, sin forzarlo a una categoría. |

**Ejemplo decisivo:** dos locales venden cerveza. A atiende solo en mostrador; B también sirve en mesas. El catálogo puede parecerse, pero B necesita cuentas por mesa y quizá comandas. Cambiar la opción de mesas modifica el flujo de atención; no convierte al negocio en otro tipo ni altera ventas históricas.

**Otro ejemplo:** un minimercado registra arroz por paquete, tomate por kilogramo y carne por kilogramo en una sola venta y una sola caja. Fruver y carnicería son secciones de su surtido. También podrían existir como comercios independientes con el mismo núcleo y solo las secciones que usan.

## Configuración guiada por Nexi

Nexi debería preguntar por operaciones concretas, no asumirlas por la etiqueta del negocio: “¿Qué productos o servicios ofrecés?”, “¿Cuáles productos vendés por peso?”, “¿Atendés mesas?”, “¿Trabajás con citas y profesionales?”, “¿Hacés domicilios?”, “¿Fiás?”, “¿Tenés más sedes?”. Con las respuestas, explica opciones disponibles y deja al dueño confirmar. Una función no implementada no debe aparecer como activable. Ver [[Nexi]] y [[Brechas y decisiones]].

## Preguntas aún abiertas

- ¿La opción de mesas se define por sede, y qué pasa con cuentas abiertas al apagarla?
- ¿La venta por peso se configura por producto, con equipos opcionales como báscula, o requiere además un ajuste general de la sede?
- ¿Qué combinaciones requieren cocina/comandas y cuáles solo una cuenta abierta?

Fuentes del estado actual: `../../backend/src/settings.rs`, `../../backend/src/accounts.rs`, `../../frontend/lib/business-xp.ts`, `../../frontend/components/configuracion/settings-screen.tsx`. El diseño posterior está en `../nexa-redisenio/PRODUCTO.md`.

---

**Fuente original** · docs/obsidian/Barbería y belleza.md

# Barbería y belleza

Actualizado: 2026-12-07 · Alcance solicitado por Pedro · Estado: **propuesta de producto**, sin flujo de agenda/portafolio localizado en el código actual.

Barberías y salones de belleza comparten un perfil de **servicios con profesionales**. Cada negocio decide qué servicios ofrece y qué profesional puede realizarlos. Una barbería puede incluir tratamientos de salón; un salón puede ofrecer cortes de barbería. La etiqueta inicial no restringe el catálogo.

## Recorrido del cliente

1. El cliente escribe al WhatsApp del negocio y pide un servicio: corte, manicure, peinado, color u otro.
2. Nexi identifica qué barberos, manicuristas o estilistas ofrecen **ese servicio** y consulta sus horarios, ausencias y citas ocupadas. Muestra días y horas libres que alcancen para la duración del servicio.
3. El cliente elige profesional y horario entre las opciones disponibles; Nexi registra y confirma la cita por WhatsApp. NEXA comprueba de nuevo la disponibilidad al confirmar, bloquea el espacio para evitar reservas duplicadas y añade la cita al calendario individual de esa profesional.
4. La página pública del negocio muestra servicios y una galería de trabajos **asociada a cada barbero o profesional**, para que el cliente vea quién hizo cada corte o trabajo.
5. El profesional atiende; el negocio registra el servicio realizado y, si corresponde, cobra productos adicionales.

**Decisión de producto:** Nexi informa disponibilidad **y reserva la cita** en la conversación de WhatsApp. La cita aparece en el calendario de la profesional que presta el servicio. Se usará **n8n para automatizar los envíos relacionados con la cita**; Pedro debe precisar a qué se refiere con “las partes”, los destinatarios y el contenido. La implementación sigue pendiente; el bot actual no maneja agenda.

## Datos mínimos del dominio

| Concepto | Qué representa |
|---|---|
| Servicio | Corte, color, arreglo de barba, manicure u otro trabajo; con duración y precio definidos por el negocio. |
| Profesional | Barbero, manicurista, estilista u otra persona; se vincula explícitamente con cada servicio que ofrece. |
| Servicio ofrecido por profesional | Relación que permite saber quién puede realizar un servicio y, si hace falta, su duración o precio particular. |
| Disponibilidad | Horarios de trabajo, ausencias, bloqueos y citas ya ocupadas de cada profesional. |
| Cita | Cliente, servicio, profesional, sede, inicio, duración y estado de la reserva. |
| Calendario individual | Vista de la agenda y las citas confirmadas de una profesional. |
| Envío automatizado | Evento de cita que n8n procesa para enviar la información acordada; destinatarios y mensajes por definir. |
| Trabajo publicado | Fotos o videos del resultado, descripción y profesional que lo realizó; publicación autorizada por el negocio y la persona retratada cuando corresponda. |

Una sede puede tener varios profesionales y cada profesional puede ofrecer servicios distintos. La disponibilidad se calcula para el servicio solicitado: “la estilista está libre” no basta si no ofrece ese trabajo o si el tiempo disponible no alcanza. La página y WhatsApp deben consultar la misma agenda para no ofrecer horarios contradictorios. Dos clientes que eligen el mismo horario al tiempo no pueden recibir ambos una confirmación.

La **cita confirmada en NEXA** debe ser la referencia para disponibilidad y calendario. n8n ejecuta los envíos después de la confirmación; si un envío falla, la cita no desaparece ni se crea otra al reintentar. El calendario externo concreto, si lo habrá, queda por definir.

## Qué aprovecha y qué falta

Se pueden reutilizar el negocio/sede, usuarios, clientes, caja/POS y la conexión de WhatsApp existentes **solo después de revisar sus contratos**. El bot actual de WhatsApp arma pedidos de productos; no hay evidencia de que gestione agendas. La página pública por comercio y el portafolio por profesional también son nuevos. Ver [[Servicios y estado]] y [[Nexi]].

## Decisiones pendientes

- ¿Nexi también cambia y cancela citas por WhatsApp? ¿Hasta cuándo se permite hacerlo?
- ¿Qué significa “envío automatizado de las partes”: aviso a cliente y profesional, recordatorios, o un reporte distinto? ¿Por qué canal y en qué momento?
- ¿El calendario de cada profesional estará solo en NEXA o también se sincronizará con Google Calendar u otro servicio?
- ¿El cliente puede pedir “cualquiera disponible” además de escoger una profesional concreta?
- ¿La página muestra precios y permite reservar, o funciona solo como portafolio?
- ¿Quién aprueba la publicación de cada foto y cómo se retira si el cliente lo solicita?
- ¿Hay anticipos, señas o cobro únicamente al terminar?

Este perfil se integra al modelo de [[Tipos de negocio]] y a las decisiones de [[Brechas y decisiones]].

---

**Fuente original** · docs/obsidian/Servicios y estado.md

# Servicios y estado

Actualizado: 2026-12-07 · Inventario de producto, **no** lista comercial definitiva.

Estados: **código presente** = se localizaron rutas/componentes o documentación técnica; requiere prueba operativa. **Parcial** = solo una parte del flujo está construida. **Propuesta** = visión o tarea, sin promesa de disponibilidad. **Condicionado** = exige proveedor, configuración o validación externa.

| Servicio al negocio | Estado | Evidencia o límite |
|---|---|---|
| Venta en mostrador, caja, comprobantes y devoluciones | Código presente | Fases iniciales y pantallas POS/caja; verificar por rol y escenario real. |
| Catálogo, inventario, compras, proveedores y gastos | Código presente | Backend/frontend existentes; validar recepción, costos, lotes y cada variante antes de ofertarla. |
| Clientes, fiado, cartera y abonos | Código presente | Módulos y pantallas existentes; el recordatorio automatizado con pago es tarea pendiente. |
| Reportes de ventas y panel | Código presente | Consultas y pantallas; límites por permisos y sede. |
| Usuarios, roles, permisos y auditoría | Código presente | Reglas actuales y matriz de cambios propuestos; probar los roles concretos. |
| Pedidos por WhatsApp con Nexi | Parcial/condicionado | Webhook, motor, bandeja y configuración en código; exige Meta y puesta en marcha. Link de pago y despacho completo siguen pendientes. |
| Disponibilidad, reservas y calendario de barbería/belleza | Propuesta | Decidido: Nexi informa horarios según servicio y profesional, confirma la cita y la añade al calendario individual. Falta agenda y flujo de reserva; el bot actual atiende pedidos de productos. Ver [[Barbería y belleza]]. |
| Envíos automatizados de citas con n8n | Propuesta | n8n procesará los envíos posteriores a la confirmación; aún falta definir “las partes”, destinatarios, canal y momento. Ver [[Barbería y belleza]]. |
| Página y portafolio por profesional | Propuesta | Falta página pública con servicios y trabajos asociados a cada barbero/estilista. Ver [[Barbería y belleza]]. |
| Nexi, chat de consulta del negocio | Código presente/condicionado | `POST /v1/assistant/chat`, interfaz y mock demo; sin llave de proveedor responde 503. Solo lectura. |
| Lectura de facturas de proveedor | Código presente/condicionado | Rutas de documentos y extracción; probar carga, revisión humana, duplicados, costos y proveedor real. |
| Facturación electrónica | Condicionado | Código fiscal presente; no ofrecer como servicio activo hasta pruebas de sandbox y validación correspondiente. |
| Mesas y cuentas abiertas | Parcial | Hay modelo y flujos; división individual, comandas y cocina completa no están certificados. |
| Pagos mixtos y enlaces verificados | Parcial/propuesta | Separar registro del medio de pago de confirmación del procesador; Wompi/Bold son decisiones abiertas. |
| Domicilios y liquidación de repartidores | Parcial/propuesta | Bandeja de pedidos y domicilios desde POS no equivalen a rutas y liquidación. |
| Tienda web por comercio, fidelización, suscripción, POS offline | Propuesta | Alcance descrito en producto/hoja de ruta; no anunciar disponible. |
| Instalación, capacitación y soporte humano | Propuesta comercial | Costos y niveles en borrador; requieren decisión operativa. |

Los precios y nombres de planes de `../planes-y-costos.md` son borrador. Esa propuesta difiere de cifras previas de la hoja de ruta; **no hay tarifa única aprobada en esta bóveda**. Revisar [[Brechas y decisiones]] antes de publicar una oferta.

## Relación con otras notas

Los usos por segmento están en [[Tipos de negocio]]. El alcance propio de la asistente está en [[Nexi]]. Las fuentes para validar cada afirmación están en [[Fuentes y actualización]].

---

**Fuente original** · docs/obsidian/Nexi.md

# Nexi

Actualizado: 2026-12-07 · Definición de producto para trabajar con Pedro.

**Nexi es la asistente de NEXA.** Su misión propuesta es ayudar a operar y entender el negocio con explicaciones breves, datos autorizados y siguientes pasos claros. Mantiene la mascota original de `frontend/components/nexa/nexi.tsx`; el nombre comercial es Nexi, sin “2.0”. Su tono sigue el español colombiano con voseo usado en NEXA.

## Tres experiencias que hoy comparten el nombre

| Experiencia | Qué hace el código | Límite actual |
|---|---|---|
| Mascota y avisos | Componente `Nexi`, avisos `NexiStrip` y botón flotante. | Un aviso fijo no demuestra inteligencia ni personalización. |
| Chat en la aplicación | Consulta resumen, ventas por producto y medios de pago mediante `/v1/assistant/chat`; puede sugerir un enlace a una pantalla. Demo con respuestas de datos simulados. | Solo lectura; depende de proveedor configurado; rutas sugeridas pasan por la protección normal. |
| Bot de WhatsApp | Motor de conversación para armar pedidos y bandeja para atenderlos. | Requiere Meta y configuración por sede; no es el mismo servicio que el chat analítico. |

La extracción de facturas de compra existe como flujo separado. Podrá presentarse con Nexi si conserva revisión humana; no se debe confundir con una recomendación financiera ya disponible.

## Contrato de comportamiento propuesto

1. **Entender la intención.** Distinguir ayuda para usar NEXA, pregunta sobre datos, pedido de cliente por WhatsApp y propuesta de mejora. Si la intención es ambigua, pedir el dato mínimo.
2. **Consultar con permiso y alcance.** Toda cifra proviene de consultas autorizadas para negocio, sede, rol y período. Mostrar período y sede. Si no hay dato o permiso, decirlo; nunca inventar una cifra.
3. **Explicar con evidencia.** Una recomendación diría qué observó, por qué importa, impacto estimado, incertidumbre y siguiente paso. Separar hechos de estimaciones.
4. **Proponer, no ejecutar sola.** Cambios de precio, promoción, compras, stock, cobros o acciones fiscales requieren revisión y confirmación humana con reglas deterministas del backend y auditoría.
5. **Respetar el canal.** En WhatsApp se atiende al comprador sin revelar costos, cartera de terceros ni datos internos. En la app cada rol ve solo lo que puede consultar.
6. **Derivar a humano.** Cuando no puede resolver un caso, ofrecer la pantalla correcta o soporte; en pedidos WhatsApp conservar el traspaso a una persona.

## Recorridos deseados

**Dueño al iniciar el día:** “¿Cómo cerramos ayer?” → Nexi consulta el período y sede → responde ventas y alertas verificadas → ofrece abrir el reporte. Si faltan datos, lo dice.

**Cajero en plena venta:** “¿Cómo hago una devolución?” → guía corta a la pantalla y explica el permiso requerido; no muestra margen ni costos.

**Dueño ante un producto lento:** Nexi reúne rotación, stock, costo vigente y margen mínimo → presenta una propuesta con vigencia y condiciones → el dueño aprueba o descarta → NEXA valida y audita al ejecutar. **Este recorrido es propuesta, no función terminada.**

**Cliente por WhatsApp:** pide productos → Nexi valida catálogo y disponibilidad de la sede → confirma datos del pedido → el equipo atiende la bandeja. Pago verificado y despacho completo dependen de entregas posteriores.

**Cliente de barbería o salón por WhatsApp (propuesta):** pide un servicio → Nexi busca las profesionales que lo ofrecen y los espacios que cubren su duración → muestra días y horas libres → el cliente elige → Nexi confirma la cita tras volver a verificar el horario, la bloquea y la añade al calendario de esa profesional. n8n procesa los envíos acordados después de la confirmación. La página muestra trabajos asociados a cada profesional. Ver [[Barbería y belleza]].

## Secuencia para desarrollarla bien

| Entrega | Resultado comprobable | Dependencia |
|---|---|---|
| 1. Base confiable | Matriz de preguntas por rol, fuentes, permisos, sede, período, vacíos y errores; pruebas del chat real y demo. | Estado actual del chat y consultas. |
| 2. Guía contextual | Ayuda paso a paso y navegación a funciones existentes, con rutas y permisos verificados. | Catálogo real de pantallas. |
| 3. Configuración guiada | El perfil de negocio sugiere un inicio; Nexi pregunta por secciones del surtido y cuáles productos se venden por peso, además de mesas, preparación, domicilios y fiado. Ofrece solo capacidades implementadas. | Reglas de módulos y dependencias decididas. |
| 4. Recomendaciones | Motor determinista de margen y señales; Nexi explica propuestas persistidas para aprobación del dueño. | Costos, comisiones, vigencias y permisos confiables. |
| 5. Documentos y canales | Facturas de proveedor en borrador revisable y experiencia coherente con el bot WhatsApp. | Validación de extracción y flujos de pago/despacho. |

## Criterios de calidad de cada entrega

- Misma pregunta con otro rol o sede no filtra datos de costos, clientes ni otros negocios.
- Sin permiso, conexión o proveedor: respuesta útil y honesta, sin cifra inventada.
- Reintentos de una propuesta aprobada no duplican venta, cobro, stock ni promoción.
- Toda propuesta muestra origen, fecha, alcance, estado y persona que la aprobó o descartó.
- La mascota original y el estilo del producto se mantienen en app, onboarding y recomendaciones.

## Decisiones por cerrar con Pedro

La prioridad entre ayuda operativa, analítica diaria y recomendaciones; a quién servirá primero (dueño o todos los roles); y qué acciones concretas podrá **proponer** Nexi en su primera entrega. Ver [[Brechas y decisiones]].

Fuentes: `../../backend/src/assistant.rs`, `../../frontend/components/nexa/nexi-float.tsx`, `../../backend/src/whatsapp/`, `../nexa-redisenio/PRODUCTO.md`. Ver [[Fuentes y actualización]].

---

**Fuente original** · docs/obsidian/Brechas y decisiones.md

# Brechas y decisiones

Actualizado: 2026-12-07 · Lista de trabajo, no autorización de implementación.

## Primero: dejar claro qué se puede vender

1. Probar POS, caja, inventario, cartera y reportes con datos y roles representativos en el entorno adecuado.
2. Verificar la configuración real de Meta, asistente IA, extracción de facturas y proveedor fiscal antes de anunciar esos servicios.
3. Convertir [[Servicios y estado]] en una ficha comercial por plan después de cerrar precios, soporte, límites y requisitos. `docs/planes-y-costos.md` es borrador.

## Mejoras de producto visibles en las fuentes

| Tema | Estado de la decisión | Próxima definición |
|---|---|---|
| Nexi | Se acordó preservar mascota; chat actual es de consulta. | Elegir primera necesidad y usuario; ver [[Nexi]]. |
| Perfil y capacidades | Decidido: el tipo de negocio es un punto de partida; peso, mesas y demás operaciones son combinables. | Definir dependencias y comportamiento al activar/desactivar por sede; ver [[Tipos de negocio]]. |
| Barbería y belleza | Decidido: Nexi confirma citas por WhatsApp según servicio/profesional y las añade a su calendario; n8n automatiza los envíos. Nada de esto aparece implementado. | Precisar “las partes”, calendario externo, cambios/cancelaciones y alcance de la página; ver [[Barbería y belleza]]. |
| Pagos | La hoja de ruta anterior cita Bold; visión posterior propone Wompi. | Procesador por canal, registro manual frente a confirmación y conciliación. |
| Facturación | Código presente; activación condicionada. | Prueba sandbox y elegibilidad del negocio con asesoría competente. |
| Tienda/licorería | Foco comercial inmediato. | Pilotos, rendimiento de POS, peso/presentaciones y pedidos/domicilios. |
| Gastronomía | Cuentas y datos parciales; visión exige cuentas individuales desde el inicio gastronómico. | Especificar división, cocina, ingredientes y cobro concurrente. |
| Offline | Pendiente; hoy se trabaja con internet. | Alcance seguro, pagos permitidos, cola e idempotencia. |
| VPS y cuentas | [[Inicio]] registra intención de PostgreSQL/autenticación propia. | Confirmar arquitectura y pruebas antes de actualizar promesas o migrar. |

## Preguntas para la conversación de producto

1. Si Nexi solo pudiera resolver **una** necesidad muy bien durante el primer mes de clientes, ¿sería enseñar a usar NEXA, responder con cifras del negocio o detectar oportunidades y alertas?
2. ¿Qué operación tendrá el primer piloto: mostrador, mesas, venta por peso, domicilios o una combinación? ¿Qué tres tareas repite su dueño cada día?
3. ¿Qué servicios quiere ofrecer **desde el lanzamiento** y cuáles mostrar como próximos? ¿Habrá instalación y soporte humano incluidos o por separado?
4. ¿Cuál es el plan/precio vigente para la primera oferta? Los documentos actuales contienen propuestas distintas.

Al resolver una pregunta, registrar fecha, decisión, motivo y fuente en esta nota; actualizar [[Qué es NEXA]], [[Tipos de negocio]], [[Servicios y estado]] o [[Nexi]] y enlazar la decisión. Si cambia una regla difícil de revertir, evaluar un ADR en `docs/`.

---

**Fuente original** · docs/obsidian/Fuentes y actualización.md

# Fuentes y actualización

Actualizado: 2026-12-07.

## Jerarquía práctica

1. Instrucciones del repositorio y del usuario: `../../AGENTS.md`, `../../CLAUDE.md`, `../../antigravity/00-LEEME.md`.
2. Comportamiento observable: código, migraciones, pruebas y configuración revisada sin exponer secretos.
3. Documentación técnica activa: `../../backend/README.md`, `../../docs/roles-y-permisos.md`, `../../docs/plan-venta/01-HOJA-DE-RUTA.md`.
4. Visión y decisiones de producto: `../nexa-redisenio/PRODUCTO.md`, `../nexa-redisenio/INFORME-ANALISIS.txt`, `../planes-y-costos.md`.
5. Prompts, diseños e informes históricos: contexto; nunca prueba suficiente de una función activa.

Los enlaces relativos anteriores son referencias de archivo para humanos; el **grafo** de Obsidian se forma con los enlaces internos entre notas de esta bóveda.

## Regla para recordar bien

Cada afirmación importante debe indicar fecha, estado y fuente. Usar estas notas como mapa de consulta, no como reemplazo de leer el código vigente. Al terminar una entrega, actualizar la nota afectada y [[Inicio]]; si algo queda sin prueba, marcarlo explícitamente. No copiar credenciales, datos personales de clientes ni contenido de archivos `.env`.

Navegación: [[Qué es NEXA]] · [[Tipos de negocio]] · [[Servicios y estado]] · [[Nexi]] · [[Brechas y decisiones]].
