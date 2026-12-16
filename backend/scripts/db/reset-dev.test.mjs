import test from "node:test";
import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { withPostgres } from "./temporary-postgres.mjs";

const read = name => readFileSync(new URL(name, import.meta.url), "utf8");
function schema(path) {
  return readdirSync(new URL(path, import.meta.url)).filter(n => n.endsWith(".sql"))
    .sort().map(n => read(path + n)).join("\n");
}

test("reinicio protegido, catálogos y limpieza incluso ante fallo", () => {
  let tmp;
  const failure = new Error("fallo deliberado");
  assert.throws(() => withPostgres(({sql, dir}) => {
    tmp = dir;
    const reset = (name, confirm = "") =>
      sql(name, read("reset-dev.sql"), "-v", "confirmar=" + confirm);
    const pos = "nexa_dev";
    const nexi = "nexi_dev";
    sql("postgres", "CREATE DATABASE nexa_dev; CREATE DATABASE nexi_dev;");
    assert.throws(() => reset("postgres", "BORRAR_postgres"), /desechable/);
    sql(pos, read("00_bootstrap_postgres.sql") + "\n" + schema("../../supabase/migrations/"));
    sql(nexi, schema("../../../nexi/migrations/"));
    assert.throws(() => reset(pos, "BORRAR_nexa_dev"), /desechable/);
    for (const name of [pos,nexi]) {
      sql("postgres", "COMMENT ON DATABASE " + name + " IS 'NEXA_DESARROLLO_DESECHABLE';");
    }
    const metadata = () => sql(pos, `
      SELECT (SELECT count(*) FROM public.permissions),
             (SELECT count(*) FROM public.role_permissions),
             (SELECT count(*) FROM public.tbl_tipos_maestra),
             (SELECT count(*) FROM pg_policies),
             (SELECT count(*) FROM pg_trigger WHERE tgname='audit_log_immutable_trg' AND tgenabled='O');
    `);
    const before = metadata();
    assert.ok(before.split("|").every(n => Number(n)>0));
    sql(pos, `
      INSERT INTO auth.users(id,email) VALUES(gen_random_uuid(),'prueba@example.invalid');
      INSERT INTO public.tenants(name) VALUES ('Prueba');
      INSERT INTO public.audit_log(tenant_id,action,entity) SELECT id,'crear','prueba' FROM public.tenants;
      CREATE TABLE public.ajena(id int);
      INSERT INTO public.ajena VALUES(42);
    `);
    const counts = () => sql(pos, "SELECT (SELECT count(*) FROM public.tenants), (SELECT count(*) FROM public.audit_log), (SELECT count(*) FROM auth.users);");
    assert.throws(() => sql(pos,"DELETE FROM public.audit_log;"), /append-only/);
    reset(pos);
    reset(pos,"BORRAR_nexi_dev");
    assert.equal(counts(),"1|1|1");
    sql(pos,"CREATE TABLE public.dependiente(tenant uuid REFERENCES public.tenants);");
    assert.throws(() => reset(pos,"BORRAR_nexa_dev"), /foreign key|foránea/i);
    assert.equal(counts(),"1|1|1");
    sql(pos,"DROP TABLE public.dependiente;");
    reset(pos,"BORRAR_nexa_dev");
    assert.equal(counts(),"0|0|0");
    assert.equal(metadata(),before);
    assert.equal(sql(pos,"SELECT id FROM public.ajena;"),"42");
    sql(nexi,`
      INSERT INTO nexi_projects(id,name,api_key_hash) VALUES(gen_random_uuid(),'Prueba',decode(repeat('00',32),'hex'));
      INSERT INTO nexi_scopes(project_id,external_tenant_id,external_user_id,branch,access_group)
        SELECT id,'a','b','c','d' FROM nexi_projects;
      INSERT INTO nexi_conversations(scope_id,channel,title) SELECT id,'WEB','hola' FROM nexi_scopes;
    `);
    reset(nexi,"BORRAR_nexi_dev");
    assert.equal(sql(nexi,"SELECT (SELECT count(*) FROM nexi_projects), (SELECT count(*) FROM nexi_conversations);"),"1|0");
    throw failure;
  }), error => error === failure);
  assert.equal(existsSync(tmp),false);
});
