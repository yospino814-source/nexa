import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { withPostgres } from "./db/temporary-postgres.mjs";

const backend = new URL("../", import.meta.url);
const read = path => readFileSync(new URL(path, backend), "utf8");
const migrations = path => readdirSync(new URL(path, backend))
  .filter(name => name.endsWith(".sql")).sort().map(name => read(path + name)).join("\n");
const schema = read("scripts/db/00_bootstrap_postgres.sql") + "\n" + migrations("supabase/migrations/");

function test(folder, env) {
  const result = spawnSync("cargo", ["test", "--locked", "--offline", "--", "--test-threads=2"],
    { cwd: fileURLToPath(new URL(folder, backend)), env, stdio: "inherit", windowsHide: true });
  if (result.error) throw result.error;
  if (result.status !== 0) throw Error("Fallaron las pruebas en " + folder);
}

withPostgres(({sql, url}) => {
  sql("postgres", "CREATE DATABASE nexa_test; CREATE DATABASE nexi_test;");
  sql("nexa_test", schema);
  const env = { ...process.env, NEXA_TEST_DATABASE_URL: url + "nexa_test", NEXI_TEST_URL: url + "nexi_test" };
  delete env.DATABASE_URL;
  test("./", env);
  test("../nexi/", env);
});
