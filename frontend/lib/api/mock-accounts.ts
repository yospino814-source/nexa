// Mock de cuentas abiertas y mesas para el modo demo (M23).

import { ApiError } from "./client";
import { MOCK_BRANCH_ID, mockCatalog, getMockRole } from "./mock";
import type {
  AccountDetail,
  AccountStatus,
  AccountSummary,
  CheckoutResponse,
  SalePaymentInput,
  TableInfo,
} from "./types";

export const mockTablesData: TableInfo[] = [
  { id: "tbl-1", code: "1", status: "LIBRE", account_id: null, zone: "Salón", seats: 4 },
  { id: "tbl-2", code: "2", status: "OCUPADA", account_id: "acc-mesa-2", zone: "Salón", seats: 4 },
  { id: "tbl-3", code: "3", status: "LIBRE", account_id: null, zone: "Salón", seats: 4 },
  { id: "tbl-4", code: "4", status: "LIBRE", account_id: null, zone: "Salón", seats: 6 },
  { id: "tbl-5", code: "5", status: "LIBRE", account_id: null, zone: "Salón", seats: 2 },
  { id: "tbl-6", code: "6", status: "LIBRE", account_id: null, zone: "Terraza", seats: 4 },
  { id: "tbl-7", code: "7", status: "LIBRE", account_id: null, zone: "Terraza", seats: 4 },
  { id: "tbl-8", code: "8", status: "LIBRE", account_id: null, zone: "Privado", seats: 8 },
];

export const mockZonesData: string[] = ["Salón", "Terraza", "Privado"];

export const mockAccountsData: AccountDetail[] = [
  {
    id: "acc-mesa-2",
    branch_id: MOCK_BRANCH_ID,
    table_id: "tbl-2",
    table_code: "2",
    account_name: null,
    status: "ABIERTA",
    opened_by: "u8888888-8888-4888-8888-888888888888",
    opened_by_name: "Camilo Torres",
    opened_at: new Date(Date.now() - 45 * 60 * 1000).toISOString(),
    collected_by_name: null,
    reported_by_name: null,
    unpaid_reason: null,
    total: "80000.00",
    lines: [
      {
        id: "line-1",
        product_id: mockCatalog[0].product_id, // Aguardiente Antioqueño 750 ml (38.000)
        product_name: mockCatalog[0].name,
        qty: "1.0000",
        notes: null,
        added_by: "u8888888-8888-4888-8888-888888888888",
        added_by_name: "Camilo Torres",
        added_at: new Date(Date.now() - 40 * 60 * 1000).toISOString(),
      },
      {
        id: "line-2",
        product_id: mockCatalog[2].product_id, // Ron Medellín 3 años 750 ml (42.000)
        product_name: mockCatalog[2].name,
        qty: "1.0000",
        notes: null,
        added_by: "u8888888-8888-4888-8888-888888888888",
        added_by_name: "Camilo Torres",
        added_at: new Date(Date.now() - 30 * 60 * 1000).toISOString(),
      },
    ],
  },
  {
    id: "acc-don-pedro",
    branch_id: MOCK_BRANCH_ID,
    table_id: null,
    table_code: null,
    account_name: "Don Pedro",
    status: "ABIERTA",
    opened_by: "u3333333-3333-4333-8333-333333333333",
    opened_by_name: "Juan Pablo Montoya",
    opened_at: new Date(Date.now() - 20 * 60 * 1000).toISOString(),
    collected_by_name: null,
    reported_by_name: null,
    unpaid_reason: null,
    total: "35000.00",
    lines: [
      {
        id: "line-3",
        product_id: mockCatalog[8].product_id, // Six pack Águila (17.500)
        product_name: mockCatalog[8].name,
        qty: "2.0000",
        notes: null,
        added_by: "u3333333-3333-4333-8333-333333333333",
        added_by_name: "Juan Pablo Montoya",
        added_at: new Date(Date.now() - 15 * 60 * 1000).toISOString(),
      },
    ],
  },
];

function recalculateTotal(acc: AccountDetail) {
  let sum = 0;
  for (const line of acc.lines) {
    const prod = mockCatalog.find((p) => p.product_id === line.product_id);
    const price = prod ? Number(prod.price) : 0;
    sum += price * Number(line.qty);
  }
  acc.total = sum.toFixed(2);
}

export async function mockListTables(branchId: string): Promise<TableInfo[]> {
  void branchId;
  return structuredClone(mockTablesData);
}

export async function mockCreateTable(
  branchId: string,
  code: string,
  opts: { zone?: string; seats?: number } = {},
): Promise<TableInfo> {
  const trimmed = code.trim();
  if (!trimmed || trimmed.length > 20) {
    throw new ApiError(422, "El código de mesa debe tener entre 1 y 20 caracteres.", "VALIDATION");
  }
  if (mockTablesData.some((t) => t.code.toLowerCase() === trimmed.toLowerCase())) {
    throw new ApiError(409, "Esa mesa ya existe.");
  }
  const newTable: TableInfo = {
    id: `tbl-${Date.now()}`,
    code: trimmed,
    status: "LIBRE",
    account_id: null,
    zone: opts.zone ?? mockZonesData[0],
    seats: opts.seats ?? 4,
  };
  mockTablesData.push(newTable);
  return structuredClone(newTable);
}

export async function mockUpdateTable(id: string, patch: { seats?: number; zone?: string }): Promise<TableInfo> {
  const table = mockTablesData.find((t) => t.id === id);
  if (!table) throw new ApiError(404, "No encontramos esa mesa.");
  if (patch.seats !== undefined) {
    if (patch.seats < 1 || patch.seats > 30) throw new ApiError(422, "Una mesa tiene entre 1 y 30 puestos.", "VALIDATION");
    table.seats = patch.seats;
  }
  if (patch.zone !== undefined) table.zone = patch.zone;
  return structuredClone(table);
}

export async function mockRemoveTable(id: string): Promise<void> {
  const index = mockTablesData.findIndex((t) => t.id === id);
  if (index < 0) throw new ApiError(404, "No encontramos esa mesa.");
  if (mockTablesData[index].status === "OCUPADA") {
    throw new ApiError(409, "Una mesa con cuenta abierta no se puede quitar hasta que se cobre o se transfiera.");
  }
  mockTablesData.splice(index, 1);
}

export async function mockListZones(): Promise<string[]> {
  return [...mockZonesData];
}

export async function mockRemoveZone(name: string): Promise<string[]> {
  const index = mockZonesData.findIndex((z) => z === name);
  if (index < 0) throw new ApiError(404, "No encontramos esa zona.");
  if (mockZonesData.length <= 1) throw new ApiError(409, "Tiene que quedar al menos una zona.");
  if (mockTablesData.some((t) => (t.zone?.trim() || "Salón") === name)) {
    throw new ApiError(409, `La zona ${name} todavía tiene mesas. Quitalas primero.`);
  }
  mockZonesData.splice(index, 1);
  return [...mockZonesData];
}

export async function mockCreateZone(name: string): Promise<string[]> {
  const trimmed = name.trim();
  if (!trimmed || trimmed.length > 30) throw new ApiError(422, "El nombre de la zona debe tener entre 1 y 30 caracteres.", "VALIDATION");
  if (mockZonesData.some((z) => z.toLowerCase() === trimmed.toLowerCase())) throw new ApiError(409, "Esa zona ya existe.");
  mockZonesData.push(trimmed);
  return [...mockZonesData];
}

export async function mockListAccounts(branchId: string, status?: AccountStatus): Promise<AccountSummary[]> {
  let list = mockAccountsData;
  if (status) {
    list = list.filter((a) => a.status === status);
  } else {
    list = list.filter((a) => a.status === "ABIERTA" || a.status === "NO_PAGO");
  }
  return structuredClone(list);
}

export async function mockGetAccount(id: string): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === id);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  return structuredClone(acc);
}

export async function mockOpenAccount(body: {
  id: string;
  branch_id: string;
  table_id?: string | null;
  account_name?: string | null;
  customer_id?: string | null;
}): Promise<AccountDetail> {
  const existing = mockAccountsData.find((a) => a.id === body.id);
  if (existing) {
    if (
      existing.branch_id === body.branch_id &&
      existing.table_id === (body.table_id ?? null) &&
      existing.account_name === (body.account_name ?? null)
    ) {
      return structuredClone(existing);
    }
    throw new ApiError(409, "Ese id ya se usó con otros datos.", "ACCOUNT_ID_REUSED");
  }

  const name = body.account_name?.trim() || null;
  if (!body.table_id && !name) {
    throw new ApiError(422, "Poné el número de mesa o un nombre para la cuenta.", "ACCOUNT_NEEDS_TARGET");
  }
  if (name && name.length > 60) {
    throw new ApiError(422, "El nombre tiene hasta 60 letras.", "ACCOUNT_NAME_INVALID");
  }

  let tableCode: string | null = null;
  if (body.table_id) {
    const table = mockTablesData.find((t) => t.id === body.table_id);
    if (!table) throw new ApiError(404, "Mesa no encontrada.");
    if (table.status !== "LIBRE") {
      throw new ApiError(409, "Esa mesa ya tiene una cuenta abierta.", "TABLE_BUSY");
    }
    table.status = "OCUPADA";
    table.account_id = body.id;
    tableCode = table.code;
  }

  const role = getMockRole();
  const userName = role === "MESERO" ? "Camilo Torres" : role === "CAJERO" ? "Juan Pablo Montoya" : "Carlos M.";

  const newAcc: AccountDetail = {
    id: body.id,
    branch_id: body.branch_id,
    table_id: body.table_id ?? null,
    table_code: tableCode,
    account_name: name,
    status: "ABIERTA",
    opened_by: "u-mock-current",
    opened_by_name: userName,
    opened_at: new Date().toISOString(),
    collected_by_name: null,
    reported_by_name: null,
    unpaid_reason: null,
    total: "0.00",
    lines: [],
  };

  mockAccountsData.unshift(newAcc);
  return structuredClone(newAcc);
}

export async function mockAddAccountLine(
  accountId: string,
  body: { id: string; product_id: string; qty: string; notes?: string | null },
): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status !== "ABIERTA") {
    throw new ApiError(409, "Esta cuenta ya no está abierta.", "ACCOUNT_NOT_OPEN");
  }
  const qty = Number(body.qty);
  if (!qty || qty <= 0) {
    throw new ApiError(422, "qty must be > 0", "VALIDATION");
  }

  const existingLine = acc.lines.find((l) => l.id === body.id);
  if (existingLine) {
    return structuredClone(acc);
  }

  const product = mockCatalog.find((p) => p.product_id === body.product_id);
  if (!product) throw new ApiError(422, "Producto no disponible en la sucursal.");

  const role = getMockRole();
  const userName = role === "MESERO" ? "Camilo Torres" : role === "CAJERO" ? "Juan Pablo Montoya" : "Carlos M.";

  acc.lines.push({
    id: body.id,
    product_id: body.product_id,
    product_name: product.name,
    qty: Number(body.qty).toFixed(4),
    notes: body.notes?.trim() || null,
    added_by: "u-mock-current",
    added_by_name: userName,
    added_at: new Date().toISOString(),
  });

  recalculateTotal(acc);
  return structuredClone(acc);
}

export async function mockRemoveAccountLine(accountId: string, lineId: string): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status !== "ABIERTA") {
    throw new ApiError(409, "Esta cuenta ya no está abierta.", "ACCOUNT_NOT_OPEN");
  }

  const idx = acc.lines.findIndex((l) => l.id === lineId);
  if (idx < 0) throw new ApiError(404, "Línea no encontrada.");

  acc.lines.splice(idx, 1);
  recalculateTotal(acc);
  return structuredClone(acc);
}

export async function mockPayAccount(
  accountId: string,
  body: { payments: SalePaymentInput[]; tip_amount?: string | null; coupon_code?: string | null },
): Promise<CheckoutResponse> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status === "COBRADA") {
    // reintento idempotente
  } else if (acc.status !== "ABIERTA") {
    throw new ApiError(409, "Esta cuenta ya no está abierta.", "ACCOUNT_NOT_OPEN");
  }
  if (acc.lines.length === 0) {
    throw new ApiError(422, "La cuenta no tiene productos.", "ACCOUNT_EMPTY");
  }

  const role = getMockRole();
  const userName = role === "MESERO" ? "Camilo Torres" : role === "CAJERO" ? "Juan Pablo Montoya" : "Carlos M.";

  acc.status = "COBRADA";
  acc.collected_by_name = userName;

  if (acc.table_id) {
    const table = mockTablesData.find((t) => t.id === acc.table_id);
    if (table) {
      table.status = "LIBRE";
      table.account_id = null;
    }
  }

  const receiptNumber = `POS-${String(Math.floor(Math.random() * 900000) + 100000)}`;
  const totalNum = Number(acc.total);

  const response: CheckoutResponse = {
    order: {
      id: acc.id,
      sale_type: acc.table_id ? "MESA" : "MOSTRADOR",
      status: "COBRADA",
      table_id: acc.table_id,
      branch_id: acc.branch_id,
      waiter_id: acc.opened_by,
      customer_id: null,
      customer_alias: null,
      customer_name: null,
      subtotal: totalNum.toFixed(2),
      discount_total: "0.00",
      inc_amount: "0.00",
      tip_amount: body.tip_amount ?? "0.00",
      total_amount: totalNum.toFixed(2),
    },
    items: acc.lines.map((l) => {
      const product = mockCatalog.find((p) => p.product_id === l.product_id);
      const unitPrice = Number(product?.price ?? 0);
      const lineTotal = (unitPrice * Number(l.qty)).toFixed(2);
      return {
        id: crypto.randomUUID(),
        product_id: l.product_id,
        custom_name: null,
        name: l.product_name,
        tier_id: null,
        units_per_package: "1",
        qty: l.qty,
        unit_price: unitPrice.toFixed(2),
        gross: lineTotal,
        discount_amount: "0.00",
        tax_rate: "0.00",
        tax_amount: "0.00",
        line_total: lineTotal,
        station_id: null,
        status_id: null,
      };
    }),
    payments: body.payments.map((p) => ({
      id: crypto.randomUUID(),
      method: p.method,
      amount: p.amount,
      tendered: p.amount,
      reference: p.reference ?? null,
    })),
    receipt_number: receiptNumber,
    change_due: "0.00",
    fiscal_status: "PENDIENTE",
  };

  return structuredClone(response);
}

export async function mockReportUnpaid(accountId: string, reason: string): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status !== "ABIERTA") {
    throw new ApiError(409, "Esta cuenta ya no está abierta.", "ACCOUNT_NOT_OPEN");
  }

  const trimmed = reason.trim();
  if (trimmed.length < 3 || trimmed.length > 200) {
    throw new ApiError(422, "Escribí qué pasó (mínimo 3 letras).", "ACCOUNT_REASON_REQUIRED");
  }

  const role = getMockRole();
  const userName = role === "MESERO" ? "Camilo Torres" : role === "CAJERO" ? "Juan Pablo Montoya" : "Carlos M.";

  acc.status = "NO_PAGO";
  acc.reported_by_name = userName;
  acc.unpaid_reason = trimmed;

  return structuredClone(acc);
}

export async function mockResolveAccount(
  accountId: string,
  body: { decision: "REABRIR" | "CORTESIA" | "PERDIDA"; note: string },
): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status !== "NO_PAGO") {
    throw new ApiError(409, "Esta cuenta no está reportada como no pagada.", "ACCOUNT_NOT_REPORTED");
  }

  const note = body.note.trim();
  if (note.length < 3 || note.length > 200) {
    throw new ApiError(422, "Escribí el motivo de tu decisión.", "ACCOUNT_NOTE_REQUIRED");
  }

  const role = getMockRole();
  const userName = role === "MESERO" ? "Camilo Torres" : role === "CAJERO" ? "Juan Pablo Montoya" : "Carlos M.";

  if (acc.reported_by_name === userName && role !== "DUENO") {
    throw new ApiError(403, "Quien reportó la cuenta no puede decidir sobre ella.", "ACCOUNT_SELF_RESOLVE");
  }

  if (body.decision === "REABRIR") {
    acc.status = "ABIERTA";
  } else {
    acc.status = body.decision;
    if (acc.table_id) {
      const table = mockTablesData.find((t) => t.id === acc.table_id);
      if (table) {
        table.status = "LIBRE";
        table.account_id = null;
      }
    }
  }

  return structuredClone(acc);
}

export async function mockCancelAccount(accountId: string): Promise<AccountDetail> {
  const acc = mockAccountsData.find((a) => a.id === accountId);
  if (!acc) throw new ApiError(404, "Cuenta no encontrada.");
  if (acc.status !== "ABIERTA") {
    throw new ApiError(409, "Esta cuenta ya no está abierta.", "ACCOUNT_NOT_OPEN");
  }

  acc.status = "ANULADA";
  if (acc.table_id) {
    const table = mockTablesData.find((t) => t.id === acc.table_id);
    if (table) {
      table.status = "LIBRE";
      table.account_id = null;
    }
  }

  return structuredClone(acc);
}
