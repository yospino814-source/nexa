# Piloto de soporte por WhatsApp · 13 de diciembre de 2026

[Flujo candidato sin publicar](https://n8n.uniguajiranfc.tech/workflow/buirx6SRIdvo7XYt). El flujo público continúa en su versión original. No publicar el piloto como sustituto general. Acepta solo la instancia Nexa, el identificador individual autorizado y mensajes de texto entrantes. Los identificadores alternativos de WhatsApp (@lid) quedan fuera del piloto.

## Evidencia y límites

Desde el contenedor de n8n, el destino anterior en el puerto 8091 rechazó la conexión. El alias nexa-soporte en el 8081 respondió 200 a salud con seis secciones, enabled=true, turnstile=false y llm=disabled. Su chat respondió 503. La versión temporal del servicio, con las tarifas leídas del corpus del VPS y sin proveedor, respondió 200 con los cuatro planes, fuente planes-y-precios y escalate=false. No se sustituyó la imagen activa.

La solicitud de envío manual llegó hasta el control de acceso del subflujo en las ejecuciones 177 y 178. La lista restringida impidió el envío. Se archivó el flujo temporal. La lista se conserva intacta por decisión del responsable. No hay evidencia de entrega a WhatsApp.

## Contrato y preparación

- El borrador usa la definición de `piloto.sdk.ts`. Para pruebas de integración se requiere una base PostgreSQL 17 de memoria aislada con el esquema de `piloto.sql`. Ningún SQL del piloto se aplicó en el VPS. Revisar las credenciales asignadas y la retención de datos antes de cualquier activación. El historial consulta las últimas 24 horas. La tabla conserva el texto hasta su eliminación por el responsable del piloto.
- Cada mensaje nuevo espera dos segundos. Solo la ejecución del último mensaje registrado de la sesión puede reclamar las entradas pendientes. PostgreSQL las agrupa por orden de llegada y reserva una sola respuesta. Si llega otro mensaje antes de reclamar el lote, la ejecución anterior termina sin consultar soporte. Los duplicados no reinician la espera. Los fallos tras la reserva requieren revisión manual. No reenviar a ciegas.
- El piloto no usa Redis. Evolution conserva su propia configuración. Para verificar la agrupación, ejecute `node despliegue/n8n/probar-lotes.mjs` con Docker y la imagen local `postgres:17`. La prueba usa una base temporal sin red externa.
- Enviar POST a `http://nexa-soporte:8081/v1/soporte/chat` con `session_id` UUID v4 y `messages` de hasta cinco pares previos y el turno actual. Cada mensaje admite 1.500 caracteres. No reenviar credenciales ni datos de tarjetas. Si se activa Turnstile, detener la integración hasta disponer de autenticación interna acordada.
- Conservar `reply` sin otra generación, registrar identificadores de fuentes y marcar `escalar` para revisión. No hay asignación humana automática. El subflujo de envío recibe `instance`, `phone` y `message`. Confirmar únicamente con `ok=true` e identificador de Evolution. La protección contra duplicados está en el piloto.
- El límite predeterminado por IP es 8 consultas por hora. Antes de abrir el canal general, dimensionar el límite de la IP compartida de n8n sin debilitar el acceso público. Mantener desactivado el piloto si el remitente coincide con el destinatario de prueba.

## Matriz de capacidades

Un segundo contenedor temporal con las fichas devolvió HTTP 200 en cinco turnos consecutivos desde la red de n8n. Se comprobaron saludo, capacidades, restaurante, precios y derivación. El último devolvió `escalate=true`. Tras observar un saludo repetido se separó la ficha de capacidades en el código local.

| Capacidad | Alcance comprobado |
|---|---|
| Tarifas | Lectura directa del cuadro de planes sin IVA, general o por plan |
| Preguntas frecuentes | Fichas públicas por tema si falta el modelo. Sin inferencia semántica |
| Contexto | Reenvío de historial en el borrador. Las fichas solo usan el turno actual |
| Pedidos y restaurantes | Orientación sobre mesas y tablero de pedidos. El piloto no toma pedidos |
| Cuentas particulares | Derivación informativa, sin acceso al POS |
| Preguntas abiertas | Requieren proveedor de IA configurado |
| Seguimiento | Reserva, fuentes, estado HTTP y resultado de entrega en la base del piloto |

## Pruebas

Ejecutar `node soporte/pruebas/piloto.mjs` desde la raíz con un servicio local en 127.0.0.1:8081, corpus del repositorio, proveedor desactivado y SUPPORT_RATE_PER_IP=100 solo en ese contenedor temporal. La batería no contacta WhatsApp.

| Casos | Resultado local |
|---|---|
| Saludos | 3/3 |
| Precios generales y por plan | 8/8 |
| Funcionalidades | 6/6 |
| Negocios y restaurantes | 5/5 |
| Historial con preguntas de precios | 5/5 |
| Funciones pendientes | 4/4 |
| Entradas inválidas | 5/5 |
| Derivación y comprobaciones estáticas de deduplicación | 4/4 |

Las 38 consultas HTTP y las dos comprobaciones de código no miden la efectividad del modelo ni la latencia de WhatsApp. También se probaron las cuatro consultas SQL en PostgreSQL 17 local. Un segundo registro y una segunda reserva afectaron cero filas. La consulta posterior recuperó solo la respuesta confirmada.

Para revertir la prueba, mantener el borrador inactivo. El contenedor temporal usa eliminación automática y no expone puertos. No cambiar el webhook ni la lista de flujos autorizados. Antes de promover, probar proveedores, historial y entrega real con autorización específica, revisar tasas de error y medir la mediana de extremo a extremo.
