# Automatizaciones NEXI en n8n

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
