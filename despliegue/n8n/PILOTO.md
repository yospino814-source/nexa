# Piloto de soporte por WhatsApp · 13 de diciembre de 2026

[Flujo candidato sin publicar](https://n8n.uniguajiranfc.tech/workflow/buirx6SRIdvo7XYt). El flujo público continúa en su versión original. No publicar el piloto como sustituto general. Acepta solo la instancia Nexa, el identificador individual autorizado y mensajes de texto entrantes. Los identificadores alternativos de WhatsApp (@lid) quedan fuera del piloto.

## Agente de n8n

AI Agent Nexi usa la credencial DeepSeek existente. Recibe hasta cinco pares confirmados y el turno agrupado desde PostgreSQL. Los saludos no requieren herramienta. El agente decide cuándo consultar planes y producto. El modelo puede hacer varias rondas durante un turno.

La ejecución manual 185 consultó las dos rutas en un contenedor temporal del VPS. Validó las fuentes de tarifas y funciones pendientes, el precio de Negocio de $70.000 y la mención del IVA. No hubo envío a WhatsApp. El flujo temporal quedó archivado.

Antes de activar, desplegar la imagen de soporte con las rutas GET y comprobar ambas desde n8n. No se necesita una clave de IA en Rust para estas rutas. La conversación se comparte con el proveedor configurado en n8n. Revisar el tratamiento de datos y el acceso al historial antes de admitir clientes.

## Evidencia de la versión anterior

Desde el contenedor de n8n, el destino anterior en el puerto 8091 rechazó la conexión. El alias nexa-soporte en el 8081 respondió 200 a salud con seis secciones, enabled=true, turnstile=false y llm=disabled. Su chat respondió 503. La versión temporal del servicio, con las tarifas leídas del corpus del VPS y sin proveedor, respondió 200 con los cuatro planes, fuente planes-y-precios y escalate=false. No se sustituyó la imagen activa.

La solicitud de envío manual llegó hasta el control de acceso del subflujo en las ejecuciones 177 y 178. La lista restringida impidió el envío. Se archivó el flujo temporal. La lista se conserva intacta por decisión del responsable. No hay evidencia de entrega a WhatsApp.

## Contrato y preparación

- El borrador usa la definición de `piloto.sdk.ts`. Para pruebas de integración se requiere una base PostgreSQL 17 de memoria aislada con el esquema de `piloto.sql`. Ningún SQL del piloto se aplicó en el VPS. Revisar las credenciales asignadas y la retención de datos antes de cualquier activación. El historial consulta las últimas 24 horas. La tabla conserva el texto hasta su eliminación por el responsable del piloto.
- Cada mensaje nuevo espera dos segundos. Solo la ejecución del último mensaje registrado de la sesión puede reclamar las entradas pendientes. PostgreSQL las agrupa por orden de llegada y reserva una sola respuesta. Si llega otro mensaje antes de reclamar el lote, la ejecución anterior termina sin consultar soporte. Los duplicados no reinician la espera. Los fallos tras la reserva requieren revisión manual. No reenviar a ciegas.
- El piloto no usa Redis. Evolution conserva su propia configuración. Para verificar la agrupación, ejecute `node despliegue/n8n/probar-lotes.mjs` con Docker y la imagen local `postgres:17`. La prueba usa una base temporal sin red externa.
- Consultar_planes y Consultar_producto usan GET a `http://nexa-soporte:8081/v1/soporte/conocimiento/planes` y `/v1/soporte/conocimiento/producto`. Son lecturas públicas sin historial, identificadores ni una segunda generación en Rust.
- Respuesta oficial valida el JSON del agente, coteja importes con signo de peso contra las tarifas recuperadas y toma las fuentes de los pasos intermedios. El estado almacenado es de validación local. Una respuesta inválida activa la orientación a soporte. La marca de escalamiento queda registrada, sin asignación automática. El subflujo de envío recibe `instance`, `phone` y `message`. Confirmar únicamente con `ok=true` e identificador de Evolution. La protección contra duplicados está en el piloto.
- El límite por IP del chat web no controla las herramientas públicas. Verificar la capacidad del proveedor de n8n antes de ampliar el piloto.

## Matriz del servicio web probado por separado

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
