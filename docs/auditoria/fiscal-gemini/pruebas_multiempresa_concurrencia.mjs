#!/usr/bin/env node
/**
 * Suite reproducible de pruebas defensivas de aislamiento multiempresa,
 * matriz de permisos RBAC, migraciones (vacía e histórica) y concurrencia
 * sobre PostgreSQL 18 efímero + backend Rust real de NEXA POS.
 *
 * Uso:
 *   node nexa/docs/auditoria/fiscal-gemini/pruebas_multiempresa_concurrencia.mjs
 * (requiere initdb, pg_ctl y psql en PATH y nexa-backend.exe compilado)
 */
import { execFileSync, spawn, spawnSync } from "node:child_process";
import { randomBytes, randomUUID } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO = join(HERE, "../../..");
const BACKEND_DIR = join(REPO, "backend");
const BACKEND_EXE = join(BACKEND_DIR, "target/debug/nexa-backend.exe");
const TEMP_PG_URL = "file:///" + join(BACKEND_DIR, "scripts/db/temporary-postgres.mjs").replace(/\\/g, "/");

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

if (process.env.NEXA_AUDIT_WORKER !== "1") {
  // Proceso padre: levanta PostgreSQL efímero, prueba migraciones y lanza el worker asíncrono
  const { withPostgres } = await import(TEMP_PG_URL);
  const readB = (p) => readFileSync(join(BACKEND_DIR, p), "utf8");
  const migFiles = readdirSync(join(BACKEND_DIR, "supabase/migrations"))
    .filter((n) => n.endsWith(".sql"))
    .sort();
  const bootstrap = readB("scripts/db/00_bootstrap_postgres.sql");
  const allMigs = migFiles.map((n) => readB("supabase/migrations/" + n)).join("\n");

  const migReport = { emptyDb: {}, historicalDb: {} };

  withPostgres(({ sql, url }) => {
    // 1) Base vacía: 33 migraciones
    sql("postgres", "CREATE DATABASE nexa_empty;");
    sql("nexa_empty", bootstrap + "\n" + allMigs);
    const rlsCheck = sql(
      "nexa_empty",
      `select relname || '=' || relrowsecurity from pg_class
        where relname in ('tenants','branches','document_sequences','fiscal_documents','fiscal_settings','customers','orders')
        order by relname;`
    );
    migReport.emptyDb = {
      migrationsApplied: migFiles.length,
      status: "PASS",
      rls: rlsCheck.split(/\r?\n/).filter(Boolean),
    };

    // 2) Base histórica con datos previos MATÍAS / SIMULADO antes de 20261215000100_nexa_fiscal.sql
    sql("postgres", "CREATE DATABASE nexa_hist;");
    const beforeFiscal = migFiles
      .filter((n) => n < "20261215000100_nexa_fiscal.sql")
      .map((n) => readB("supabase/migrations/" + n))
      .join("\n");
    const fromFiscal = migFiles
      .filter((n) => n >= "20261215000100_nexa_fiscal.sql")
      .map((n) => readB("supabase/migrations/" + n))
      .join("\n");
    sql("nexa_hist", bootstrap + "\n" + beforeFiscal);
    // Sembrar datos históricos sintéticos MATÍAS antes de migrar
    sql(
      "nexa_hist",
      `
      insert into public.tenants (id, name, nit, dv, business_name, iva_responsible)
      values ('11111111-1111-1111-1111-111111111111', 'Hist A', '900888777', '1', 'Hist A SAS', true);
      insert into public.branches (id, tenant_id, code, name)
      values ('22222222-2222-2222-2222-222222222222', '11111111-1111-1111-1111-111111111111', 'H1', 'Sede Hist');
      insert into public.fiscal_settings (tenant_id, branch_id, provider, enabled, provider_client_id, pos_address)
      values ('11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', 'MATIAS', true, 'matias-cli-99', 'Calle 1 # 2-3');
      insert into public.orders (id, tenant_id, branch_id, sale_type_id, status_id, total_amount)
      values ('33333333-3333-3333-3333-333333333333', '11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', public.tipo_id('VENTA','MOSTRADOR'), public.tipo_id('ORD','COBRADA'), 11900.00);
      insert into public.fiscal_documents (tenant_id, branch_id, order_id, doc_type, prefix, number, status_id, provider, cude)
      values ('11111111-1111-1111-1111-111111111111', '22222222-2222-2222-2222-222222222222', '33333333-3333-3333-3333-333333333333', 'POS', 'HIST', 42, public.tipo_id('DOCF','ACEPTADO'), 'MATIAS', repeat('a', 96));
      `
    );
    // Aplicar 20261215000100_nexa_fiscal.sql + posteriores
    sql("nexa_hist", fromFiscal);
    const afterSettings = sql(
      "nexa_hist",
      `select provider || '|' || enabled || '|' || coalesce(provider_client_id,'NULL') from public.fiscal_settings;`
    );
    const afterDoc = sql(
      "nexa_hist",
      `select f.prefix || '-' || f.number || '|' || t.tima_codigo || '|' || f.provider || '|' || length(f.cude)
         from public.fiscal_documents f join public.tbl_tipos_maestra t on t.tima_id = f.status_id;`
    );
    let checkConstraintBlocked = false;
    try {
      sql("nexa_hist", `update public.fiscal_settings set provider='NEXA', enabled=true;`);
    } catch {
      checkConstraintBlocked = true;
    }
    migReport.historicalDb = {
      status: afterSettings === "NEXA|false|NULL" && afterDoc === "HIST-42|ACEPTADO|MATIAS|96" && checkConstraintBlocked ? "PASS" : "FAIL",
      afterSettings,
      preservedHistoricalDoc: afterDoc,
      checkConstraintBlocksNexaEnabled: checkConstraintBlocked,
    };

    // 3) Base principal de pruebas multiempresa + concurrencia
    const dbUrl = url + "nexa_empty";
    writeFileSync(join(HERE, "07-mig-temp.json"), JSON.stringify(migReport, null, 2), "utf8");
    const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url)], {
      env: { ...process.env, NEXA_AUDIT_WORKER: "1", AUDIT_DB_URL: dbUrl },
      stdio: "inherit",
      windowsHide: true,
    });
    if (r.status !== 0) process.exitCode = r.status ?? 1;
  });
  process.exit(process.exitCode ?? 0);
}

// ============================================================================
// WORKER ASÍNCRONO: levanta nexa-backend.exe contra AUDIT_DB_URL y corre pruebas
// ============================================================================
const DB_URL = process.env.AUDIT_DB_URL;
const PORT = 18091;
const API = `http://127.0.0.1:${PORT}`;
const jwtSecret = randomBytes(32).toString("hex");

function psql(query) {
  return execFileSync("psql", [DB_URL, "-XqAtw", "-v", "ON_ERROR_STOP=1", "-c", query], {
    encoding: "utf8",
    windowsHide: true,
  }).trim();
}

async function apiReq(method, path, token, body) {
  const headers = { "content-type": "application/json" };
  if (token) headers.authorization = `Bearer ${token}`;
  const res = await fetch(`${API}${path}`, {
    method,
    headers,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json = null;
  try {
    json = JSON.parse(text);
  } catch {}
  return { status: res.status, text, json };
}

async function registerAndLogin(name, email, password) {
  const reg = await apiReq("POST", "/v1/auth/register", null, { full_name: name, email, password });
  if (reg.status !== 201 && reg.status !== 200) throw new Error(`Register failed ${email}: ${reg.status} ${reg.text}`);
  const log = await apiReq("POST", "/v1/auth/login", null, { email, password });
  if (log.status !== 200 || !log.json?.access_token) throw new Error(`Login failed ${email}: ${log.status} ${log.text}`);
  return { token: log.json.access_token, userId: log.json.user?.id };
}

async function loginOnly(email, password) {
  const log = await apiReq("POST", "/v1/auth/login", null, { email, password });
  if (log.status !== 200 || !log.json?.access_token) throw new Error(`Re-login failed ${email}: ${log.status} ${log.text}`);
  return log.json.access_token;
}

const apiProc = spawn(BACKEND_EXE, [], {
  cwd: BACKEND_DIR,
  env: {
    ...process.env,
    DATABASE_URL: DB_URL,
    PORT: String(PORT),
    AUTH_JWT_SECRET: jwtSecret,
    APP_URL: "http://127.0.0.1:13205",
    AUTH_COOKIE_SECURE: "0",
    AUTH_AUTO_VERIFY_EMAIL: "1",
    FISCAL_WORKER: "0",
    RUST_LOG: "warn",
  },
  stdio: ["ignore", "pipe", "pipe"],
  windowsHide: true,
});

const out = {
  migrations: JSON.parse(readFileSync(join(HERE, "07-mig-temp.json"), "utf8")),
  permissionsMatrix: [],
  isolationChecks: {},
  concurrencyChecks: {},
  integrityAndSecurityChecks: {},
};

try {
  // Esperar /v1/health
  for (let i = 0; i < 60; i++) {
    try {
      const h = await fetch(`${API}/v1/health`);
      if (h.ok) break;
    } catch {}
    await sleep(300);
  }

  // -------------------------------------------------------------------------
  // 1. Sembrar Negocio A (2 sedes), Negocio B (2 sedes), Negocio C (1 sede)
  //    usando mecanismos normales de registro + onboarding + creación de sedes
  // -------------------------------------------------------------------------
  const PW = "AuditSegura2026!";

  async function createBusiness(prefix, name, nit, dv, extraBranchName) {
    const owner = await registerAndLogin(`Dueno ${prefix}`, `dueno.${prefix}@ejemplo.test`, PW);
    const onb = await apiReq("POST", "/v1/onboarding/business", owner.token, {
      business_name: name,
      branch_name: `Sede ${prefix}1`,
      full_name: `Dueno ${prefix}`,
      business_type: "LICORERA",
    });
    if (onb.status !== 201 && onb.status !== 200) throw new Error(`Onboarding ${prefix} failed: ${onb.status} ${onb.text}`);
    const ownerTok = await loginOnly(`dueno.${prefix}@ejemplo.test`, PW);
    const tenantId = onb.json.tenant_id;
    const branch1 = onb.json.branch_id;

    // Configurar NIT, DV, razón social, IVA responsable = true
    const bizUp = await apiReq("PUT", "/v1/business", ownerTok, {
      name,
      business_name: `${name} S.A.S.`,
      nit,
      dv,
      iva_responsible: true,
    });
    if (bizUp.status !== 200) throw new Error(`PUT /v1/business ${prefix}: ${bizUp.status} ${bizUp.text}`);

    let branch2 = null;
    if (extraBranchName) {
      const b2 = await apiReq("POST", "/v1/branches", ownerTok, { name: extraBranchName, code: `${prefix}2` });
      if (b2.status !== 201) throw new Error(`POST /v1/branches ${prefix}: ${b2.status} ${b2.text}`);
      branch2 = b2.json.id;
    }
    return { tenantId, branch1, branch2, ownerTok };
  }

  const bizA = await createBusiness("a", "Negocio A", "900111222", "7", "Sede A2");
  const bizB = await createBusiness("b", "Negocio B", "900333444", "5", "Sede B2");
  const bizC = await createBusiness("c", "Negocio C", "900555666", "3", null);

  // Crear roles dentro de Negocio A: ADMIN_CAJA (en A1), CAJERO (en A1), CAJERO2 (en A1), MESERO (en A1)
  async function createRoleUser(label, email, tenantId, branchId, roleCode) {
    await registerAndLogin(label, email, PW);
    psql(`
      insert into public.memberships (user_id, tenant_id, branch_id, role_id)
      select u.id, '${tenantId}', ${branchId ? `'${branchId}'` : "null"}, public.tipo_id('ROL', '${roleCode}')
        from auth.users u where u.email = '${email}'
      on conflict do nothing;
    `);
    return await loginOnly(email, PW);
  }

  const aDueno = bizA.ownerTok;
  const aAdmin = await createRoleUser("Admin A", "admin.a@ejemplo.test", bizA.tenantId, bizA.branch1, "ADMIN_CAJA");
  const aCajero1 = await createRoleUser("Cajero1 A", "cajero1.a@ejemplo.test", bizA.tenantId, bizA.branch1, "CAJERO");
  const aCajero2 = await createRoleUser("Cajero2 A", "cajero2.a@ejemplo.test", bizA.tenantId, bizA.branch1, "CAJERO");
  const aMesero = await createRoleUser("Mesero A", "mesero.a@ejemplo.test", bizA.tenantId, bizA.branch1, "MESERO");
  const bDueno = bizB.ownerTok;
  const cDueno = bizC.ownerTok;

  // Configurar numeraciones distintas por sede y negocio (mismo prefijo POS en A1 y B1!)
  await apiReq("PUT", "/v1/fiscal/settings", aDueno, {
    branch_id: bizA.branch1,
    provider: "NEXA",
    enabled: false,
    pos_address: "Dir A1",
    pos: { prefix: "POS", resolution_number: "1876000001", next_number: 1, range_to: 5000, resolution_date: "2026-01-01", valid_until: "2027-12-31" },
    credit_notes: { prefix: "NCA", resolution_number: null, next_number: 1, range_to: null, resolution_date: null, valid_until: null },
  });
  await apiReq("PUT", "/v1/fiscal/settings", aDueno, {
    branch_id: bizA.branch2,
    provider: "NEXA",
    enabled: false,
    pos_address: "Dir A2",
    pos: { prefix: "A2P", resolution_number: "1876000002", next_number: 100, range_to: 5000, resolution_date: "2026-01-01", valid_until: "2027-12-31" },
    credit_notes: null,
  });
  await apiReq("PUT", "/v1/fiscal/settings", bDueno, {
    branch_id: bizB.branch1,
    provider: "NEXA",
    enabled: false,
    pos_address: "Dir B1",
    pos: { prefix: "POS", resolution_number: "1876999001", next_number: 1, range_to: 5000, resolution_date: "2026-01-01", valid_until: "2027-12-31" },
    credit_notes: null,
  });

  // Crear clientes sintéticos en A y B para validar separación de clientes
  const custA = await apiReq("POST", "/v1/customers", aDueno, { name: "Cliente Secreto A", doc_type: "CC", doc_number: "10000001", email: "ca@ejemplo.test" });
  const custB = await apiReq("POST", "/v1/customers", bDueno, { name: "Cliente Secreto B", doc_type: "CC", doc_number: "20000002", email: "cb@ejemplo.test" });

  // Sembrar producto + stock + abrir cajas para pruebas de ventas y documentos
  function seedProductAndStock(tenantId, branchId, name, price, stock) {
    const pid = randomUUID();
    psql(`
      insert into public.products (id, tenant_id, name, sku, unit_id, tax_id, track_stock, active)
      values ('${pid}', '${tenantId}', '${name}', 'SKU-${pid.slice(0, 6)}', public.tipo_id('UOM','UND'), public.tipo_id('IMP','IVA19'), true, true);
      insert into public.product_prices (tenant_id, product_id, price) values ('${tenantId}', '${pid}', ${price});
      insert into public.branch_products (tenant_id, branch_id, product_id, active) values ('${tenantId}', '${branchId}', '${pid}', true);
      insert into public.stock_levels (tenant_id, branch_id, product_id, qty_on_hand, qty_reserved)
      values ('${tenantId}', '${branchId}', '${pid}', ${stock}, 0)
      on conflict (branch_id, product_id) do update set qty_on_hand = ${stock};
    `);
    return pid;
  }

  const prodA1 = seedProductAndStock(bizA.tenantId, bizA.branch1, "Licor A1", "10000.00", 500);
  const prodB1 = seedProductAndStock(bizB.tenantId, bizB.branch1, "Licor B1", "10000.00", 500);

  // Crear segunda caja en A1 para probar 2 cajeros cobrando simultáneamente
  const regA1_1 = psql(`select id from public.cash_registers where branch_id = '${bizA.branch1}' order by created_at asc limit 1;`);
  const regA1_2 = randomUUID();
  psql(`insert into public.cash_registers (id, tenant_id, branch_id, code, name, active) values ('${regA1_2}', '${bizA.tenantId}', '${bizA.branch1}', 'CAJA-2', 'Caja 2', true);`);
  const regB1_1 = psql(`select id from public.cash_registers where branch_id = '${bizB.branch1}' order by created_at asc limit 1;`);

  // Abrir turnos: cajero1 en CAJA-1 (A1), cajero2 en CAJA-2 (A1), dueno B en CAJA-1 (B1)
  await apiReq("POST", "/v1/cash-sessions", aCajero1, { branch_id: bizA.branch1, register_id: regA1_1, opening_amount: "0" });
  await apiReq("POST", "/v1/cash-sessions", aCajero2, { branch_id: bizA.branch1, register_id: regA1_2, opening_amount: "0" });
  await apiReq("POST", "/v1/cash-sessions", bDueno, { branch_id: bizB.branch1, register_id: regB1_1, opening_amount: "0" });

  function makeSaleBody(branchId, productId, saleId = randomUUID()) {
    return {
      id: saleId,
      branch_id: branchId,
      items: [{ product_id: productId, qty: "1" }],
      payments: [{ method: "EFECTIVO", amount: "11900.00" }],
      quoted_total: "11900.00",
    };
  }

  // Hacer 1 venta inicial en A1 y 1 en B1 para tener documentos fiscales reales en ambos negocios
  const firstSaleA = await apiReq("POST", "/v1/sales", aCajero1, makeSaleBody(bizA.branch1, prodA1));
  const firstSaleB = await apiReq("POST", "/v1/sales", bDueno, makeSaleBody(bizB.branch1, prodB1));
  const orderAId = firstSaleA.json?.order?.id;
  const orderBId = firstSaleB.json?.order?.id;
  const docAId = psql(`select id from public.fiscal_documents where order_id = '${orderAId}' limit 1;`);

  // -------------------------------------------------------------------------
  // 2. MATRIZ DE PERMISOS Y AISLAMIENTO (real sobre HTTP + JWT)
  // -------------------------------------------------------------------------
  const previewBody = { lines: [{ description: "Test", quantity: 1, unit_cents: 10000, rate: 19 }] };
  const putSettingsA1 = { branch_id: bizA.branch1, provider: "NEXA", enabled: false, pos_address: "Dir A1 Edit", pos: null, credit_notes: null };
  const putSettingsB1 = { branch_id: bizB.branch1, provider: "NEXA", enabled: false, pos_address: "Hack B1", pos: null, credit_notes: null };
  const putBizBody = { name: "Negocio A", business_name: "Negocio A S.A.S.", nit: "900111222", dv: "7", iva_responsible: true };

  const actors = [
    { actor: "A_DUENO", role: "DUENO", tenant: "A", tok: aDueno },
    { actor: "A_ADMIN", role: "ADMIN_CAJA", tenant: "A (sede A1)", tok: aAdmin },
    { actor: "A_CAJERO", role: "CAJERO", tenant: "A (sede A1)", tok: aCajero1 },
    { actor: "A_MESERO", role: "MESERO", tenant: "A (sede A1)", tok: aMesero },
    { actor: "B_DUENO", role: "DUENO", tenant: "B (cross-tenant)", tok: bDueno },
    { actor: "C_DUENO", role: "DUENO", tenant: "C (cross-tenant)", tok: cDueno },
  ];

  async function testPerm(actorObj, action, method, path, body, expectedStatus) {
    const r = await apiReq(method, path, actorObj.tok, body);
    const ok = Array.isArray(expectedStatus) ? expectedStatus.includes(r.status) : r.status === expectedStatus;
    out.permissionsMatrix.push({
      actor: actorObj.actor,
      role: actorObj.role,
      scope: actorObj.tenant,
      action,
      endpoint: `${method} ${path.split("?")[0]}`,
      expected: Array.isArray(expectedStatus) ? expectedStatus.join("/") : String(expectedStatus),
      actual: r.status,
      result: ok ? "PASS" : "FAIL_UNEXPECTED",
    });
  }

  for (const act of actors) {
    const isSameA1 = act.actor.startsWith("A_");
    const isAdminA1 = act.actor === "A_DUENO" || act.actor === "A_ADMIN";
    await testPerm(act, "Leer fiscal_settings A1", "GET", `/v1/fiscal/settings?branch_id=${bizA.branch1}`, undefined, isSameA1 ? 200 : [403, 404]);
    await testPerm(act, "Leer fiscal_settings A2 (otra sede)", "GET", `/v1/fiscal/settings?branch_id=${bizA.branch2}`, undefined, act.actor === "A_DUENO" ? 200 : [403, 404]);
    await testPerm(act, "Editar fiscal_settings A1", "PUT", "/v1/fiscal/settings", putSettingsA1, isAdminA1 ? 200 : [403, 404]);
    await testPerm(act, "Generar preview XML A1", "POST", `/v1/fiscal/preview?branch_id=${bizA.branch1}`, previewBody, isAdminA1 ? 200 : [403, 404]);
    await testPerm(act, "Probar /v1/fiscal/test A1", "POST", `/v1/fiscal/test?branch_id=${bizA.branch1}`, undefined, isAdminA1 ? 200 : [403, 404]);
    await testPerm(act, "Listar documentos fiscales A1", "GET", `/v1/fiscal/documents?branch_id=${bizA.branch1}`, undefined, isSameA1 ? 200 : [403, 404]);
    await testPerm(act, "Consultar doc fiscal orden A1", "GET", `/v1/fiscal/orders/${orderAId}`, undefined, isSameA1 ? 200 : [200, 403, 404]);
    await testPerm(act, "Reintentar doc fiscal A1", "POST", `/v1/fiscal/documents/${docAId}/retry`, undefined, isAdminA1 ? 409 : [403, 404]);
    await testPerm(act, "Editar NIT/tributario negocio A", "PUT", "/v1/business", { ...putBizBody, business_name: "Cambio Intento SAS" }, act.actor === "A_DUENO" ? 200 : (isSameA1 ? 403 : 200));
  }
  // Verificar específicamente que B_DUENO y C_DUENO reciban null al consultar /v1/fiscal/orders/{orderAId} (RLS oculta orden ajena)
  const crossOrderB = await apiReq("GET", `/v1/fiscal/orders/${orderAId}`, bDueno);
  const crossOrderC = await apiReq("GET", `/v1/fiscal/orders/${orderAId}`, cDueno);
  const crossPutB = await apiReq("PUT", "/v1/fiscal/settings", aDueno, putSettingsB1);
  const listCustA = await apiReq("GET", "/v1/customers", aDueno);
  const listCustB = await apiReq("GET", "/v1/customers", bDueno);
  const listCustC = await apiReq("GET", "/v1/customers", cDueno);

  out.isolationChecks = {
    crossOrderB_status: crossOrderB.status,
    crossOrderB_body: crossOrderB.json,
    crossOrderC_status: crossOrderC.status,
    crossOrderC_body: crossOrderC.json,
    aDueno_edit_b1_status: crossPutB.status,
    customersInA_containsB: JSON.stringify(listCustA.json).includes("Cliente Secreto B"),
    customersInB_containsA: JSON.stringify(listCustB.json).includes("Cliente Secreto A"),
    customersInC_count: Array.isArray(listCustC.json) ? listCustC.json.length : (listCustC.json?.items?.length ?? -1),
    persistedSettingsA1: (await apiReq("GET", `/v1/fiscal/settings?branch_id=${bizA.branch1}`, aDueno)).json,
    persistedSettingsA2: (await apiReq("GET", `/v1/fiscal/settings?branch_id=${bizA.branch2}`, aDueno)).json,
  };

  // -------------------------------------------------------------------------
  // 3. CONCURRENCIA E INTEGRIDAD TRANSACCIONAL
  // -------------------------------------------------------------------------
  // 3.1 Dos cajeros cobrando simultáneamente en A1
  const [c1Sale, c2Sale] = await Promise.all([
    apiReq("POST", "/v1/sales", aCajero1, makeSaleBody(bizA.branch1, prodA1)),
    apiReq("POST", "/v1/sales", aCajero2, makeSaleBody(bizA.branch1, prodA1)),
  ]);
  out.concurrencyChecks.twoCashiersSimultaneous = {
    statuses: [c1Sale.status, c2Sale.status],
    receipts: [c1Sale.json?.receipt_number, c2Sale.json?.receipt_number],
    distinct: c1Sale.json?.receipt_number !== c2Sale.json?.receipt_number,
  };

  // 3.2 Diez ventas concurrentes en A1
  const tenResults = await Promise.all(
    Array.from({ length: 10 }, () => apiReq("POST", "/v1/sales", aCajero1, makeSaleBody(bizA.branch1, prodA1)))
  );
  const tenNums = tenResults.map((r) => r.json?.receipt_number).filter(Boolean).sort();
  out.concurrencyChecks.tenConcurrentSales = {
    http201Count: tenResults.filter((r) => r.status === 201).length,
    uniqueReceipts: new Set(tenNums).size,
    receipts: tenNums,
  };

  // 3.3 Doble clic (5 solicitudes simultáneas con el MISMO sale UUID)
  const dupId = randomUUID();
  const stockBeforeDup = Number(psql(`select qty_on_hand from public.stock_levels where branch_id='${bizA.branch1}' and product_id='${prodA1}';`));
  const dupBody = makeSaleBody(bizA.branch1, prodA1, dupId);
  const dupResults = await Promise.all(
    Array.from({ length: 5 }, () => apiReq("POST", "/v1/sales", aCajero1, dupBody))
  );
  const stockAfterDup = Number(psql(`select qty_on_hand from public.stock_levels where branch_id='${bizA.branch1}' and product_id='${prodA1}';`));
  const dupDocCount = Number(psql(`select count(*) from public.fiscal_documents where order_id='${dupId}';`));
  out.concurrencyChecks.doubleClickIdempotency = {
    statuses: dupResults.map((r) => r.status),
    receipts: [...new Set(dupResults.map((r) => r.json?.receipt_number).filter(Boolean))],
    docsCreated: dupDocCount,
    stockDelta: stockBeforeDup - stockAfterDup,
  };

  // 3.4 Dos negocios usando el mismo prefijo ("POS") concurrentemente
  const [samePrefA, samePrefB] = await Promise.all([
    apiReq("POST", "/v1/sales", aCajero1, makeSaleBody(bizA.branch1, prodA1)),
    apiReq("POST", "/v1/sales", bDueno, makeSaleBody(bizB.branch1, prodB1)),
  ]);
  out.concurrencyChecks.twoBusinessesSamePrefix = {
    aStatus: samePrefA.status,
    aReceipt: samePrefA.json?.receipt_number,
    bStatus: samePrefB.status,
    bReceipt: samePrefB.json?.receipt_number,
  };

  // 3.5 Agotamiento del último consecutivo (range_to = next_number) con 5 ventas concurrentes
  const nextBeforeExhaust = Number(psql(`select next_number from public.document_sequences where branch_id='${bizA.branch1}' and doc_type='POS';`));
  psql(`update public.document_sequences set range_to = ${nextBeforeExhaust} where branch_id='${bizA.branch1}' and doc_type='POS';`);
  const exhaustResults = await Promise.all(
    Array.from({ length: 5 }, () => apiReq("POST", "/v1/sales", aCajero1, makeSaleBody(bizA.branch1, prodA1)))
  );
  const nextAfterExhaust = Number(psql(`select next_number from public.document_sequences where branch_id='${bizA.branch1}' and doc_type='POS';`));
  out.concurrencyChecks.lastConsecutiveExhaustion = {
    allowedLimit: nextBeforeExhaust,
    succeeded201: exhaustResults.filter((r) => r.status === 201).length,
    rejected409: exhaustResults.filter((r) => r.status === 409).length,
    otherStatuses: exhaustResults.filter((r) => r.status !== 201 && r.status !== 409).map((r) => r.status),
    nextAfter: nextAfterExhaust,
  };
  // Restaurar range_to para prueba de rollback
  psql(`update public.document_sequences set range_to = 5000 where branch_id='${bizA.branch1}' and doc_type='POS';`);

  // 3.6 Cancelación / Rollback antes del commit (SQL + venta fallida)
  const nextBeforeRb = Number(psql(`select next_number from public.document_sequences where branch_id='${bizA.branch1}' and doc_type='POS';`));
  psql(`begin; update public.document_sequences set next_number = next_number + 1 where branch_id='${bizA.branch1}' and doc_type='POS'; rollback;`);
  // Venta inválida (pago insuficiente)
  const badSale = await apiReq("POST", "/v1/sales", aCajero1, {
    id: randomUUID(),
    branch_id: bizA.branch1,
    items: [{ product_id: prodA1, qty: "1" }],
    payments: [{ method: "EFECTIVO", amount: "100.00" }],
    quoted_total: "11900.00",
  });
  const nextAfterRb = Number(psql(`select next_number from public.document_sequences where branch_id='${bizA.branch1}' and doc_type='POS';`));
  out.concurrencyChecks.rollbackNoGaps = {
    nextBefore: nextBeforeRb,
    nextAfter: nextAfterRb,
    badSaleStatus: badSale.status,
    gapFree: nextBeforeRb === nextAfterRb,
  };

  // Verificar ausencia de huecos y duplicados en TODA la secuencia de A1
  const allNumsA1 = psql(`select number from public.fiscal_documents where branch_id='${bizA.branch1}' and doc_type='POS' order by number asc;`)
    .split(/\r?\n/)
    .filter(Boolean)
    .map(Number);
  const expectedSeq = Array.from({ length: allNumsA1.length }, (_, i) => i + 1);
  out.concurrencyChecks.sequenceContinuityA1 = {
    totalDocs: allNumsA1.length,
    min: allNumsA1[0],
    max: allNumsA1[allNumsA1.length - 1],
    strictlyContiguousWithoutGapsOrDups: JSON.stringify(allNumsA1) === JSON.stringify(expectedSeq),
  };

  // -------------------------------------------------------------------------
  // 4. Integridad referencial, auditoría y ausencia de credenciales
  // -------------------------------------------------------------------------
  let uniqueViolationBlocked = false;
  try {
    psql(`insert into public.fiscal_documents (tenant_id, branch_id, order_id, doc_type, prefix, number, status_id)
          values ('${bizA.tenantId}', '${bizA.branch1}', '${orderAId}', 'POS', 'POS', 1, public.tipo_id('DOCF','PENDIENTE'));`);
  } catch {
    uniqueViolationBlocked = true;
  }
  let fkViolationBlocked = false;
  try {
    psql(`insert into public.fiscal_documents (tenant_id, branch_id, order_id, doc_type, prefix, number, status_id)
          values ('${bizA.tenantId}', '${bizA.branch1}', '${randomUUID()}', 'POS', 'POS', 99999, public.tipo_id('DOCF','PENDIENTE'));`);
  } catch {
    fkViolationBlocked = true;
  }

  const auditCount = Number(psql(`select count(*) from public.audit_logs where entity in ('fiscal_settings','tenants');`));
  const auditSample = psql(`select action || '|' || entity || '|' || coalesce(after_data::text,'') from public.audit_logs where entity in ('fiscal_settings','tenants') order by created_at desc limit 5;`);
  const previewResp = await apiReq("POST", `/v1/fiscal/preview?branch_id=${bizA.branch1}`, aDueno, previewBody);
  const leaksSecret =
    auditSample.includes(jwtSecret) ||
    auditSample.includes("NEXA-SOLO-BORRADOR") ||
    previewResp.text.includes("NEXA-SOLO-BORRADOR") ||
    previewResp.text.includes(jwtSecret);

  out.integrityAndSecurityChecks = {
    uniqueConstraintBlocked: uniqueViolationBlocked,
    fkConstraintBlocked: fkViolationBlocked,
    auditLogEntriesCount: auditCount,
    leaksSecretsOrKeys: leaksSecret,
  };

  writeFileSync(join(HERE, "07-resultados-crudos.json"), JSON.stringify(out, null, 2), "utf8");
  console.log("MULTI-TENANT & CONCURRENCY SUITE COMPLETED.");
  console.log("Summary:", JSON.stringify({
    migrations: out.migrations,
    isolation: out.isolationChecks,
    concurrency: out.concurrencyChecks,
    integrity: out.integrityAndSecurityChecks,
    permFails: out.permissionsMatrix.filter((x) => x.result !== "PASS"),
  }, null, 2));
} finally {
  apiProc.kill();
}
