// Captura de facturas de proveedor en modo demo. Imita el contrato de
// docs/diseno/captura-facturas-contrato.md: una foto o PDF queda PROCESANDO
// unos 3 segundos y pasa a POR_REVISAR con una factura ficticia de un
// distribuidor de licores; un XML o ZIP sale leído de una vez.

import { ApiError } from "./client";
import { getMockRole, mockCatalog } from "./mock";
import { mockAddProduct } from "./mock-inventory";
import { mockHasPermission } from "./mock-platform";
import {
  mockPurchaseCreate,
  mockPurchaseReceive,
  mockPurchases,
  mockSupplierCreate,
  mockSuppliers,
} from "./mock-procurement";
import type {
  ConfirmSupplierDocumentRequest,
  ConfirmSupplierDocumentResponse,
  CreateSupplierDocumentRequest,
  SupplierDocumentDetail,
  SupplierDocumentLine,
  SupplierDocumentStatus,
  SupplierDocumentSummary,
} from "./types";

const READ_MS = 3000;
const ALLOWED_MIME = [
  "image/jpeg",
  "image/png",
  "image/webp",
  "application/pdf",
  "application/xml",
  "text/xml",
  "application/zip",
];

type StoredFile = { name: string; mime: string; data_base64: string };
type Stored = {
  doc: SupplierDocumentDetail;
  files: StoredFile[];
  /** Momento en que empezó la lectura (PROCESANDO). */
  readingSince: number;
  /** Para probar el estado FALLIDO en el demo: archivo con «falla» en el nombre. */
  failOnce: boolean;
  fingerprint: string;
};

const docs = new Map<string, Stored>();

const productId = (n: number) => `10000000-0000-4000-8000-${String(n).padStart(12, "0")}`;
const catalogName = (n: number) => mockCatalog.find((c) => c.product_id === productId(n))?.name ?? "Producto";
const money = (n: number) => (Math.round(n * 100) / 100).toFixed(2);
const today = () => new Date().toISOString().slice(0, 10);

function canSeeCosts(): boolean {
  return mockHasPermission(getMockRole(), "costs:read");
}

type LineSeed = Omit<
  SupplierDocumentLine,
  "id" | "line_no" | "units_total" | "line_total" | "discount" | "icl_amount" | "suggestions" | "low_confidence" | "cost_alert"
> &
  Partial<Pick<SupplierDocumentLine, "suggestions" | "low_confidence" | "cost_alert">>;

/** Factura de ejemplo: 7 líneas de un distribuidor de licores de Riohacha. */
function sampleLines(fromXml: boolean): SupplierDocumentLine[] {
  const seeds: LineSeed[] = [
    {
      raw_code: "AA750",
      raw_barcode: "7702004003508",
      raw_description: "AGUARDIENTE ANTIOQUENO 750ML CJ X12",
      qty: "2",
      unit_raw: "CJ X12",
      pack_factor: "12",
      unit_cost: "415296.00",
      tax_rate: "19.00",
      product_id: productId(1),
      product_name: catalogName(1),
      match_method: "BARRAS",
      match_score: "1.00",
      cost_alert: {
        avg_cost: "30900.00",
        new_unit_cost: "34608.00",
        change_pct: "12.00",
        sale_price: "38000.00",
        new_margin_pct: "8.93",
      },
    },
    {
      raw_code: "RM3-750",
      raw_barcode: null,
      raw_description: "RON MEDELLIN 3 ANOS 750 ML",
      qty: "1",
      unit_raw: "CJ X12",
      pack_factor: "12",
      unit_cost: "372000.00",
      tax_rate: "19.00",
      product_id: productId(3),
      product_name: catalogName(3),
      match_method: "MEMORIA",
      match_score: "1.00",
    },
    {
      raw_code: "AGU330",
      raw_barcode: null,
      raw_description: "CERV AGUILA LATA 330ML CJ X24",
      qty: "3",
      unit_raw: "CJ X24",
      pack_factor: "24",
      unit_cost: "52800.00",
      tax_rate: "19.00",
      product_id: productId(7),
      product_name: catalogName(7),
      match_method: "CODIGO_PROVEEDOR",
      match_score: "1.00",
    },
    {
      raw_code: "POK330P",
      raw_barcode: null,
      raw_description: "CERVEZA POKER LATA 330 PACA X30",
      qty: "2",
      unit_raw: "PACA X30",
      pack_factor: "30",
      unit_cost: "66000.00",
      tax_rate: "19.00",
      product_id: null,
      product_name: null,
      match_method: "PARECIDO",
      match_score: "0.62",
      suggestions: [
        { product_id: productId(10), name: catalogName(10), sku: "CER-010", barcode: "7702189045201", score: "0.62" },
        { product_id: productId(7), name: catalogName(7), sku: "CER-007", barcode: "7702032112013", score: "0.41" },
        { product_id: productId(8), name: catalogName(8), sku: "CER-008", barcode: "7702004110305", score: "0.33" },
      ],
    },
    {
      raw_code: "CC15",
      raw_barcode: "7702191660317",
      raw_description: "COCA COLA 1.5L PET X12",
      qty: fromXml ? "2" : "8",
      unit_raw: "CJ X12",
      pack_factor: "12",
      unit_cost: "46800.00",
      tax_rate: "19.00",
      product_id: productId(12),
      product_name: catalogName(12),
      match_method: "BARRAS",
      match_score: "1.00",
      // En la foto el 2 quedó borroso y se leyó como 8.
      low_confidence: fromXml ? [] : ["qty"],
    },
    {
      raw_code: "GBS750",
      raw_barcode: "5010677714006",
      raw_description: "GINEBRA BOMBAY SAPPHIRE 750ML",
      qty: "1",
      unit_raw: "UND",
      pack_factor: "1",
      unit_cost: "98000.00",
      tax_rate: "19.00",
      product_id: null,
      product_name: null,
      match_method: null,
      match_score: null,
    },
    {
      raw_code: "CRI600",
      raw_barcode: null,
      raw_description: "AGUA CRISTAL 600ML PACA X24",
      qty: "1",
      unit_raw: "PACA X24",
      pack_factor: "24",
      unit_cost: "26400.00",
      tax_rate: "0.00",
      product_id: productId(13),
      product_name: catalogName(13),
      match_method: "MEMORIA",
      match_score: "1.00",
    },
  ];

  return seeds.map((s, i) => {
    const qty = Number(s.qty);
    // En la foto se leyó 8, pero la factura impresa dice 2: el total de la
    // línea se calcula con la cantidad real para que el cuadre lo delate.
    const realQty = s.low_confidence?.includes("qty") ? 2 : qty;
    const base = realQty * Number(s.unit_cost);
    const total = base * (1 + Number(s.tax_rate ?? 0) / 100);
    return {
      ...s,
      id: crypto.randomUUID(),
      line_no: i + 1,
      units_total: String(qty * Number(s.pack_factor)),
      discount: "0.00",
      icl_amount: "0.00",
      line_total: money(total),
      suggestions: s.suggestions ?? [],
      low_confidence: s.low_confidence ?? [],
      cost_alert: s.cost_alert ?? null,
    };
  });
}

/** Llena el documento con lo «leído» de la factura. */
function fillRead(stored: Stored) {
  const fromXml = stored.doc.source === "XML";
  const lines = sampleLines(fromXml);
  const subtotal = lines.reduce((sum, l) => {
    const realQty = l.low_confidence.includes("qty") ? 2 : Number(l.qty);
    return sum + realQty * Number(l.unit_cost);
  }, 0);
  const total = lines.reduce((sum, l) => sum + Number(l.line_total), 0);
  const linesSum = lines.reduce((sum, l) => sum + Number(l.qty) * Number(l.unit_cost) * (1 + Number(l.tax_rate) / 100), 0);

  // La foto trae al proveedor de siempre; el XML, a uno que todavía no está en Nexa.
  const known = mockSuppliers.find((s) => s.id === "20000000-0000-4000-8000-000000000003");
  const d = stored.doc;
  d.status = "POR_REVISAR";
  if (fromXml || !known) {
    d.supplier_id = null;
    d.supplier_name = "Distribuidora Costa Norte S.A.S.";
    d.supplier_name_raw = "DISTRIBUIDORA COSTA NORTE S.A.S.";
    d.supplier_nit = "900.555.321-7";
    d.cufe = "a7f3c9e2b1d84f60b5e7c2a9d0f1e3b4c5d6e7f8a9b0c1d2e3f4a5b6c7d8e9f0a1b2c3d4e5f6a7b8c9d0e1f2";
    d.invoice_number = "FECN-20418";
  } else {
    d.supplier_id = known.id;
    d.supplier_name = known.name;
    d.supplier_name_raw = "LICORES DEL CARIBE";
    d.supplier_nit = known.tax_id;
    d.invoice_number = "LC-58731";
  }
  d.issue_date = today();
  d.subtotal = money(subtotal);
  d.tax_total = money(total - subtotal);
  d.total = money(total);
  d.lines = lines;
  d.line_count = lines.length;
  d.checks = {
    lines_sum: money(linesSum),
    totals_match: Math.abs(linesSum - total) <= 100,
    nit_valid: true,
    date_ok: true,
    duplicate_purchase_id: null,
  };
  d.warnings = fromXml ? [] : ["Revisa la cantidad de Coca-Cola: se leyó con dudas."];
}

/** Aplica el paso del tiempo (lectura de 3 s y el límite de 3 min). */
function advance(stored: Stored) {
  const d = stored.doc;
  if (d.status !== "PROCESANDO") return;
  if (Date.now() - stored.readingSince < READ_MS) return;
  if (stored.failOnce) {
    stored.failOnce = false;
    d.status = "FALLIDO";
    d.error = "No se pudo leer la foto: salió borrosa. Tomala de nuevo con buena luz o prueba otra vez.";
    return;
  }
  fillRead(stored);
}

/** Copia para el usuario actual: sin costos si no tiene costs:read. */
function view(stored: Stored): SupplierDocumentDetail {
  const d = structuredClone(stored.doc);
  d.can_see_costs = canSeeCosts();
  if (!d.can_see_costs) {
    d.total = null;
    d.subtotal = null;
    d.tax_total = null;
    d.checks.lines_sum = null;
    d.lines = d.lines.map((l) => ({ ...l, unit_cost: null, discount: null, line_total: null, cost_alert: null }));
  }
  return d;
}

function summary(stored: Stored): SupplierDocumentSummary {
  const d = view(stored);
  return {
    id: d.id,
    status: d.status,
    source: d.source,
    supplier_id: d.supplier_id,
    supplier_name: d.supplier_name,
    invoice_number: d.invoice_number,
    issue_date: d.issue_date,
    total: d.total,
    line_count: d.line_count,
    purchase_id: d.purchase_id,
    error: d.error,
    created_at: d.created_at,
    duplicate_of: d.duplicate_of,
  };
}

function find(id: string): Stored {
  const stored = docs.get(id);
  if (!stored) throw new ApiError(404, "not found");
  advance(stored);
  return stored;
}

export async function mockSupplierDocumentCreate(
  body: CreateSupplierDocumentRequest,
): Promise<SupplierDocumentSummary> {
  const existing = docs.get(body.id);
  if (existing) return summary(existing);

  if (body.files.length < 1 || body.files.length > 6) {
    throw new ApiError(422, "Sube de 1 a 6 archivos.", "archivo_muy_grande");
  }
  let totalBytes = 0;
  for (const f of body.files) {
    if (!ALLOWED_MIME.includes(f.mime)) throw new ApiError(415, "unsupported", "archivo_no_soportado");
    const bytes = Math.floor((f.data_base64.length * 3) / 4);
    if (bytes > 8 * 1024 * 1024) throw new ApiError(413, "too large", "archivo_muy_grande");
    totalBytes += bytes;
  }
  if (totalBytes > 20 * 1024 * 1024) throw new ApiError(413, "too large", "archivo_muy_grande");

  // Huella del primer archivo (el backend usa sha256; aquí basta con tamaño y extremos).
  const first = body.files[0];
  const fingerprint = `${first.data_base64.length}:${first.data_base64.slice(0, 64)}:${first.data_base64.slice(-64)}`;
  const dup = [...docs.values()].find((s) => s.fingerprint === fingerprint && s.doc.status !== "DESCARTADO");
  if (dup) {
    advance(dup);
    dup.doc.duplicate_of = dup.doc.id;
    return summary(dup);
  }

  const isXml = body.files.some((f) => f.mime.includes("xml") || f.mime === "application/zip");
  const isPdf = body.files.some((f) => f.mime === "application/pdf");
  const doc: SupplierDocumentDetail = {
    id: body.id,
    status: "PROCESANDO",
    source: isXml ? "XML" : isPdf ? "PDF" : "FOTO",
    supplier_id: null,
    supplier_name: null,
    invoice_number: null,
    issue_date: null,
    total: null,
    line_count: 0,
    purchase_id: null,
    error: null,
    created_at: new Date().toISOString(),
    duplicate_of: null,
    branch_id: body.branch_id,
    cufe: null,
    supplier_nit: null,
    supplier_name_raw: null,
    subtotal: null,
    tax_total: null,
    pages: body.files.length,
    warnings: [],
    checks: { lines_sum: null, totals_match: null, nit_valid: null, date_ok: null, duplicate_purchase_id: null },
    lines: [],
    can_see_costs: false,
  };
  const stored: Stored = {
    doc,
    files: body.files,
    readingSince: Date.now(),
    failOnce: !isXml && body.files.some((f) => /falla/i.test(f.name)),
    fingerprint,
  };
  docs.set(doc.id, stored);
  if (isXml) fillRead(stored);
  return summary(stored);
}

export async function mockSupplierDocumentList(status?: SupplierDocumentStatus): Promise<{
  items: SupplierDocumentSummary[];
}> {
  const items = [...docs.values()]
    .map((s) => {
      advance(s);
      return summary(s);
    })
    .filter((s) => !status || s.status === status)
    .sort((a, b) => b.created_at.localeCompare(a.created_at))
    .slice(0, 50);
  return { items };
}

export async function mockSupplierDocumentGet(id: string): Promise<SupplierDocumentDetail> {
  return view(find(id));
}

export async function mockSupplierDocumentFile(id: string, page: number): Promise<Blob> {
  const stored = find(id);
  const file = stored.files[page - 1];
  if (!file) throw new ApiError(404, "not found");
  const bin = atob(file.data_base64);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i);
  return new Blob([bytes], { type: file.mime });
}

export async function mockSupplierDocumentRetry(id: string): Promise<SupplierDocumentDetail> {
  const stored = find(id);
  if (stored.doc.status !== "FALLIDO") throw new ApiError(409, "estado invalido", "estado_invalido");
  stored.doc.status = "PROCESANDO";
  stored.doc.error = null;
  stored.readingSince = Date.now();
  return view(stored);
}

export async function mockSupplierDocumentDiscard(id: string): Promise<SupplierDocumentDetail> {
  const stored = find(id);
  if (stored.doc.status !== "POR_REVISAR" && stored.doc.status !== "FALLIDO") {
    throw new ApiError(409, "estado invalido", "estado_invalido");
  }
  stored.doc.status = "DESCARTADO";
  return view(stored);
}

export async function mockSupplierDocumentConfirm(
  id: string,
  body: ConfirmSupplierDocumentRequest,
): Promise<ConfirmSupplierDocumentResponse> {
  const stored = find(id);
  const d = stored.doc;
  if (d.status === "CONFIRMADO") throw new ApiError(409, "ya confirmado", "documento_ya_confirmado");
  if (d.status !== "POR_REVISAR") throw new ApiError(409, "estado invalido", "estado_invalido");
  if (body.lines.length === 0) throw new ApiError(422, "sin lineas", "linea_sin_producto");
  for (const l of body.lines) {
    if (!l.product_id && !l.new_product) throw new ApiError(422, "linea sin producto", "linea_sin_producto");
  }

  let supplierId: string;
  if ("supplier_id" in body.supplier) {
    supplierId = body.supplier.supplier_id;
  } else {
    const s = await mockSupplierCreate({
      name: body.supplier.new.name,
      tax_id: body.supplier.new.nit,
      person_type: body.supplier.new.person_type,
    });
    supplierId = s.id;
  }

  if (
    d.invoice_number &&
    mockPurchases.some(
      (p) => p.supplier_id === supplierId && p.document_number === d.invoice_number && p.status !== "ANULADA",
    )
  ) {
    throw new ApiError(409, "factura duplicada", "factura_duplicada");
  }

  const costs = canSeeCosts();
  const items = body.lines.map((l) => {
    const original = d.lines.find((x) => x.id === l.line_id);
    const packCost = Number((costs ? l.unit_cost : null) ?? original?.unit_cost ?? 0);
    const pack = Math.max(1, Number(l.pack_factor) || 1);
    let pid = l.product_id ?? null;
    if (!pid && l.new_product) {
      pid = crypto.randomUUID();
      mockAddProduct({
        product_id: pid,
        name: l.new_product.name,
        price: l.new_product.sale_price ?? "0",
        cost_price: money(packCost / pack),
        barcode: l.new_product.barcode ?? null,
      });
    }
    return {
      product_id: pid as string,
      qty: (Number(l.qty) * pack).toFixed(4),
      unit_cost: money(packCost / pack),
    };
  });

  const purchase = await mockPurchaseCreate({
    id: body.id,
    branch_id: d.branch_id,
    supplier_id: supplierId,
    document_number: d.invoice_number,
    supplier_invoice_date: d.issue_date,
    notes: "Recibida con factura",
    items,
  });
  if (purchase.status !== "RECIBIDA") await mockPurchaseReceive(purchase.id);

  const supplier = mockSuppliers.find((s) => s.id === supplierId);
  d.status = "CONFIRMADO";
  d.purchase_id = purchase.id;
  d.supplier_id = supplierId;
  d.supplier_name = supplier?.name ?? d.supplier_name;

  const units = items.reduce((sum, it) => sum + Number(it.qty), 0);
  return {
    purchase_id: purchase.id,
    products_count: new Set(items.map((it) => it.product_id)).size,
    units_received: units.toFixed(4),
    document: view(stored),
  };
}
