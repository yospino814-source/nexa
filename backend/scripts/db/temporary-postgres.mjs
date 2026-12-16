import { execFileSync } from "node:child_process";
import { randomInt, randomUUID } from "node:crypto";
import { existsSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, dirname } from "node:path";

export function withPostgres(work) {
  const root = realpathSync(tmpdir());
  const dir = mkdtempSync(join(root, "nexa-test-"));
  const data = join(dir, "data");
  const pw = join(dir, "password");
  const port = String(randomInt(49152, 65536));
  const password = randomUUID();
  const run = (command, args, options = {}) =>
    execFileSync(command, args, { encoding: "utf8", windowsHide: true, timeout: 90000, ...options });
  const sql = (database, input, ...options) => run("psql", [
    "-XqAtw", "-v", "ON_ERROR_STOP=1", "-U", "postgres", "-h", "127.0.0.1",
    "-p", port, "-d", database, ...options,
  ], {
    input, stdio: ["pipe", "pipe", "pipe"],
    env: { ...process.env, PGPASSWORD: password, PGCLIENTENCODING: "UTF8", PGOPTIONS: "-c client_min_messages=warning" },
  }).trim();

  let started = false;
  try {
    writeFileSync(pw, password + "\n", { flag: "wx", mode: 0o600 });
    run("initdb", ["-D", data, "-U", "postgres", "--locale=C", "--encoding=UTF8",
      "-A", "scram-sha-256", "--pwfile=" + pw]);
    rmSync(pw);
    run("pg_ctl", ["-D", data, "-l", join(dir, "postgres.log"), "-o",
      "-h 127.0.0.1 -p " + port, "-w", "start"], { stdio: "ignore" });
    started = true;
    const actual = realpathSync(sql("postgres", "SHOW data_directory;"));
    if (actual !== realpathSync(data)) throw Error("El servidor no es el temporal");
    work({ sql, url: "postgres://postgres:" + password + "@127.0.0.1:" + port + "/", dir });
  } finally {
    // Si no se confirma el apagado se conserva el directorio y se propaga el error.
    if (started || existsSync(join(data, "postmaster.pid"))) {
      run("pg_ctl", ["-D", data, "-m", "fast", "-w", "stop"]);
    }
    if (dirname(dir) !== root || realpathSync(dir) !== dir || existsSync(join(data, "postmaster.pid"))) {
      throw Error("No se pudo verificar el cierre de " + dir);
    }
    rmSync(dir, { recursive: true, maxRetries: 5, retryDelay: 300 });
    if (existsSync(dir)) throw Error("No se eliminó " + dir);
    console.log("Directorio temporal eliminado.");
  }
}
