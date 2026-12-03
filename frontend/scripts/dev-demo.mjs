// Arranca el frontend en modo demo (datos mock, sin Supabase) en el puerto 3200.
// Las variables vacias le ganan a .env.local, asi que no se toca la base de produccion.
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const cwd = fileURLToPath(new URL("..", import.meta.url));
const env = {
  ...process.env,
  NEXT_PUBLIC_SUPABASE_URL: "",
  NEXT_PUBLIC_SUPABASE_PUBLISHABLE_KEY: "",
  NEXT_PUBLIC_SUPABASE_ANON_KEY: "",
  NEXT_PUBLIC_USE_BACKEND: "false",
  BACKEND_URL: "",
};
const child = spawn("npx", ["next", "dev", "-p", "3200"], { cwd, env, stdio: "inherit", shell: true });
child.on("exit", (code) => process.exit(code ?? 0));
