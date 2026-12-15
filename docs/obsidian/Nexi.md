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
