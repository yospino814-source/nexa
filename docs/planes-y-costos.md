# Planes y costos de Nexa

Fecha: 2026-12-06. Borrador de trabajo: los precios son propuestas, no decisiones cerradas. Los precios se guardan sin IVA; el impuesto se suma encima.

## 1. Planes propuestos

Cuatro planes. En Inicio y Negocio la facturación electrónica se cobra según uso (cuota base más bolsas de documentos); en Pro y Cadena queda incluida. Los nombres son provisionales.

| | Inicio | Negocio | Pro | Cadena |
|---|---|---|---|---|
| Precio al mes (sin IVA) | $50.000 | $70.000 | $90.000 | $170.000 |
| Sedes / negocios | 1 sede | 1 sede | Hasta 3 sedes | Sedes y negocios sin límite |
| Usuarios | 2 | 5 | 10 | Sin límite |
| POS, inventario, compras, cierre de caja | Sí | Sí | Sí | Sí |
| Roles y permisos | Básicos | Completos | Completos | Completos |
| Mesas y cuentas abiertas | No | Sí | Sí | Sí |
| Facturación electrónica | Por uso: cuota base $10.000 más bolsa de documentos | Por uso: cuota base $10.000 más bolsa de documentos | Incluida (tope interno ~800 al mes, no se publica) | Incluida (tope interno ~1.500 al mes por NIT, no se publica) |
| Captura de facturas de compra con IA (al mes) | 20 | 100 | 300 | 1.000 |
| Alertas | Stock bajo | Stock, vencimientos y precios | Todas | Todas |
| Reportes | Ventas del día y lo más vendido | Utilidad, margen, turnos | Utilidad, margen, turnos y por sede | Consolidados por negocio y sede |
| Soporte | WhatsApp, horario de oficina | WhatsApp | WhatsApp prioritario | WhatsApp prioritario y acompañamiento inicial |

Qué justifica subir de plan: Negocio agrega mesas, más usuarios y más captura; Pro agrega varias sedes; Cadena quita los límites de sedes y usuarios y consolida reportes.

Funciones que aún no existen y no deben anunciarse hasta construirlas (hoja de ruta A–C): link de pago Bold, recordatorio de fiado por WhatsApp, venta por peso, POS sin internet, comandas por estación.

Reglas:
- Facturación electrónica en Inicio y Negocio, por uso: cuota base de $10.000 al mes (certificado, configuración y soporte fiscal) más una bolsa de documentos prepagada.

  | Bolsa al mes | Precio | Por documento |
  |---|---|---|
  | 100 documentos | $10.000 | $100 |
  | 300 documentos | $27.000 | $90 |
  | 600 documentos | $48.000 | $80 |

  Nunca se bloquea la venta por falta de saldo: se avisa al 20%, se da margen de gracia y la diferencia se cobra en el siguiente ciclo. Para los primeros clientes se cuenta desde `fiscal_documents` y se cobra a mano; se automatiza con volumen.
- Facturación electrónica en Pro y Cadena: incluida. Se limita con un tope interno de uso razonable, sin publicar el número. Un cliente que lo supere de forma sostenida pasa al plan siguiente o a un paquete mayor de Matías.
- No se cobra por usuario extra. Se limita por plan y se sube de plan.
- Prueba gratis de 14 días, sin tarjeta.
- Pago anual con descuento de 10% a 15%.
- Precio fundador de $45.000 al mes en Inicio para los primeros 10 clientes, congelado mientras sigan activos.
- Instalación o capacitación opcional de $100.000 a $150.000, pago único. Puede cubrir el certificado de firma del cliente.
- No anunciar la facturación electrónica como disponible hasta probar el módulo `backend/src/fiscal/` contra el sandbox real de Matías (tarea A1 de `docs/plan-venta/`). El código ya existe; falta esa prueba.

## 2. Costos

### Proveedor de facturación electrónica: Matías API (Casa de Software)
Fuente: matias-api.com, consultada el 2026-12-06. Precios válidos hasta el 2026-12-31.

- Modelo "software propio": el cliente es el titular ante la DIAN.
- Paquete 5K: $220.000 al año por 5.000 documentos, bolsa compartida entre varios NIT. Exige mínimo 3 clientes de terceros.
- Certificado de firma por cliente: $104.000 al año con IVA.
- Cubre factura, notas crédito y débito, documento soporte, documento equivalente POS, nómina y eventos RADIAN. Sandbox sin gasto de cupo.
- Al agotar el cupo se detiene la emisión. Renovando dentro de 60 días pasa saldo hasta el 20% del paquete nuevo.
- Las notas crédito también cuentan como documento.

Escala de paquetes vista en la plataforma:

| Paquete | Precio al año | Por documento |
|---|---|---|
| 5K | $220.000 | $44 |
| 10K | $400.000 | $40 |
| 30K | $630.000 | $21 |
| 50K | $850.000 | $17 |
| 150K | $2.250.000 | $15 |
| 300K | $3.900.000 | $13 |
| 500K | $6.000.000 | $12 |

El 10K casi no mejora el costo unitario. Si se espera pasar de unos 10.000 documentos al año, saltar al 30K.

### Costo por cliente al mes

Inicio y Negocio (facturación por uso). Ingreso = cuota base $10.000 más bolsa. Costo = certificado ~$8.700 más documentos a $44.

| Cliente con | Paga por facturar | Costo | Margen |
|---|---|---|---|
| 100 documentos | $20.000 | ~$13.100 | ~$6.900 |
| 300 documentos | $37.000 | ~$21.900 | ~$15.100 |
| 600 documentos | $58.000 | ~$35.100 | ~$22.900 |

Pro y Cadena (facturación incluida). El costo es el mismo, pero lo absorbe el plan.

| Concepto | Pro (tope ~800 docs) | Cadena (tope ~1.500 docs por NIT) |
|---|---|---|
| Certificado ($104.000 al año) | ~$8.700 | ~$8.700 por NIT |
| Documentos a $44 | hasta ~$35.200 | hasta ~$66.000 por NIT |
| Total máximo | ~$43.900 | ~$74.700 por NIT |

El uso real será menor que el tope. Frente a $90.000 y $170.000 de precio, el margen se sostiene incluso al tope.

### Punto de equilibrio de Inicio
Supuestos míos, por confirmar: hosting y herramientas ~$100.000 al mes; comisión de la pasarela ~$2.500 por cobro.

- Fijos al mes: bolsa de Matías ~$18.300 más hosting ~$100.000 = ~$118.000 (supuesto conservador: cuenta la bolsa aunque aún no haya clientes que facturen).
- Variables por cliente al mes sin facturación: pasarela ~$2.500. La facturación se paga sola con su cuota y su bolsa.
- Precio mínimo = fijos entre clientes, más variables.

| Clientes | Precio mínimo |
|---|---|
| 2 | ~$61.500 |
| 3 | ~$41.800 |
| 5 | ~$26.100 |
| 10 | ~$14.300 |
| 20 | ~$8.400 |

Con $50.000 y con $45.000 hay equilibrio desde 3 clientes. Con 1 o 2 clientes hay pérdida. No incluye tiempo propio ni soporte.

Riesgos de costo:
- La bolsa de 5.000 documentos de Matías se reparte entre todos. En Pro con uso al tope (800 al mes) alcanza para menos de un cliente al año: si hay Pro con facturación pesada, hay que subir al paquete 30K ($630.000, $21 por documento).
- Un cliente de Pro con 3.000 documentos al mes costaría unos $132.000 al mes, más que el plan. Le corresponde Cadena o un paquete mayor.
- El plan de Matías ya activo corre por año desde la compra. Confirmar la fecha de activación y de vencimiento.

## 3. Referencia de mercado (solo interna, no se menciona en público)

Un competidor de referencia, consultado el 2026-12-06, con cuatro planes de $49.900, $69.900, $89.900 y $190.000 al mes. Los dos primeros no incluyen facturación electrónica; los dos últimos sí. Descuentos de 5% trimestral y 10% anual, y prueba de 14 días. No se verificó si sus precios incluyen IVA. Solo sirvió para ubicar nuestros precios; no se cita ni se compara por nombre en la página, los mensajes ni el material de venta.

Cómo se ubican nuestros planes frente a esa referencia:
- Inicio y Negocio quedan en el mismo nivel de precio de sus dos primeros planes, con la facturación disponible por uso.
- Pro queda en el mismo nivel que su plan de $89.900, con facturación incluida.
- Cadena queda unos $20.000 por debajo de su plan más alto.
- La captura de facturas de compra por foto está en nuestro Pro; ellos la reservan para su plan más caro.
- Qué nos diferencia: mesas y enfoque en licorerías y tiendas. No competir en amplitud (e-commerce, contabilidad con PUC).

## 4. Lo que falta confirmar
- Contrato de revendedor, documentación de la API y condiciones de Matías. No se revisaron.
- Con un contador: qué clientes están realmente obligados a facturar electrónicamente y con qué documento.
- Cotizar Factus y Dataico como alternativas; no publican precios.
- Calendario vigente de obligatoriedad del documento equivalente POS.
- Costos reales de hosting para ajustar el punto de equilibrio.
- Modelo de IA para la captura de facturas y su costo por factura.
- Fecha de activación del plan de Matías ya activo.

## 5. Facturación electrónica propia (futuro)
- Ser proveedor tecnológico propio (Res. 165 de 2023) exige 20.000 UVT de patrimonio e ISO 27001. No es viable a corto plazo.
- Sí es posible construir "software propio" que cada cliente habilita ante la DIAN, con su propio certificado. Es el mismo camino regulatorio que Matías.
- Costo estimado de construirlo: 6 a 10 semanas, más mantenimiento por cambios del anexo técnico (vigente: versión 1.9 de factura y 1.0 de documento equivalente).
- Mantener la interfaz de proveedor intercambiable en el outbox. Migrar implica que cada cliente habilite el software nuevo ante la DIAN; evitar contratos largos con Matías.
