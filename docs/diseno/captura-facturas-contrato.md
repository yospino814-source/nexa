# Contrato de la API: captura de facturas (entrega 1)

Acompaña a `captura-facturas-y-alertas.md`. Backend y frontend se construyen en
paralelo contra este contrato; si hay que cambiarlo, se cambia aquí primero.

Convenciones del proyecto: los montos y cantidades viajan como **string**
decimal (`"12500.00"`), los UUID como string, y las fechas como `YYYY-MM-DD` o
ISO 8601.

## Tipos

```ts
type SupplierDocumentStatus = "PROCESANDO" | "POR_REVISAR" | "CONFIRMADO" | "FALLIDO" | "DESCARTADO";
type SupplierDocumentSource = "FOTO" | "PDF" | "XML";
type MatchMethod = "BARRAS" | "CODIGO_PROVEEDOR" | "MEMORIA" | "PARECIDO" | "MANUAL" | "NUEVO";

interface SupplierDocumentSummary {
  id: string;
  status: SupplierDocumentStatus;
  source: SupplierDocumentSource;
  supplier_id: string | null;
  supplier_name: string | null;      // nombre del proveedor reconocido o, si no, el leído
  invoice_number: string | null;
  issue_date: string | null;         // YYYY-MM-DD
  total: string | null;              // null si el usuario no tiene costs:read
  line_count: number;
  purchase_id: string | null;        // la compra creada al confirmar
  error: string | null;              // texto para mostrar cuando status = FALLIDO
  created_at: string;
  duplicate_of: string | null;       // otro documento con la misma foto, CUFE o proveedor+número
}

interface ProductSuggestion {
  product_id: string;
  name: string;
  sku: string | null;
  barcode: string | null;
  score: string;                     // "0.00".."1.00"
}

interface CostAlert {                // solo con costs:read
  avg_cost: string | null;           // costo promedio actual por unidad
  new_unit_cost: string;             // costo por unidad que trae esta factura
  change_pct: string | null;         // "12.50" = subió 12,5 %
  sale_price: string | null;         // precio de venta actual sin IVA
  new_margin_pct: string | null;     // margen con el costo nuevo
}

interface SupplierDocumentLine {
  id: string;
  line_no: number;
  raw_code: string | null;
  raw_barcode: string | null;
  raw_description: string;
  qty: string;                       // cantidad en la presentación de la factura (cajas)
  unit_raw: string | null;           // "CJ", "UND", "CJ X12"…
  pack_factor: string;               // unidades por presentación
  units_total: string;               // qty × pack_factor
  unit_cost: string | null;          // costo de la presentación sin IVA; null sin costs:read
  discount: string | null;           // null sin costs:read
  tax_rate: string | null;           // "19.00", "5.00", "0.00"
  icl_amount: string | null;         // ICL de la línea (licores); null sin costs:read
  line_total: string | null;         // null sin costs:read
  product_id: string | null;
  product_name: string | null;
  match_method: MatchMethod | null;
  match_score: string | null;
  suggestions: ProductSuggestion[];  // hasta 3, cuando no hay product_id o es PARECIDO
  low_confidence: string[];          // campos dudosos: "qty", "unit_cost", "raw_description"…
  cost_alert: CostAlert | null;
}

interface SupplierDocumentChecks {
  lines_sum: string | null;          // suma de líneas; null sin costs:read
  totals_match: boolean | null;      // null si la factura no trae total
  nit_valid: boolean | null;         // null si no hay NIT
  date_ok: boolean | null;
  duplicate_purchase_id: string | null;
}

interface SupplierDocumentDetail extends SupplierDocumentSummary {
  branch_id: string;
  cufe: string | null;
  supplier_nit: string | null;
  supplier_name_raw: string | null;
  subtotal: string | null;           // null sin costs:read
  tax_total: string | null;          // null sin costs:read
  pages: number;                     // archivos guardados (para /files/{page})
  warnings: string[];                // textos cortos para el usuario
  checks: SupplierDocumentChecks;
  lines: SupplierDocumentLine[];
  can_see_costs: boolean;
}
```

## Endpoints

Todos requieren `purchases:receive` y van dentro de `tenancy::begin_in_branch`.

### `POST /v1/purchases/documents` → 202 `SupplierDocumentSummary`

```ts
{ id: string; branch_id: string; files: { name: string; mime: string; data_base64: string }[] }
```

- De 1 a 6 archivos, máximo 8 MB cada uno ya decodificado y 20 MB en total.
- Tipos MIME aceptados: `image/jpeg`, `image/png`, `image/webp`,
  `application/pdf`, `application/xml`, `text/xml` y `application/zip`.
- Si llega un XML, o un ZIP que contiene un XML, se lee en el momento y la
  respuesta sale con `POR_REVISAR` (o `FALLIDO` si el XML no es una factura
  válida). Si el ZIP trae un PDF, se guarda solo para mostrarlo.
- Si son fotos o PDF, se guardan con `PROCESANDO` y el worker los lee.
- Idempotencia:
  - el mismo `id` devuelve el documento existente;
  - la misma huella (sha256 del primer archivo) en el mismo tenant devuelve el
    documento anterior con `duplicate_of` lleno, sin crear uno nuevo.
- Sin `ANTHROPIC_API_KEY` configurada, una foto o PDF responde 422 con el
  código `ia_no_configurada`. El XML no la necesita.

### `GET /v1/purchases/documents?branch_id=&status=` → `{ items: SupplierDocumentSummary[] }`

Los 50 más recientes.

### `GET /v1/purchases/documents/{id}` → `SupplierDocumentDetail`

Un documento que lleva más de 3 minutos en `PROCESANDO` se devuelve como
`FALLIDO`, con `error: "La lectura se demoró demasiado. Probá de nuevo."`.

### `GET /v1/purchases/documents/{id}/files/{page}` → binario

Devuelve el archivo con su `Content-Type`. `page` empieza en 1.

### `POST /v1/purchases/documents/{id}/confirm` → `ConfirmSupplierDocumentResponse`

```ts
interface ConfirmSupplierDocumentRequest {
  id: string;                        // UUID de idempotencia de la compra que se crea
  supplier: { supplier_id: string } | { new: { name: string; nit: string | null; person_type: "NATURAL" | "JURIDICA" } };
  location_id?: string | null;       // bodega; si no viene, la principal de la sede
  lines: {
    line_id: string | null;          // null = línea agregada a mano
    product_id?: string | null;
    new_product?: { name: string; barcode?: string | null; sale_price?: string | null } | null;
    qty: string;                     // en la presentación
    pack_factor: string;
    unit_cost?: string | null;       // solo se respeta con costs:read; si no, se usa el leído
    lot_code?: string | null;
    expires_at?: string | null;      // YYYY-MM-DD
  }[];                               // cada línea trae product_id o new_product; las líneas omitidas no entran
}
interface ConfirmSupplierDocumentResponse {
  purchase_id: string;
  products_count: number;
  units_received: string;
  document: SupplierDocumentDetail;
}
```

- Todo en una sola transacción:
  1. crea el proveedor y los productos nuevos, si hacen falta, con sus permisos
     normales;
  2. crea la compra, la aprueba y la recibe (reutiliza
     `create_purchase_tx`, `approve_purchase_tx` y `receive_purchase_tx`);
     la cantidad es `qty × pack_factor` y el costo unitario es
     `unit_cost / pack_factor`;
  3. guarda la memoria en `supplier_products` (código del proveedor,
     descripción normalizada, `pack_factor`, `last_cost` y
     `times_confirmed + 1`);
  4. deja el documento `CONFIRMADO` con su `purchase_id`.
- Confirmar dos veces devuelve 409 `documento_ya_confirmado`.
- Si ya existe una compra confirmada del mismo proveedor con el mismo número de
  factura, responde 409 `factura_duplicada`.
- Para aprobar la compra no se exige `purchases:approve`: recibir una factura
  ya emitida es recibir, no pedir.

### `POST /v1/purchases/documents/{id}/retry` → `SupplierDocumentDetail`

Solo desde `FALLIDO`. Vuelve a `PROCESANDO`.

### `POST /v1/purchases/documents/{id}/discard` → `SupplierDocumentDetail`

Desde `POR_REVISAR` o `FALLIDO`.

## Códigos de error

Nombres nuevos, con el formato de `DomainError::Coded`:

| Código | Cuándo |
|---|---|
| `ia_no_configurada` | Llega una foto o PDF y no hay llave de IA |
| `archivo_no_soportado` | El tipo MIME no está en la lista |
| `archivo_muy_grande` | Se pasa de los límites de tamaño |
| `xml_invalido` | El XML no es una factura UBL que se pueda leer |
| `documento_ya_confirmado` | Se intenta confirmar dos veces |
| `factura_duplicada` | Ya hay una compra confirmada con ese proveedor y número |
| `estado_invalido` | Retry o discard desde un estado que no lo permite |
| `linea_sin_producto` | Una línea no trae `product_id` ni `new_product` |

## Notas del backend (aclaraciones al implementar)

Ningún tipo cambia de forma. Estas notas precisan comportamientos que el
contrato dejaba abiertos:

- **Parecido:** una línea con `match_method: "PARECIDO"` llega con
  `product_id: null` y hasta 3 `suggestions`. El parecido nunca asigna solo.
  Sin coincidencia ni sugerencias, `match_method` es `null`.
- **`pack_factor` inicial:** memoria del proveedor; si no, el
  `purchase_factor` del producto cuando no es el 1 por defecto; si no, lo que
  diga la factura ("CJ X12" en la unidad o la descripción); si no, 1.
- **Números:** `qty`, `pack_factor` y `units_total` van sin ceros de sobra
  (`"2"`, `"12"`, `"24"`); los montos, con 2 decimales.
- **Costo que entra al inventario:**
  `(unit_cost − descuento/qty + ICL/qty) / pack_factor`. El ICL que trae la
  factura se suma al costo y el descuento de la línea se resta.
- **Archivos:** el XML de origen se guarda aparte y no se sirve; `pages`
  cuenta solo fotos y PDF, que se piden con `/files/1..pages`.
- **XML que no es factura:** responde 202 con el documento `FALLIDO` y su
  `error`. `xml_invalido` (422) queda para un ZIP dañado o sin XML ni PDF.
- **Más de 6 archivos:** 422 `archivo_no_soportado`.
- **Duplicado de un documento descartado:** si la misma huella o el mismo
  CUFE pertenecen a un documento `DESCARTADO`, ese se borra y el nuevo se crea
  normal.
- **Proveedor y número repetidos:** el documento nuevo queda `POR_REVISAR`
  con `duplicate_of` (el documento confirmado), el aviso en `warnings` y
  `checks.duplicate_purchase_id`; confirmar responde 409 `factura_duplicada`.
- **`GET /v1/purchases/documents`:** `branch_id` es opcional (sin él, todas
  las sedes que el usuario ve).
- **Retry de un XML:** se vuelve a leer en el momento y la respuesta ya sale
  `POR_REVISAR` o `FALLIDO` (no pasa por `PROCESANDO`). Retry y discard
  también aceptan un documento que se muestra `FALLIDO` por llevar más de
  3 minutos en `PROCESANDO`.
- **Permisos al confirmar:** crear un proveedor nuevo exige
  `purchases:create` y crear un producto nuevo exige `inventory:adjust`; sin
  ellos, 403. Elegir productos y proveedores que ya existen solo exige
  `purchases:receive`.
