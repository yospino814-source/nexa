# NEXA | Plan de facturación electrónica propia

Objetivo inicial: una factura electrónica de venta (FEV) de un emisor piloto en habilitación, con respuesta verificable. El documento equivalente electrónico POS (DEE) tiene un recorrido independiente. La tirilla comercial no prueba aceptación fiscal.

## Decisiones antes de transmitir

- Producto y asesor tributario: documentar quién opera, firma, transmite y custodia los certificados en el servicio multiempresa. Contrastar los contratos con el [Concepto DIAN 13246](https://normograma.dian.gov.co/dian/compilacion/docs/oficio_dian_13246_2025.htm). Resolver si corresponde software adquirido o proveedor tecnológico antes de ofrecer emisión a clientes.
- Operaciones: inventariar por NIT y sede los documentos históricos, pendientes, rechazados y en proceso. Respaldar y ensayar restauración en una copia. Detener el emisor anterior antes de migrar. Preservar referencias externas para conciliación. No transmitir pendientes históricos automáticamente.
- Calidad: fijar versión, fecha y SHA-256 de anexos, catálogos y esquemas de [FEV](https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/documentacion-tecnica/) y [DEE](https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/marco-normativo-y-documentacion-tecnica-del-doc-equivalente-electronico/). Partir de FEV 1.9 y DEE 1.0. Revisar cambios antes de cada liberación.

## Entregas y criterios de aceptación

| Orden | Trabajo | Evidencia necesaria para avanzar |
|---|---|---|
| 1. Emisor | Perfiles por negocio, NIT y ambiente. Asociar sedes, prefijos, rangos, vigencias, software y referencias a secretos. Roles separados para configurar y emitir. | Dos negocios con el mismo prefijo operan aislados. Un cajero no puede cambiar el certificado. Rangos vencidos o agotados bloquean la emisión. |
| 2. Venta | Separar FEV y DEE en caja. Congelar líneas, comprador, impuestos, descuentos, pagos y hora local al confirmar. Reservar consecutivo y registrar evento de salida en la misma transacción. | Dos cajas concurrentes no duplican número. Una solicitud repetida devuelve el mismo documento. El total coincide con caja al centavo. |
| 3. FEV | Construir XML UBL desde el registro congelado. Validar formato de fecha, zona horaria, importes, identificaciones y clave técnica. Calcular CUFE y verificar contra XML. | Ejemplo DIAN reproducible, XSD válido y reglas de negocio comprobadas. Comparar segundo motor con datos sintéticos. |
| 4. Firma | Aislar XAdES, gestión de certificados y autenticación del servicio web. Separar secretos por emisor y ambiente. | Firma verificada por una implementación independiente. XML alterado, certificado vencido y emisor incorrecto fallan. Ninguna clave en logs o frontend. |
| 5. Transmisión | Crear ZIP, probar SendTestSetAsync y GetStatusZip en habilitación. Persistir identificador, respuesta original y estado por intento. Consultar antes de reenviar si hay timeout. | Reinicio después de transmitir sin respuesta no duplica la emisión. El acuse técnico no produce aceptación fiscal automática. |
| 6. Correcciones | Notas crédito y débito de FEV con referencias y motivos. Implementar por separado DEE POS, su identificador y notas de ajuste. | Devoluciones parciales y totales trazables. Ningún ajuste supera el saldo. Validar cada familia con sus propios casos oficiales. |
| 7. Entrega | Generar representación gráfica, QR y paquete electrónico según documento. Archivar XML firmado y respuesta. Entrega reintentable e independiente de emisión. | Una falla de correo no genera otra factura. Se recupera el expediente por NIT y número con autorización. |
| 8. Piloto | Ensayar contingencia, conciliación, restauración y apagado por emisor. Registrar conteos del portal y resultados por tipo. | Aprobación del conjunto asignado, revisión fiscal y autorización explícita antes de activar producción para un solo emisor. |

## Referencias reutilizables

- [dian-kit](https://github.com/sergioarojasm98/dian-kit/blob/main/docs/technical-reference/dian-xml-specifications.md), MIT. Ejemplo 6.4, blob fd72164f384e53cef931935d1c2b1342e43b44bb. Se usaron datos públicos para una prueba independiente, sin copiar el SDK. El ejemplo concatenado termina en 1. No reutilizar ese ambiente en habilitación.
- [facturacion-dian-api](https://github.com/alvarojhr/facturacion-dian-api), Apache-2.0. README blob 5a612a1c5a2f03faad0a9738eb1b4ee928361102. Comparar envío, consulta por tracking_id y AttachedDocument. Evaluar aislamiento de certificados en una prueba local antes de decidir si incorporar un servicio.
- [apidian](https://github.com/facturalatam/apidian), MIT comunitaria. README blob 19245b70dfe612b3355c001c96bb062685038284. Referencia de notas, PDF y correo. El POS está excluido de la edición comunitaria.
- Antes de incorporar código externo, fijar commit, revisar transitivas, licencias y avisos de atribución. Mantener el dominio fiscal y la cola en Rust/PostgreSQL. n8n solo recibe eventos de notificación sin secretos de firma.

## Validación y estado actual (2026-12-17)

Desde `backend/` ejecutar `cargo test fiscal::` (15 pruebas unitarias activas cubriendo CUFE/CUDE, XML UBL 2.1, bóveda/firma, cliente SOAP y representación gráfica HTML/QR). El motor nativo ya cubre cimientos de las etapas 1 a 5 y 7 en código (`ubl/`, `cufe.rs`, `signer.rs`, `dian_client.rs`, `dian_worker.rs`, `representation.rs`), pero el worker de transmisión permanece desactivado en ejecución real hasta cerrar los bloqueos de habilitación detallados en `docs/auditoria/fiscal-gemini/11-PLAN-HABILITACION-DIAN.md`. Referencia oficial: [anexo FEV 1.9, sección 11.2](https://www.dian.gov.co/impuestos/factura-electronica/Documents/Anexo-Tecnico-Factura-Electronica-de-Venta-vr-1-9.pdf#page=657).

Distribución interna de 100 casos previstos: registro 8, compradores 8, impuestos 12, ventas 12, numeración 8, XML 10, firma y hashes 8, correcciones 10, transmisión 8, contingencia 6 y aislamiento 10. No confundir con el [conjunto oficial](https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/requerimientos-para-ser-facturador-electronico/). Registrar por caso entrada sintética, resultado esperado, resultado real, versión y evidencia sin secretos.
