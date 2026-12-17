# Facturación electrónica de NEXA: proveedores, DIAN y riesgos (Histórico)

> **Nota de estado (2026-12-17):** Documento histórico de comparación de alternativas. La decisión tomada fue **descartar proveedores intermediarios (incluyendo MATIAS)** e implementar el **motor fiscal DIAN propio** en `backend/src/fiscal/` (ver `docs/diseno/plan-fiscal-propio.md` y `docs/auditoria/fiscal-gemini/11-PLAN-HABILITACION-DIAN.md`).

Fecha de investigación: 7 de diciembre de 2026. Documento histórico de referencia.

## 1. Objetivo y decisiones conocidas

- NEXA es un POS para negocios colombianos y debe mantener separados sus datos y permisos por negocio y sede.
- Se busca operar NEXA y PostgreSQL en VPS de Contabo, con Kubernetes. La migración fuera de Supabase y la autenticación propia están pendientes.
- MATIAS es una opción temporal mientras se investiga un sistema propio; no se ha decidido contratar otro proveedor.
- Precios comerciales existentes: Inicio $50.000, Negocio $70.000, Pro $90.000 y Cadena $180.000 al mes, más IVA según la propuesta. Cadena incluiría hasta 10 sedes. Falta definir NIT incluidos, sedes adicionales y volumen fiscal incluido.
- Inicio y Negocio tienen planteada una cuota de $10.000 mensuales por certificado y configuración, más bolsas mensuales de 100 documentos por $10.000, 300 por $27.000 o 600 por $48.000, antes de IVA. Pro y Cadena aparecen con facturación incluida, pero no se ha decidido un volumen publicado. Las condiciones de vencimiento y excedentes requieren definición.
- Las facturas de compra leídas con foto y PDF usan IA y son un costo diferente al de emitir documentos electrónicos. El XML tiene un flujo distinto que no requiere esa lectura mediante IA.

## 2. Comparación de alternativas

Los importes son COP, precios públicos consultados el 7 de diciembre de 2026; pueden cambiar. Costo unitario = precio de la bolsa dividido entre documentos incluidos, suponiendo que se consumen todos. No demuestra el costo efectivo si vence saldo. Confirmar impuestos, certificados, documentos soportados, multi-NIT y vigencia directamente con cada proveedor.

| Opción | Modelo | Referencia publicada | Consideraciones |
|---|---|---|---|
| MATIAS Casa de Software | Bolsa anual compartida entre clientes | 5.000 por $220.000 ($44/doc); 10.000 por $400.000 ($40/doc); 30.000 por $630.000 ($21/doc) | Certificado publicado desde $104.000/año por NIT para 1–99 NIT. La bolsa no incluye certificados; verificar el contrato. |
| Puvesoft multiempresa | Bolsa anual compartida | 5.000 por $249.000 ($49,80/doc); 10.000 por $449.000 ($44,90/doc); 30.000 por $1.099.000 ($36,63/doc) | Su página anuncia POS electrónico; confirmar certificados, cargos por NIT, impuestos y condiciones de acceso a la API. |
| Muisca | Paquetes de 12 meses con subcuentas o multiempresa | 5.000 por $399.900 (~$80/doc); 15.000 por $674.900 (~$45/doc); 40.000 por $1.599.900 (~$40/doc) | La página indica firma electrónica incluida; aclarar si incluye certificado digital de cada NIT y si admite documento equivalente POS electrónico. |
| Quantum | Contrato anual por módulo y NIT | API Unlimited de facturación electrónica: $600.000/año por NIT y módulo | Equivale a $50.000/mes si se distribuye el pago anual. Confirmar impuestos, certificado, documento equivalente POS y condiciones para múltiples clientes. No asumir que una API de factura de venta cubre POS. |
| DIAN directa | Desarrollo y operación propios o adquiridos, con habilitación correspondiente | Sin precio por documento de un intermediario en esta comparación | Requiere inversión y mantenimiento propios, certificados y cumplimiento de requisitos técnicos y de habilitación. Confirmar con DIAN y asesor especializado el modelo jurídico y comercial aplicable a NEXA. |

Fuentes: [MATIAS](https://matias-api.com/casas-de-software/), [Puvesoft](https://www.puvesoft.com/api-facturacion-electronica.php), [Muisca](https://muisca.io/precios/), [Quantum](https://quantumpos.com.co/developers/).

**Conclusión preliminar:** no se encontró una bolsa multiempresa publicada que sea más barata que MATIAS en los volúmenes comparados. Quantum podría resultar atractivo para un NIT de alto volumen: frente a $44/doc, $600.000/año equivale a unos 13.637 documentos anuales; esta comparación excluye posibles diferencias de certificado, impuestos, alcance y otros costos. No es una recomendación de contratación sin confirmar que incluya el documento requerido.

## 3. Qué ofrece la DIAN

La DIAN dispone de un servicio gratuito para que los contribuyentes facturen y contempla la habilitación con desarrollo propio o adquirido. La existencia de ese portal gratuito no prueba que ofrezca una API pública para que un SaaS como NEXA lo utilice como intermediario.

La alternativa de integración directa supone desarrollar el intercambio con los servicios y anexos técnicos de la DIAN, y cumplir el proceso de habilitación aplicable. La DIAN exige un set de pruebas para quienes usen desarrollo propio o proveedor tecnológico. Deben verificarse por separado los requisitos de factura electrónica de venta, documento equivalente POS electrónico y notas relacionadas.

Fuentes: [Requisitos DIAN para facturador electrónico](https://micrositios.dian.gov.co/sistema-de-facturacion-electronica/requerimientos-para-ser-facturador-electronico/), [Concepto DIAN 13246 de 2025](https://normograma.dian.gov.co/dian/compilacion/docs/oficio_dian_13246_2025.htm), [Resolución 227 de 2025](https://www.dian.gov.co/normatividad/Normatividad/Resoluci%C3%B3n%20000227%20de%2023-09-2025.pdf).

### Preguntas jurídicas y técnicas pendientes

1. Confirmar la diferencia aplicable entre desarrollo propio, desarrollo adquirido y proveedor tecnológico habilitado, y si NEXA puede ofrecer la modalidad prevista a varios emisores.
2. Confirmar el proceso por emisor/NIT, los identificadores, certificados, resoluciones, prefijos y pruebas necesarios para cada documento.
3. Identificar las versiones vigentes de anexos, esquemas y servicios de habilitación y producción; no asumir que el código existente cubre todos los requisitos.
4. Determinar quién conserva XML, acuses, PDF y eventos; tiempos, formatos, acceso y recuperación, con asesoría tributaria y legal.
5. Obtener cotización del certificado por NIT y revisar custodia, renovación, portabilidad y revocación.

## 4. Condiciones y riesgos de MATIAS

- La bolsa Casa de Software es anual y compartida; al agotarse la cuota la API detiene la emisión hasta comprar capacidad. NEXA debe vigilar la bolsa global y el consumo asignado a cada cliente.
- MATIAS publica una meta de tres clientes terceros habilitados para mantener la tarifa de distribuidor al renovar. El NIT propio no cuenta; verificar el contrato particular.
- La política publicada de renovación anticipada permite trasladar saldo bajo condiciones y con un límite; no prometer acumulación indefinida a los clientes.
- MATIAS presta soporte técnico a la casa de software; NEXA atiende a los comercios. El costo de soporte debe entrar en el precio.
- Confirma qué eventos, notas, documentos rechazados y reintentos consumen cuota, y cómo se tratan impuestos, correos y almacenamiento excedentes.
- MATIAS indica que elimina representaciones temporales como PDF y QR y permite regenerarlas; confirmar qué se conserva, por cuánto tiempo y cuál es la responsabilidad de NEXA.
- El sandbox permite pruebas y no demuestra que exista una suscripción de producción activa ni una habilitación DIAN completada.

Fuentes: [Casa de Software y preguntas frecuentes](https://matias-api.com/casas-de-software/), [condiciones comerciales](https://matias-api.com/condiciones-comerciales/), [términos](https://matias-api.com/terminos/).

## 5. Rentabilidad del plan Cadena

Las sedes no determinan por sí mismas el costo fiscal: hay que conocer NIT y documentos emitidos. Ejemplo ilustrativo con un NIT, certificado de $104.000/año y $44/doc, suponiendo consumo completo de bolsas y prorrateo del certificado:

| Documentos totales/mes | Documentos/mes | Certificado/mes | Total estimado/mes | Restante de $180.000 |
|---:|---:|---:|---:|---:|
| 1.000 | $44.000 | $8.667 | $52.667 | $127.333 |
| 3.000 | $132.000 | $8.667 | $140.667 | $39.333 |
| 5.000 | $220.000 | $8.667 | $228.667 | −$48.667 |

El restante no es utilidad: faltan IA, soporte, pasarela, infraestructura, trabajo e impuestos pertinentes. Una bolsa de 5.000 documentos se agotaría en un mes al consumo de 5.000 mensuales; habría que comprar otra o un paquete mayor. Comparar ingresos sin IVA con costos en bases tributarias consistentes y confirmar con contador el tratamiento del IVA del certificado.

Riesgo específico: la tarjeta dice «facturación electrónica incluida» y «1.000 facturas de compra por foto al mes». Sin límites claros de emisión fiscal y sin medición del costo de IA no se puede garantizar el margen de $180.000. No publicar límites ocultos ni prometer uso ilimitado sin una base de costos.

## 6. Estado del sistema y puntos por resolver

- `backend/src/fiscal/` implementó posteriormente el motor DIAN nativo propio (`ubl/`, `cufe.rs`, `signer.rs`, `dian_client.rs`, `dian_worker.rs`) y eliminó cualquier adaptador de terceros.
- El backend registra documentos y usa reintentos. No se ha demostrado en esta investigación un flujo completo real con cada NIT ni todas las modalidades fiscales.
- En el VPS se ejecutaron 148 pruebas del backend con PostgreSQL temporal: 148 aprobadas. Esto no equivale a habilitación DIAN ni a certificación del sistema en producción.
- El inicio de sesión actual depende de Supabase. La migración a autenticación propia y PostgreSQL del VPS todavía requiere implementación y pruebas.
- Las recargas, cuotas por plan, límites, vencimientos y cobro no deben considerarse implementados sin verificar el código y probarlos de extremo a extremo.
- Verificar la diferencia entre factura electrónica de venta y documento equivalente POS antes de presentar al cliente una opción o prometer su emisión.
- Una sola máquina Kubernetes no aporta alta disponibilidad por sí sola. Definir respaldos externos, pruebas de restauración, monitoreo y recuperación de PostgreSQL.

## 7. Controles para cualquier integración fiscal

Antes de usarla con clientes: validar certificados y permisos por NIT; separar datos por negocio; usar numeración autorizada; persistir estados y respuestas; verificar importes e impuestos; evitar duplicados en ventas y reintentos; consultar el estado cuando un envío sea incierto; manejar caídas y contingencias conforme a las reglas aplicables; asegurar trazabilidad, soporte y recuperación de documentos. Probar cada flujo en sandbox y después en el ambiente de habilitación que corresponda.

Al cambiar de MATIAS a otro proveedor o integración directa, no reenviar documentos ya aceptados. Documentar cómo consultar y conservar los anteriores, migrar configuración por NIT y comprobar el estado de los pendientes.

## 8. Próximos pasos

1. Revisar con el usuario el paquete real de MATIAS, fecha de vencimiento y consumo, sin compartir credenciales.
2. Preguntar a proveedores por escrito si ofrecen POS electrónico, notas, bolsa multi-NIT, certificados y precio total; comparar con la misma cantidad anual y mismo alcance.
3. Estimar consumo por sede/NIT y medir lecturas de IA; calcular costos de soporte, VPS y cobro.
4. Definir límites publicados de Cadena: NIT, documentos, sedes extra y precio de excedentes. Mantener los precios decididos hasta una nueva decisión.
5. Investigar la integración directa y consultar a un experto tributario sobre el modelo de operación y habilitación. Preparar un diseño y pruebas antes de producción.
