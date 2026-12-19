import type {
  AuditEntry,
  AuditFilter,
  BranchItem,
  BranchSettings,
  BusinessInfo,
  CreateBranchInput,
  Invitation,
  InviteUserInput,
  LoginAttemptInput,
  Permission,
  PinAuthorization,
  Role,
  RolePermissionItem,
  RolePermissionsResponse,
  SetPinInput,
  TenantUser,
  UpdateBranchInput,
  UpdateBusinessInput,
  UpdateRolePermissionsInput,
  Uuid,
} from "./types";
import { ApiError } from "./client";
import { nitDv } from "../nit";

export const MOCK_BRANCH_ID: Uuid = "00000000-0000-4000-8000-000000000001";
const BRANCH_CENTRO = MOCK_BRANCH_ID;
const BRANCH_CALLE15 = "a0eebc99-9c0b-4ef8-bb6d-6bb9bd380a12";

export const mockBranchesList = [
  { id: BRANCH_CENTRO, name: "Sede Centro", code: "SC", city: "Riohacha", activeTypes: ["Tienda", "Tienda virtual"], userCount: 3 },
  { id: BRANCH_CALLE15, name: "Sede Calle 15", code: "S15", city: "Riohacha", activeTypes: ["Tienda"], userCount: 2 },
];

export const mockBusinessInfo = {
  commercial_name: "Licorera La 15",
  legal_name: "Licorera La 15 S.A.S.",
  tax_id: "901.234.567-8",
  phone: "+57 (605) 727-4455",
  email: "administracion@licorerala15.co",
  address: "Calle 15 #7-40, Riohacha, La Guajira",
  iva_responsible: true as boolean | null,
};

const mockUsersData: TenantUser[] = [
  {
    id: "u1111111-1111-4111-8111-111111111111",
    email: "carlos@licorerala15.co",
    full_name: "Carlos Restrepo",
    role: "DUENO",
    branches: [
      { id: BRANCH_CENTRO, name: "Sede Centro" },
      { id: BRANCH_CALLE15, name: "Sede Calle 15" },
    ],
    active: true,
    created_at: "2026-01-10T08:00:00Z",
  },
  {
    id: "u2222222-2222-4222-8222-222222222222",
    email: "camila@licorerala15.co",
    full_name: "Maria Camila Gómez",
    role: "ADMIN_CAJA",
    branches: [{ id: BRANCH_CENTRO, name: "Sede Centro" }],
    active: true,
    created_at: "2026-01-15T09:30:00Z",
  },
  {
    id: "u3333333-3333-4333-8333-333333333333",
    email: "juanp@licorerala15.co",
    full_name: "Juan Pablo Montoya",
    role: "CAJERO",
    branches: [{ id: BRANCH_CENTRO, name: "Sede Centro" }],
    active: true,
    created_at: "2026-02-01T10:00:00Z",
  },
  {
    id: "u4444444-4444-4444-8444-444444444444",
    email: "diana@licorerala15.co",
    full_name: "Diana Marcela Uribe",
    role: "CAJERO",
    branches: [{ id: BRANCH_CALLE15, name: "Sede Calle 15" }],
    active: true,
    created_at: "2026-02-05T11:15:00Z",
  },
  {
    id: "u7777777-7777-4777-8777-777777777777",
    email: "jhon@licorerala15.co",
    full_name: "Jhon Jairo Moreno",
    role: "BODEGA",
    branches: [
      { id: BRANCH_CENTRO, name: "Sede Centro" },
      { id: BRANCH_CALLE15, name: "Sede Calle 15" },
    ],
    active: true,
    created_at: "2026-02-15T08:30:00Z",
  },
  {
    id: "u8888888-8888-4888-8888-888888888888",
    email: "camilo@licorerala15.co",
    full_name: "Camilo Torres",
    role: "MESERO",
    branches: [{ id: BRANCH_CENTRO, name: "Sede Centro" }],
    active: true,
    created_at: "2026-03-01T12:00:00Z",
  },
];

const mockInvitationsData: Invitation[] = [
  {
    id: "i1111111-1111-4111-8111-111111111111",
    email: "stella.duque@gmail.com",
    full_name: "Stella Duque",
    role: "CAJERO",
    branch_id: BRANCH_CENTRO,
    branch_name: "Sede Centro",
    status: "PENDIENTE",
    created_at: "2026-03-01T16:20:00Z",
  },
];

export const PERMISSION_CATALOG: Permission[] = [
  { code: "pos:sell", module: "pos", description: "Vender en mostrador" },
  { code: "pos:order", module: "pos", description: "Tomar pedidos y comandas de mesa" },
  { code: "pos:kitchen", module: "pos", description: "Ver y preparar pedidos en pantalla de cocina" },
  { code: "pos:price_override", module: "pos", description: "Modificar precio en venta" },
  { code: "pos:discount", module: "pos", description: "Aplicar descuento en venta" },
  { code: "pos:collect_open", module: "pos", description: "Cobrar cuentas abiertas de mesas o de clientes" },
  { code: "pos:resolve_unpaid", module: "pos", description: "Decidir qué hacer con una cuenta que el cliente no pagó" },
  { code: "pos:custom_item", module: "pos", description: "Agregar producto libre o no catalogado" },
  { code: "pos:refund", module: "pos", description: "Autorizar devoluciones o notas crédito" },
  { code: "cash:open", module: "cash", description: "Abrir turno de caja" },
  { code: "cash:close", module: "cash", description: "Cerrar turno de caja y hacer arqueo" },
  { code: "cash:movement", module: "cash", description: "Registrar ingresos o retiros de efectivo" },
  { code: "cash:history", module: "cash", description: "Ver historial y auditoría de turnos de caja" },
  { code: "inventory:read", module: "inventory", description: "Consultar existencias y kardex" },
  { code: "inventory:adjust", module: "inventory", description: "Realizar ajustes y conteos de stock" },
  { code: "inventory:adjust_approve", module: "inventory", description: "Aprobar ajustes de stock elevados" },
  { code: "inventory:transfer", module: "inventory", description: "Trasladar mercancía entre sucursales" },
  { code: "purchases:create", module: "purchases", description: "Crear órdenes de compra a proveedores" },
  { code: "purchases:approve", module: "purchases", description: "Aprobar facturas de compra" },
  { code: "purchases:receive", module: "purchases", description: "Recibir mercancía en almacén e ingresar al kardex" },
  { code: "purchases:pay", module: "purchases", description: "Registrar pagos y egresos a proveedores" },
  { code: "customers:read", module: "customers", description: "Consultar directorio de clientes y saldos" },
  { code: "customers:write", module: "customers", description: "Crear y editar fichas de clientes" },
  { code: "credit:sell", module: "credit", description: "Vender a crédito (fiado) según cupo" },
  { code: "credit:collect", module: "credit", description: "Cobrar abonos de cartera y cuotas" },
  { code: "credit:write_off", module: "credit", description: "Castigar o condonar cartera vencida" },
  { code: "reports:read", module: "reports", description: "Ver reportes gerenciales y de ventas" },
  { code: "settings:write", module: "settings", description: "Modificar ajustes del negocio y sucursales" },
  { code: "users:manage", module: "users", description: "Invitar usuarios y administrar roles" },
  { code: "cash:see_expected", module: "cash", description: "Ver el efectivo esperado y la diferencia al cerrar caja" },
  { code: "costs:read", module: "reports", description: "Ver costos de compra y costo de ventas" },
  { code: "margins:read", module: "reports", description: "Ver márgenes y utilidad" },
  { code: "promotions:propose", module: "pos", description: "Crear y editar promociones en borrador" },
  { code: "promotions:approve", module: "pos", description: "Activar y pausar promociones" },
];

const CAJERO_BASE = [
  "inventory:read",
  "pos:order",
  "pos:sell",
  "cash:movement",
  "cash:open",
  "cash:close",
  "cash:history",
  "customers:read",
  "customers:write",
  "credit:collect",
  "credit:sell",
  "purchases:receive",
  "pos:collect_open",
];

export const BASE_ROLE_PERMISSIONS: Record<Role, string[]> = {
  DUENO: PERMISSION_CATALOG.map((p) => p.code),
  ADMIN_CAJA: PERMISSION_CATALOG.map((p) => p.code).filter(
    (c) =>
      c !== "settings:write" &&
      c !== "users:manage" &&
      c !== "costs:read" &&
      c !== "margins:read" &&
      c !== "pos:discount" &&
      c !== "promotions:approve"
  ),
  CAJERO: [...CAJERO_BASE],
  MESERO: ["inventory:read", "pos:order", "pos:collect_open", "customers:read"],
  COCINA: ["inventory:read", "pos:kitchen"],
  SUPERVISOR: [
    "inventory:read",
    "pos:order",
    "pos:sell",
    "pos:collect_open",
    "pos:custom_item",
    "cash:movement",
    "cash:open",
    "cash:close",
    "cash:history",
    "cash:see_expected",
    "customers:read",
    "customers:write",
    "credit:collect",
    "credit:sell",
    "credit:override",
    "pos:refund",
    "inventory:adjust",
    "inventory:adjust_approve",
    "promotions:propose",
    "reports:read",
    "purchases:receive",
  ],
  BODEGA: [
    "inventory:read",
    "inventory:adjust",
    "inventory:transfer",
    "purchases:receive",
  ],
  DOMICILIARIO: ["delivery:courier"],
  REPARTIDOR: ["pos:sell", "inventory:read"],
};

export function mockHasPermission(role: Role, code: string): boolean {
  if (role === "DUENO") return true;
  return BASE_ROLE_PERMISSIONS[role]?.includes(code) ?? false;
}

// Almacén de overrides en memoria para el modo mock
const mockRoleOverrides = new Map<Role, Map<string, boolean>>();

const mockBranchSettings: Record<string, BranchSettings> = {
  [BRANCH_CENTRO]: {
    pos: {
      allow_price_override: false,
      max_discount_pct: 15,
      refund_requires_approval: true,
      allow_anonymous_sales: true,
      auto_print: true,
    },
    cash: {
      require_session: true,
      close_tolerance: "0.00",
      blind_close: true,
    },
    inventory: {
      allow_negative_stock: false,
      track_raw_materials: true,
      low_stock_default: 5,
      costing: "PROMEDIO",
    },
    tips: {
      enabled: false,
      suggested_pct: [10],
      distribute_evenly: true,
    },
    print: {
      ticket_width_mm: 80,
      header_text: "Licorera La 15 S.A.S.\nNIT: 901.234.567-8\nIVA Régimen Común",
      footer_text: "¡Gracias por su compra!\nConserve esta tirilla para cualquier reclamo o garantía.",
    },
    features: {
      uses_credit: false,
      uses_tables: true,
      business_type: "TIENDA",
      uses_warehouses: true,
      uses_alcohol: true,
    },
  },
};

const mockAuditEntries: AuditEntry[] = [
  {
    id: "a101",
    tenant_id: "t1",
    branch_id: BRANCH_CENTRO,
    user_id: "u3333333-3333-4333-8333-333333333333",
    action: "CIERRE_CAJA",
    entity: "cash_session",
    entity_id: "s-2026-10-31-01",
    details: { counted_cash: "742300.00", expected_cash: "742300.00", diff: "0.00", status: "CUADRADO" },
    ip_address: "192.168.1.102",
    created_at: "2026-10-31T20:30:00Z",
  },
  {
    id: "a102",
    tenant_id: "t1",
    branch_id: BRANCH_CENTRO,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "CAMBIO_AJUSTES",
    entity: "branch_settings",
    entity_id: BRANCH_CENTRO,
    details: { field: "pos.max_discount_pct", before: 10, after: 15 },
    ip_address: "192.168.1.100",
    created_at: "2026-10-31T18:45:00Z",
  },
  {
    id: "a103",
    tenant_id: "t1",
    branch_id: BRANCH_CENTRO,
    user_id: "u7777777-7777-4777-8777-777777777777",
    action: "AJUSTE_INVENTARIO",
    entity: "inventory_movement",
    entity_id: "m-8821",
    details: { product: "Arroz Diana 1kg", delta: "-2.00", reason: "Empaque roto en estantería" },
    ip_address: "192.168.1.108",
    created_at: "2026-10-31T15:20:00Z",
  },
  {
    id: "a104",
    tenant_id: "t1",
    branch_id: BRANCH_CENTRO,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "INVITACION_USUARIO",
    entity: "invitation",
    entity_id: "i1111111-1111-4111-8111-111111111111",
    details: { email: "stella.duque@gmail.com", role: "CAJERO" },
    ip_address: "192.168.1.100",
    created_at: "2026-10-31T11:00:00Z",
  },
  {
    id: "a105",
    tenant_id: "t1",
    branch_id: BRANCH_CENTRO,
    user_id: "u3333333-3333-4333-8333-333333333333",
    action: "APERTURA_CAJA",
    entity: "cash_session",
    entity_id: "s-2026-10-31-01",
    details: { opening_amount: "100000.00" },
    ip_address: "192.168.1.102",
    created_at: "2026-10-31T08:00:00Z",
  },
];

export function mockUsersList(): { users: TenantUser[]; invitations: Invitation[] } {
  return {
    users: structuredClone(mockUsersData),
    invitations: structuredClone(mockInvitationsData),
  };
}

export function mockInviteUser(input: InviteUserInput): Invitation {
  const inv: Invitation = {
    id: "inv-" + Date.now(),
    email: input.email,
    full_name: input.full_name,
    role: input.role,
    branch_id: input.branch_id ?? null,
    branch_name: input.branch_id ? "Sede Centro" : null,
    status: "PENDIENTE",
    created_at: new Date().toISOString(),
  };
  mockInvitationsData.push(inv);
  mockAuditEntries.unshift({
    id: "a-" + Date.now(),
    tenant_id: "t1",
    branch_id: input.branch_id ?? null,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "USUARIO_INVITADO",
    entity: "invitation",
    entity_id: inv.id,
    details: { email: input.email, role: input.role },
    ip_address: "127.0.0.1",
    created_at: new Date().toISOString(),
  });
  return inv;
}

export function mockUpdateUserRole(userId: Uuid, role: Role): TenantUser {
  const user = mockUsersData.find((u) => u.id === userId);
  if (!user) throw new Error("Usuario no encontrado");
  const oldRole = user.role;
  user.role = role;
  mockAuditEntries.unshift({
    id: "a-" + Date.now(),
    tenant_id: "t1",
    branch_id: user.branches[0]?.id ?? null,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "CAMBIO_ROL",
    entity: "users",
    entity_id: userId,
    details: { user: user.full_name, old_role: oldRole, new_role: role },
    ip_address: "127.0.0.1",
    created_at: new Date().toISOString(),
  });
  return structuredClone(user);
}

export function mockUpdateUserStatus(userId: Uuid, active: boolean): TenantUser {
  const user = mockUsersData.find((u) => u.id === userId);
  if (!user) throw new Error("Usuario no encontrado");
  user.active = active;
  mockAuditEntries.unshift({
    id: "a-" + Date.now(),
    tenant_id: "t1",
    branch_id: user.branches[0]?.id ?? null,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: active ? "ACTIVAR_USUARIO" : "DESACTIVAR_USUARIO",
    entity: "users",
    entity_id: userId,
    details: { user: user.full_name, active },
    ip_address: "127.0.0.1",
    created_at: new Date().toISOString(),
  });
  return structuredClone(user);
}

export function mockPermissionsList(): { permissions: Permission[]; roles: Role[] } {
  const roles: Role[] = ["DUENO", "ADMIN_CAJA", "SUPERVISOR", "CAJERO", "BODEGA"];
  return {
    permissions: structuredClone(PERMISSION_CATALOG),
    roles,
  };
}

export function mockRolePermissions(role: Role): RolePermissionsResponse {
  const base = new Set(BASE_ROLE_PERMISSIONS[role] ?? []);
  const overrides = mockRoleOverrides.get(role);

  const items: RolePermissionItem[] = PERMISSION_CATALOG.map((perm) => {
    let allowed = base.has(perm.code);
    let isOverride = false;
    if (overrides && overrides.has(perm.code)) {
      allowed = overrides.get(perm.code)!;
      isOverride = true;
    }
    return {
      code: perm.code,
      module: perm.module,
      description: perm.description,
      allowed,
      is_override: isOverride,
    };
  });

  return {
    role,
    permissions: items,
  };
}

export function mockUpdateRolePermissions(role: Role, input: UpdateRolePermissionsInput): RolePermissionsResponse {
  if (role === "DUENO") {
    throw new Error("No se pueden modificar los permisos del Dueño");
  }
  let roleMap = mockRoleOverrides.get(role);
  if (!roleMap) {
    roleMap = new Map();
    mockRoleOverrides.set(role, roleMap);
  }
  for (const item of input.overrides) {
    roleMap.set(item.permission_code, item.allowed);
  }
  mockAuditEntries.unshift({
    id: "a-" + Date.now(),
    tenant_id: "t1",
    branch_id: null,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "CAMBIO_PERMISOS_ROL",
    entity: "roles",
    entity_id: role,
    details: { role, overrides_count: input.overrides.length },
    ip_address: "127.0.0.1",
    created_at: new Date().toISOString(),
  });
  return mockRolePermissions(role);
}

/** Clave del tipo de negocio elegido en el selector del demo (ver DemoBusinessPick). */
export const DEMO_BUSINESS_KEY = "nexa.demo.business";

export function mockGetSettings(branchId: Uuid): BranchSettings {
  const current = structuredClone(mockBranchSettings[branchId] ?? mockBranchSettings[BRANCH_CENTRO]);
  // El tipo de negocio elegido en el demo sobrevive a recargar la página.
  if (typeof window !== "undefined") {
    try {
      const saved = JSON.parse(localStorage.getItem(DEMO_BUSINESS_KEY) ?? "null");
      if (saved && typeof saved === "object") current.features = { ...current.features, ...saved };
    } catch {
      // Valor dañado: se usan los ajustes de siempre.
    }
  }
  return current;
}

export function mockUpdateSettings(branchId: Uuid, settings: BranchSettings): BranchSettings {
  mockBranchSettings[branchId] = structuredClone(settings);
  mockAuditEntries.unshift({
    id: "a-" + Date.now(),
    tenant_id: "t1",
    branch_id: branchId,
    user_id: "u1111111-1111-4111-8111-111111111111",
    action: "CAMBIO_AJUSTES",
    entity: "branch_settings",
    entity_id: branchId,
    details: { updated_at: new Date().toISOString() },
    ip_address: "127.0.0.1",
    created_at: new Date().toISOString(),
  });
  return structuredClone(settings);
}

export function mockGetAudit(filter?: AuditFilter): AuditEntry[] {
  let list = structuredClone(mockAuditEntries);
  if (filter?.action) {
    list = list.filter((e) => e.action === filter.action);
  }
  if (filter?.user_id) {
    list = list.filter((e) => e.user_id === filter.user_id);
  }
  if (filter?.branch_id) {
    list = list.filter((e) => e.branch_id === filter.branch_id);
  }
  if (filter?.limit) {
    list = list.slice(0, filter.limit);
  }
  return list;
}

interface MockLoginAttempt {
  email: string;
  success: boolean;
  reason?: string;
  at: number;
}

const mockLoginAttempts: MockLoginAttempt[] = [];

export function mockRecordLoginAttempt(input: LoginAttemptInput): { ok: boolean; failed_attempts_in_window: number } {
  const email = input.email.trim().toLowerCase();
  if (!email) {
    throw new ApiError(422, "email is required");
  }
  const now = Date.now();
  const windowStart = now - 15 * 60 * 1000;

  if (typeof input.success === "boolean") {
    mockLoginAttempts.push({
      email,
      success: input.success,
      reason: input.failure_reason,
      at: now,
    });
  }

  const recentFailures = mockLoginAttempts.filter(
    (a) => a.email === email && !a.success && a.at >= windowStart
  ).length;

  if (recentFailures >= 5) {
    throw new ApiError(429, "too many requests: demasiados intentos fallidos en los últimos 15 minutos");
  }

  return { ok: true, failed_attempts_in_window: recentFailures };
}



/**
 * Meseros para el selector de propina (GET /v1/waiters). En el modo demo se
 * listan todos los meseros activos, sin filtrar por sucursal, para que el
 * selector tenga datos en cualquier sucursal de prueba.
 */
export function mockWaiters(): { user_id: string; full_name: string }[] {
  return mockUsersData
    .filter((u) => u.role === "MESERO" && u.active)
    .map((u) => ({ user_id: u.id, full_name: u.full_name ?? u.email ?? "Mesero" }));
}

export async function mockUpdateBusiness(input: UpdateBusinessInput): Promise<BusinessInfo> {
  const name = input.name.trim();
  if (name.length < 2 || name.length > 80) {
    throw new ApiError(422, "Revisa los datos del negocio.", "BUSINESS_INVALID", { field: "name" });
  }

  const business_name = input.business_name?.trim() || null;
  if (business_name && business_name.length > 120) {
    throw new ApiError(422, "Revisa los datos del negocio.", "BUSINESS_INVALID", { field: "business_name" });
  }

  let nit: string | null = null;
  let dv: string | null = null;
  const rawNit = input.nit?.trim() || "";
  if (rawNit) {
    if (!/^\d+$/.test(rawNit) || rawNit.length < 5 || rawNit.length > 15) {
      throw new ApiError(422, "Revisa los datos del negocio.", "BUSINESS_INVALID", { field: "nit" });
    }
    const calculatedDv = nitDv(rawNit);
    if (calculatedDv !== null) {
      const calcStr = calculatedDv.toString();
      const rawDv = input.dv?.trim() || "";
      if (rawDv && rawDv !== calcStr) {
        throw new ApiError(422, "El dígito de verificación no corresponde al NIT.", "NIT_DV_INVALID");
      }
      nit = rawNit;
      dv = calcStr;
    }
  }

  mockBusinessInfo.commercial_name = name;
  mockBusinessInfo.legal_name = business_name ?? "";
  mockBusinessInfo.tax_id = nit ? (dv ? `${nit}-${dv}` : nit) : "";
  mockBusinessInfo.iva_responsible = input.iva_responsible ?? null;

  return {
    name,
    business_name,
    nit,
    dv,
    iva_responsible: mockBusinessInfo.iva_responsible,
  };
}

export async function mockCreateBranch(input: CreateBranchInput): Promise<BranchItem> {
  const name = input.name.trim();
  if (name.length < 2 || name.length > 60) {
    throw new ApiError(422, "El nombre de la sucursal debe tener entre 2 y 60 caracteres.", "BRANCH_INVALID");
  }

  if (mockBranchesList.some((b) => b.name.toLowerCase() === name.toLowerCase())) {
    throw new ApiError(409, "Ya existe una sucursal con ese nombre.", "BRANCH_DUPLICATED");
  }

  const id = crypto.randomUUID();
  mockBranchesList.push({
    id,
    name,
    code: name.slice(0, 2).toUpperCase(),
    city: "Riohacha",
    activeTypes: ["Tienda"],
    userCount: 1,
  });

  if (input.copy_features_from) {
    const source = mockGetSettings(input.copy_features_from);
    const cloned = structuredClone(mockBranchSettings[BRANCH_CENTRO]);
    cloned.features = structuredClone(source.features);
    mockBranchSettings[id] = cloned;
  } else {
    const defaults = structuredClone(mockBranchSettings[BRANCH_CENTRO]);
    defaults.features = {
      uses_credit: false,
      uses_tables: false,
      business_type: "OTRO",
      uses_warehouses: true,
      uses_alcohol: true,
    };
    mockBranchSettings[id] = defaults;
  }

  return { id, name };
}

export async function mockUpdateBranch(id: Uuid, input: UpdateBranchInput): Promise<BranchItem> {
  const name = input.name.trim();
  if (name.length < 2 || name.length > 60) {
    throw new ApiError(422, "El nombre de la sucursal debe tener entre 2 y 60 caracteres.", "BRANCH_INVALID");
  }

  if (mockBranchesList.some((b) => b.id !== id && b.name.toLowerCase() === name.toLowerCase())) {
    throw new ApiError(409, "Ya existe una sucursal con ese nombre.", "BRANCH_DUPLICATED");
  }

  const branch = mockBranchesList.find((b) => b.id === id);
  if (!branch) {
    throw new ApiError(404, "Sucursal no encontrada");
  }
  branch.name = name;

  return { id, name };
}

let mockOwnerPin: string | null = "1234";
let mockPinFailureCount = 0;
let mockPinLockedUntil = 0;

const mockPinAuthorizationsData: PinAuthorization[] = [
  {
    id: "pa111111-1111-4111-8111-111111111111",
    branch_id: BRANCH_CENTRO,
    order_id: null,
    requested_by: "u3333333-3333-4333-8333-333333333333",
    requested_by_name: "Juan Pablo Montoya",
    authorized_by: "u1111111-1111-4111-8111-111111111111",
    authorized_by_name: "Carlos Restrepo",
    kind: "DESCUENTO",
    amount: "6500.00",
    detail: { lines: [{ product_id: "10000000-0000-4000-8000-000000000001", discount_pct: 10 }] },
    created_at: new Date(Date.now() - 3600_000).toISOString(),
  },
];

export function mockSetPin(input: SetPinInput): void {
  if (!/^[0-9]{4,6}$/.test(input.pin)) {
    throw new ApiError(422, "El PIN tiene entre 4 y 6 números.", "PIN_INVALID_FORMAT");
  }
  if (mockOwnerPin !== null) {
    if (!input.current_pin || input.current_pin !== mockOwnerPin) {
      throw new ApiError(403, "El PIN actual no es correcto.", "PIN_WRONG");
    }
  }
  mockOwnerPin = input.pin;
}

export function mockVerifyOwnerPin(pin: string): void {
  if (Date.now() < mockPinLockedUntil) {
    throw new ApiError(429, "Demasiados intentos. Prueba de nuevo en 15 minutos.", "PIN_LOCKED");
  }
  if (!mockOwnerPin) {
    throw new ApiError(409, "El dueño todavía no creó su PIN.", "PIN_NOT_SET");
  }
  if (pin !== mockOwnerPin) {
    mockPinFailureCount += 1;
    if (mockPinFailureCount >= 5) {
      mockPinFailureCount = 0;
      mockPinLockedUntil = Date.now() + 15 * 60 * 1000;
    }
    throw new ApiError(403, "El PIN no es correcto.", "PIN_WRONG");
  }
  mockPinFailureCount = 0;
}

export function mockRecordPinAuthorization(
  branchId: Uuid,
  orderId: Uuid | null,
  amount: string,
  detail: Record<string, unknown>,
): void {
  mockPinAuthorizationsData.unshift({
    id: crypto.randomUUID(),
    branch_id: branchId,
    order_id: orderId,
    requested_by: "u3333333-3333-4333-8333-333333333333",
    requested_by_name: "Usuario demo",
    authorized_by: "u1111111-1111-4111-8111-111111111111",
    authorized_by_name: "Carlos Restrepo",
    kind: "DESCUENTO",
    amount,
    detail,
    created_at: new Date().toISOString(),
  });
}

export function mockListPinAuthorizations(): PinAuthorization[] {
  return structuredClone(mockPinAuthorizationsData);
}
