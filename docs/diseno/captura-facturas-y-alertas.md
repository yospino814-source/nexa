# Captura de facturas de proveedor y alertas de compra y margen

Diseño propio de Nexa (2026-12-05). Se escribió desde cero a partir de:

- lo que ya tiene Nexa en `backend/src/procurement.rs` (compras, sugerencias
  por stock bajo, vista previa de costo y margen, lotes, costo promedio);
- las páginas públicas de Vendix, que se leyeron solo para ver qué ofrecen y
  qué reconocen que no hacen. No se usó su código;
- patrones de proyectos abiertos: Odoo (digitalización de facturas y reglas de
  reabastecimiento), OCA `edi`, InvenTree (`SupplierPart` con `pack_quantity`),
  Paperless-ngx (bandeja por revisar), Snipe-IT (un resumen en vez de muchos
  avisos) y el módulo colombiano de importación de facturas DIAN. De ellos se
  tomaron ideas de flujo, no código.

## Qué ofrece Vendix y qué no

| Tema | Vendix | Nexa con este diseño |
|---|---|---|
| Factura del proveedor | OCR con foto o PDF, solo en el plan IA Business ($190.000) | Foto, PDF **o el XML de la DIAN** (exacto y sin costo de IA), en todos los planes |
| Cierre de caja | Le muestra al cajero el efectivo esperado antes de contar | Cierre ciego real (ya existe) |
| Stock bajo | Una notificación por producto | Un resumen diario agrupado por proveedor, con el pedido armado |
| Margen | La IA responde preguntas | Aviso en el momento de recibir: «subió el costo, tu margen queda en 9 %; ¿subir el precio a $X?» |

## Entrega 1: recibir mercancía con la factura

### Para quién y cómo se usa

**El cajero** recibe el pedido del distribuidor en la puerta:

1. Va a Compras y toca **«Recibir con factura»**.
2. Toma una o varias fotos de la factura, o sube el PDF, el XML o el ZIP que
   le mandó el proveedor.
3. Espera unos segundos (pantalla «Leyendo la factura…»).
4. Revisa una lista de tarjetas, una por producto. Cada una dice «Aguardiente
   Antioqueño 750 ml · 2 cajas × 12 = 24 und».
5. Corrige lo que esté en amarillo y toca **«Confirmar entrada»**. El stock
   sube en ese momento.

El cajero **no ve costos** (regla vigente: solo el Dueño ve costos). Ve
productos y cantidades, que es lo que puede comprobar con la mercancía en la
mano.

**El dueño** ve lo mismo, más los costos, el cuadre de totales y el margen de
cada línea. Si el costo de un producto subió más de lo normal, le llega el
aviso con el precio sugerido.

### De dónde salen los datos (de lo más exacto a lo menos)

1. **XML de la DIAN** (`AttachedDocument`, o el ZIP con XML y PDF que mandan
   los distribuidores grandes). Se lee el XML: la factura UBL va dentro de
   `cbc:Description` como CDATA. De ahí salen el CUFE, el número, el NIT con
   dígito de verificación, y en cada línea la cantidad con su unidad, el
   precio, los descuentos, los impuestos (IVA, INC, ICL), el código del
   proveedor (`SellersItemIdentification`) y el código de barras
   (`StandardItemIdentification`). No usa IA: es exacto y gratis.
2. **Foto o PDF**, leídos con Claude con visión y salida estructurada (esquema
   JSON estricto). Sirve para facturas POS, tiquetes o proveedores sin factura
   electrónica.

### Cómo se reconoce cada producto (en este orden)

1. Código de barras exacto.
2. Memoria del proveedor por **código del proveedor**.
3. Memoria del proveedor por **descripción normalizada** (en minúsculas, sin
   tildes ni espacios dobles).
4. Parecido por nombre (`pg_trgm`). **Solo sugiere**, nunca asigna solo: OCA
   tuvo que desactivar el cruce por nombre porque asignaba productos
   equivocados.
5. Sin coincidencia: botón **«Crear producto»** con el nombre, el código de
   barras y el costo ya llenos.

La memoria se guarda **solo al confirmar** y siempre por *código o descripción
del proveedor → producto*. Nunca se guarda «proveedor → último producto»: ese
es el error que se le reporta a Odoo.

### Presentaciones (caja contra unidad)

`supplier_products.pack_factor` guarda cuántas unidades trae la presentación
de ese proveedor (caja × 12). La tarjeta muestra «2 cajas × 12 = 24 und» y el
factor se puede cambiar. Al confirmar, el factor queda guardado para la
próxima factura. El costo unitario que entra al inventario es
`costo de la caja / factor`.

### Validaciones del servidor

La confianza que reporta el modelo no se usa como veredicto. La da el
servidor con estas revisiones:

- Por cada línea: `cant × costo − descuento + impuestos ≈ total de la línea`.
- La suma de las líneas cuadra con el total de la factura (tolerancia: $100).
- El NIT pasa el dígito de verificación.
- La fecha no es futura ni tiene más de 120 días.
- Duplicados: el mismo CUFE, el mismo proveedor con el mismo número, o la misma
  foto (hash del archivo). En cualquiera de los tres casos se muestra la
  entrada que ya existe y no se deja confirmar dos veces.
- Costo nuevo contra costo promedio: si subió más del porcentaje configurado
  (8 % por defecto), aparece el aviso de margen (entrega 2).

Los precios se guardan **sin IVA** (regla del proyecto). El ICL que traiga la
factura de un licor se suma al costo, porque no se descuenta. No se discrimina
en ningún documento: esa decisión sigue pausada hasta que un contador la
confirme.

### Estados del documento

```
PROCESANDO ──► POR_REVISAR ──► CONFIRMADO
     │               │
     ▼               ▼
  FALLIDO        DESCARTADO
 (reintentar)
```

Los estados van en `tbl_tipos_maestra` (cabecera `DOC_PROVEEDOR`) y se leen
con `public.tipo_id(...)`, como el resto de catálogos.

Si un documento queda más de 3 minutos en PROCESANDO (por ejemplo porque se
reinició el servidor), se muestra como FALLIDO con el botón de reintentar.

### Datos (migración nueva)

- `supplier_documents`: `id`, `tenant_id`, `branch_id`, `supplier_id` (puede
  ser nulo), `source` (`FOTO`|`PDF`|`XML`), `status`, `file_sha256`, `cufe`,
  `supplier_nit`, `supplier_name_raw`, `invoice_number`, `issue_date`,
  `subtotal`, `tax_total`, `total`, `extraction` (jsonb, la respuesta cruda),
  `model`, `warnings` (text[]), `error`, `purchase_id`, `created_by`,
  `confirmed_by`, fechas.
  - Únicos: `(tenant_id, cufe)` cuando hay CUFE; `(tenant_id, file_sha256)`;
    `(tenant_id, supplier_id, invoice_number)` cuando está CONFIRMADO.
- `supplier_document_files`: `document_id`, `page`, `mime`, `data` (bytea,
  igual que `product_images`). Las fotos llegan ya reducidas desde el
  navegador (lado largo de 1.800 px, JPEG 80 %, unos 300 KB).
- `supplier_document_lines`: `line_no`, `raw_code`, `raw_barcode`,
  `raw_description`, `qty`, `unit_raw`, `pack_factor`, `unit_cost` (de la
  presentación, sin IVA), `discount`, `tax_rate`, `icl_amount`, `line_total`,
  `product_id`, `match_method`
  (`BARRAS`|`CODIGO_PROVEEDOR`|`MEMORIA`|`PARECIDO`|`MANUAL`|`NUEVO`),
  `match_score`, `low_confidence` (text[] con los campos dudosos).
- `supplier_products`: columnas nuevas `pack_factor numeric not null default
  1`, `description_norm text` y `times_confirmed int not null default 0`, más
  índices por `(supplier_id, supplier_code)` y `(supplier_id,
  description_norm)`.
- Extensión `pg_trgm` con índice GIN sobre `products.name`.
- RLS por tenant, igual que en el resto de tablas.

### Endpoints

| Método | Ruta | Permiso | Qué hace |
|---|---|---|---|
| POST | `/v1/purchases/documents` | `purchases:receive` | Recibe los archivos (JSON con base64 e `id` idempotente). Responde 202 con el estado PROCESANDO o con el duplicado |
| GET | `/v1/purchases/documents` | `purchases:receive` | Lista por estado |
| GET | `/v1/purchases/documents/{id}` | `purchases:receive` | Documento, líneas, coincidencias y validaciones. Sin `costs:read`, los costos y totales llegan en `null` |
| GET | `/v1/purchases/documents/{id}/files/{page}` | `purchases:receive` | La imagen, para verla ampliada |
| POST | `/v1/purchases/documents/{id}/confirm` | `purchases:receive` | Proveedor (o uno nuevo), líneas finales y lotes. En una sola transacción crea la compra, la aprueba, la recibe (usa `create_purchase_tx`, `approve_purchase_tx` y `receive_purchase_tx`) y guarda la memoria |
| POST | `/v1/purchases/documents/{id}/retry` | `purchases:receive` | Vuelve a leer |
| POST | `/v1/purchases/documents/{id}/discard` | `purchases:receive` | Descarta |

Si el cajero confirma sin `costs:read`, se usan los costos de la factura tal
como se leyeron. Lo que él no ve, igual se guarda.

### Llamada a Claude

- Rust no tiene SDK oficial, así que va por HTTP directo a
  `POST https://api.anthropic.com/v1/messages` con `reqwest` (ya es
  dependencia).
- El modelo está por definirse (decisión de Pedro, 2026-12-05). Se configura
  con `NEXA_INVOICE_MODEL`; mientras tanto el valor por defecto es
  `claude-opus-5-5`. Se usa `output_config.effort: "low"` (es extracción) y
  `output_config.format` con el esquema JSON estricto de la factura.
- Respaldo del lado del servidor: `fallbacks: "default"` con la beta
  `server-side-fallback-2026-07-01`. Si el modelo rechaza la solicitud, el
  documento queda FALLIDO con el motivo.
- El prompt incluye las reglas colombianas (punto de miles, IVA 19/5/0, INC,
  ICL, NIT con dígito de verificación) y, si ya se sabe quién es el proveedor,
  sus códigos conocidos.
- La llave va en `ANTHROPIC_API_KEY` del backend. Sin llave, el botón de foto
  dice «No disponible» y el XML sigue funcionando.
- Costo estimado: una foto son unos 2.000 tokens de entrada y unos 1.500 de
  salida, alrededor de **US$0,04 (≈ $160 COP) por factura**.
- La lectura la hace un worker en segundo plano, igual que
  `fiscal::spawn_worker`: toma los documentos en PROCESANDO con
  `FOR UPDATE SKIP LOCKED`, así que sobrevive a un reinicio. La pantalla
  consulta el estado cada 2 segundos.
- Al confirmar, la mercancía entra de inmediato con el costo leído de la
  factura, aunque quien confirme sea un cajero sin `costs:read` (decisión de
  Pedro, 2026-12-05).

### Pantallas (con el diseño definitivo, `design-inv.css` y las piezas Nx)

1. **Compras › Recibir con factura**: dos botones grandes, «Tomar foto»
   (`capture="environment"`, se pueden agregar varias páginas) y «Subir PDF,
   XML o ZIP».
2. **Leyendo**: miniatura con la animación de carga; se puede salir y volver
   desde la lista.
3. **Revisión**:
   - Arriba: miniatura ampliable, el proveedor con su NIT (o la insignia
     «nuevo»), el número, la fecha y, solo para el Dueño, el cuadre «Suma
     $X / Factura $Y».
   - Debajo: una tarjeta por línea, con un chip (✓ reconocido, ? sugerido,
     + nuevo, ⚠ revisar) y el selector de presentación.
   - Los campos dudosos van resaltados y el botón «Siguiente pendiente» salta
     al próximo.
4. **Listo**: «Entraron 14 productos (186 und)», con un enlace a la compra.

Pruebas: lectura de XML con dos facturas de ejemplo (IVA e ICL), cruce por
código, memoria y parecido, duplicados, confirmación de punta a punta (stock,
costo promedio, memoria y `pack_factor`), costos ocultos sin `costs:read`, y
la llamada a Claude con un servidor falso.

## Entrega 2: alertas de stock bajo y de margen

Usa lo que ya existe: `get_purchase_suggestions` (sugerencias agrupadas por
proveedor) y la vista previa de margen de las compras.

- Tabla `stock_alerts`: `kind` (`STOCK_BAJO`|`AGOTADO`|`SUBIO_COSTO`|
  `MARGEN_BAJO`|`BAJO_COSTO`|`SIN_MOVIMIENTO`), `status`
  (`ABIERTA`|`VISTA`|`RESUELTA`) y un índice único parcial que permite **una
  sola alerta abierta por producto y tipo**. Se resuelve sola cuando el stock
  se recupera. Solo vuelve a avisar si empeora (de bajo a agotado).
- La cantidad sugerida descuenta lo que ya está pedido y no ha llegado (idea
  de Odoo, para no pedir dos veces) y redondea a la presentación del
  proveedor.
- **Resumen diario** para el Dueño a la hora que elija:
  - aparece en «Pendientes» y, si lo activa, también por WhatsApp;
  - contiene «Por pedir» agrupado por proveedor, con el botón **«Crear
    pedido»** (compra en borrador) y el botón «Enviar al proveedor por
    WhatsApp», que usa un enlace `wa.me` con el pedido en texto, sin costos.
- Avisos de margen:
  - en el momento de confirmar una factura (subió el costo, el margen quedó
    bajo, o el costo supera el precio) con el precio sugerido
    `costo / (1 − margen objetivo)`, redondeado a $100;
  - cada noche: ventas por debajo del costo y productos sin movimiento en N
    días (este último en un resumen semanal).
- Configuración del Dueño: margen objetivo (global y por categoría), margen
  crítico, porcentaje de alza de costo y días sin movimiento.
- Los productos con costo 0 se marcan «sin costo» en vez de mostrar un margen
  de 100 %.

## Lo que queda para después

- Buzón de correo `facturas+negocio@…` para recibir el XML sin reenviarlo a
  mano.
- Leer el QR de la factura con la cámara para validar los totales de la foto.
- Confianza ganada por proveedor (al estilo de Odoo: «después de 3 facturas sin
  correcciones, confirmar solo»).
