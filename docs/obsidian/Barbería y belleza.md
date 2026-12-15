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
