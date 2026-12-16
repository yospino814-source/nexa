# Automatizaciones NEXI en n8n

## Prueba de segunda lectura y recuperación

El archivo `soporte-redis.json` reproduce únicamente el tramo de agrupación de la versión `1ccc9c73-9ec1-4ec2-ae2d-b5ce9552c518` en un flujo manual. No tiene webhook, credenciales, agente ni entrega real. Importarlo solo en un entorno aislado con Redis desechable. Usa una clave por ejecución y deja los datos sintéticos en esa instancia. Desde la raíz de NEXA, ejecutar `node --test despliegue/n8n/soporte-redis.test.mjs`.

En la copia, Buffer y Get Buffer Data usan la referencia al remitente original. Validar que haya dos lecturas con la misma clave tras Wait y que la salida sea una única entrega simulada. Si falla con la clave presente, revisar el tipo de dato y el error del nodo antes de aplicar cambios al flujo activo. Una lista vacía detiene la rama.

El nodo Redis v1 disponible no permite reservar atómicamente una lista condicionada al último identificador. No trasladar el borrado completo del flujo activo a la copia. Para evaluar el piloto PostgreSQL, usar `node despliegue/n8n/probar-lotes.mjs` con Docker local y PostgreSQL 17. La consulta de solo lectura `revisar-lotes.sql` devuelve el número de secuencia de cabecera, estado y tamaño de los lotes sin confirmar. Excluye los ya confirmados, incluidos sus mensajes agrupados.

- `pendiente` puede estar aún dentro de la espera. Comprobar la ejecución antes de intervenir.
- `reservado_sin_respuesta` requiere comprobar que el trabajador terminó. No liberar una reserva activa.
- `conciliar_entrega` exige verificar primero el resultado en el proveedor por identificador. Si la entrega sigue siendo incierta, mantener el lote en revisión sin reenviarlo.

Antes de publicar cualquier versión, conservar la anterior y comprobar que solo un consumidor recibe cada evento. Si aparecen duplicados, detener la entrega, conservar los pendientes y reconciliarlos antes de restaurar el consumidor anterior.

El [piloto de soporte por WhatsApp](PILOTO.md) está separado del flujo activo. Los subflujos de envío y errores ya están activos. Los cuatro flujos programados de la tabla siguen sin publicarse.

Instancia: https://n8n.uniguajiranfc.tech. Antes de publicar las automatizaciones pendientes, configure una identidad de integración autorizada para NEXA, un destinatario por negocio y sede, y las credenciales de Evolution. Ningún secreto se guarda en este repositorio.

| ID | Flujo | Función |
|---|---|---|
| `iiPRB2rno2v4cTBa` | Send NEXI WhatsApp notification | Subflujo que recibe `phone`, `message` e `instance` y envía por Evolution. |
| `aOVqQFOUS9JwguO4` | Handle NEXI workflow errors | Error Trigger compartido para avisar fallos. |
| `HEEm803e3GjfkcsJ` | Send NEXI daily business digest | A las 20:00 de Colombia consulta `GET /v1/assistant/digest` y prepara el resumen. |
| `3H6YrxYnp9eru0XV` | Alert on NEXI errors and budget | Cada 15 minutos consulta `GET /v1/assistant/usage`; alerta por errores o consumo de tokens ≥ 85 %. |
| `peFgS9EM9Zo4hRRI` | Refresh NEXI business graph daily | A las 05:30 de Colombia solicita `POST /v1/assistant/graph/refresh`. |

## Preparación del demo

1. Aplique las migraciones en el VPS mediante el procedimiento de despliegue habitual. El vínculo administrativo de WhatsApp requiere OTP antes de recibir consultas de NEXI.
2. Configure en n8n las credenciales `Evolution API Key` y `NEXA API Bearer`, con un usuario que tenga `nexi:use` y `reports:read`. Asigne explícitamente negocio, sede y destinatario; los endpoints responden según la membresía del usuario autenticado.
3. Revise el envío de WhatsApp y la salida de errores. La respuesta del subflujo incluye `ok`; los flujos llamadores deben comprobarlo. Evite repetir alertas acumuladas cada 15 minutos.
4. Antes de conectar n8n, ejecute `backend/scripts/smoke_nexi_demo.sh` con `NEXA_API_URL`, `DEMO_EMAIL` y `DEMO_PASSWORD` en el entorno. El script muestra OK/ERROR por endpoint y termina con código distinto de cero si falla alguno.
5. Pruebe cada flujo con datos simulados y confirme que el resumen usa `dashboard.kpis.net_sale`, `sales_count`, `avg_ticket`, `low_stock.length`, `overdue_receivables.count` y `top_products[].line_total`. Los importes son cadenas decimales en COP.

Los flujos programados actuales hacen una sola llamada por ejecución; para cubrir varias empresas o sedes se requiere un inventario de destinos y una iteración explícita. El grafo también se actualiza al leer uno caducado; el refresco programado es opcional.

Estado al 11 de diciembre de 2026: el conector MCP no ofrece operaciones de carpetas. `list_credentials` solo devolvió las credenciales de DeepSeek y PostgreSQL, así que faltan `Evolution API Key` y `NEXA API Bearer`. Los cinco flujos siguen sin publicar. Las pruebas simuladas de grafo (ejecución 76), alerta sin condición (77), alerta con condición (80) y digest (79) terminaron bien; el envío de WhatsApp se fijó con datos simulados y no se verificó una entrega real. El formato del digest en COP se comprobó con una respuesta de ejemplo y los campos reales de `DashboardResponse`.
