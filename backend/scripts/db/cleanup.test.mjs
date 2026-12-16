import test from "node:test";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
const read = name => readFileSync(new URL(name,import.meta.url),"utf8");

test("la suite no carga datos del entorno de la aplicación",()=>{
  const src = read("../../src/test_support.rs");
  assert.doesNotMatch(src,/dotenvy::dotenv|delete from tenants|delete from auth\.users/);
  assert.match(src,/NEXA_TEST_DATABASE_URL/);
});
test("Docker usa una instancia propia y comprueba la salida",()=>{
  const sh = read("../test.sh");
  assert.doesNotMatch(sh,/docker rm -f nexa-test-pg|\|\| true/);
  assert.match(sh,/NEXA_TEST_DATABASE_URL/);
});
test("el reinicio manual es transaccional y no desactiva la auditoría",()=>{
  const sql=read("reset-dev.sql");
  assert.match(sql,/current_database\(\)/i);
  assert.match(sql,/ROLLBACK;/i);
  assert.doesNotMatch(sql,/\bcascade\b|disable trigger|replication_role/i);
});
