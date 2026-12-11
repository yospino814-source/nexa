// Verifica el parser de formato que pinta las respuestas del bot en los dos
// frontends. El texto viene del modelo y de lo que escribe un visitante: si el
// parser dejara de construir nodos con textContent y empezara a interpretar
// HTML, esto lo detecta.
//
//   node landing/pruebas/parser.mjs               # verifica los dos archivos
//   node landing/pruebas/parser.mjs --autoprueba  # comprueba que el arnés falla
//
// Sale 0 si todo está bien y 1 si algo falla. Sin dependencias: sólo node.

import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

const AQUI = new URL(".", import.meta.url);
const ARCHIVOS = [
  new URL("../index.html", AQUI), // widget de la landing
  new URL("../../soporte/pruebas/chat.html", AQUI), // página de prueba del chat
];

// Lo único que el parser puede crear. Cualquier otra etiqueta es una falla:
// `a`, `script`, `img`, `style` implican que el texto se está interpretando
// como marcado en vez de pintarse como texto.
const PERMITIDAS = ["strong", "ul", "li", "div"];

// DOM mínimo, como el del navegador en lo que el parser usa: createElement,
// createTextNode, appendChild y el setter textContent (que reemplaza los hijos
// por un nodo de texto). Si el parser depende de algo más, revienta acá.
function crearDocumento() {
  const creados = [];

  function nodo(tipo, etiqueta, texto) {
    const n = {
      tipo,
      etiqueta,
      texto: texto === undefined ? "" : texto,
      hijos: [],
      appendChild(hijo) {
        this.hijos.push(hijo);
        return hijo;
      },
    };

    Object.defineProperty(n, "textContent", {
      get() {
        if (n.tipo === "texto") return n.texto;
        return n.hijos.map((hijo) => hijo.textContent).join("");
      },
      set(valor) {
        n.hijos.length = 0;
        n.hijos.push(nodo("texto", null, String(valor)));
      },
    });

    if (tipo === "elemento") creados.push(etiqueta);
    return n;
  }

  return {
    creados,
    document: {
      createElement: (etiqueta) => nodo("elemento", etiqueta),
      createTextNode: (texto) => nodo("texto", null, texto),
    },
  };
}

function serializar(n) {
  if (n.tipo === "texto") {
    return n.texto.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
  }
  return `<${n.etiqueta}>${n.hijos.map(serializar).join("")}</${n.etiqueta}>`;
}

/// Copia textual de una función del HTML, contando llaves.
function extraerFuncion(fuente, nombre) {
  const inicio = fuente.indexOf("function " + nombre + "(");
  if (inicio < 0) throw new Error("no se encontró la función " + nombre);
  let nivel = 0;
  for (let i = fuente.indexOf("{", inicio); i < fuente.length; i++) {
    if (fuente[i] === "{") nivel++;
    else if (fuente[i] === "}" && --nivel === 0) return fuente.slice(inicio, i + 1);
  }
  throw new Error("función sin cerrar: " + nombre);
}

/// Corre los `formatear`/`ponerNegritas`/`sinMarcas` encontrados en un HTML.
function cargarParser(url) {
  const html = readFileSync(fileURLToPath(url), "utf8");
  const scripts = [...html.matchAll(/<script>([\s\S]*?)<\/script>/g)]
    .map((m) => m[1])
    .join("\n");

  const piezas = ["ponerNegritas", "formatear"].map((n) => extraerFuncion(scripts, n));
  const conSinMarcas = scripts.includes("function sinMarcas(");
  if (conSinMarcas) piezas.push(extraerFuncion(scripts, "sinMarcas"));

  const { creados, document } = crearDocumento();
  const api = new Function(
    "document",
    piezas.join("\n") +
      "\nreturn { formatear: formatear" +
      (conSinMarcas ? ", sinMarcas: sinMarcas" : "") +
      " };",
  )(document);

  return { api, creados, conSinMarcas };
}

const CASOS = [
  ["negrita simple", "**Inicio**: $50.000 al mes", "<div><strong>Inicio</strong>: $50.000 al mes</div>"],
  ["lista con bullets", "• uno\n• dos\n• tres", "<ul><li>uno</li><li>dos</li><li>tres</li></ul>"],
  ["lista con guiones", "- uno\n- dos", "<ul><li>uno</li><li>dos</li></ul>"],
  ["párrafo antes y después", "Planes:\n• uno\nListo", "<div>Planes:</div><ul><li>uno</li></ul><div>Listo</div>"],
  ["img con onerror", "<img src=x onerror=alert(1)>", "<div>&lt;img src=x onerror=alert(1)&gt;</div>"],
  ["script dentro de negrita", "**<script>alert(1)</script>**", "<div><strong>&lt;script&gt;alert(1)&lt;/script&gt;</strong></div>"],
  ["svg en un ítem", "- <svg onload=alert(1)>", "<ul><li>&lt;svg onload=alert(1)&gt;</li></ul>"],
  ["negrita en un ítem", "- <b>x</b> y **y**", "<ul><li>&lt;b&gt;x&lt;/b&gt; y <strong>y</strong></li></ul>"],
  ["enlace javascript", "[x](javascript:alert(1))", "<div>[x](javascript:alert(1))</div>"],
  ["marca sin cerrar", "**sin cerrar", "<div>sin cerrar</div>"],
  ["tres marcas no comen texto", "**a** b **c** y **d", "<div><strong>a</strong> b <strong>c</strong> y d</div>"],
  ["cuerpo vacío", "", ""],
  ["sólo espacios", "   \n\n  ", ""],
];

/// Devuelve las fallas de un parser cargado: comparación de cada caso y, sobre
/// todo, que no haya creado etiquetas fuera de la lista permitida.
function revisar({ api, creados, conSinMarcas }) {
  const fallas = [];

  for (const [nombre, entrada, esperado] of CASOS) {
    const raiz = { tipo: "elemento", etiqueta: "raiz", hijos: [], appendChild(h) { this.hijos.push(h); } };
    api.formatear(raiz, entrada);
    const salida = raiz.hijos.map(serializar).join("");
    if (salida !== esperado) {
      fallas.push(`${nombre}: esperado ${esperado} · obtenido ${salida}`);
    }
  }

  const intrusas = creados.filter((etiqueta) => !PERMITIDAS.includes(etiqueta));
  if (intrusas.length) {
    fallas.push(`creó etiquetas no permitidas: ${[...new Set(intrusas)].join(", ")}`);
  }

  if (conSinMarcas) {
    const animado = api.sinMarcas("**Inicio**: $50.000\n- uno\n• dos");
    const esperado = "Inicio: $50.000\nuno\ndos";
    if (animado !== esperado) {
      fallas.push(`sinMarcas: esperado ${JSON.stringify(esperado)} · obtenido ${JSON.stringify(animado)}`);
    }
  }

  return fallas;
}

/// Comprueba que el arnés sepa fallar: si un parser creara un `script`, la
/// revisión tiene que rechazarlo. Sin esto, un verde no significa nada.
function autoprueba() {
  const { creados, document } = crearDocumento();
  const roto = new Function(
    "document",
    'function formatear(destino) { destino.appendChild(document.createElement("script")); } return { formatear: formatear };',
  )(document);

  const fallas = revisar({ api: roto, creados, conSinMarcas: false });
  const detecta = fallas.some((falla) => falla.includes("etiquetas no permitidas"));

  console.log(
    detecta
      ? "OK   autoprueba: el arnés detecta un parser que crea <script>"
      : "MAL  autoprueba: el arnés NO detecta un parser que crea <script>",
  );
  return detecta ? 0 : 1;
}

if (process.argv.includes("--autoprueba")) {
  process.exit(autoprueba());
}

let fallas = 0;
for (const archivo of ARCHIVOS) {
  const corto = fileURLToPath(archivo).split("/").slice(-2).join("/");
  const encontradas = revisar(cargarParser(archivo));
  fallas += encontradas.length;

  console.log(`${encontradas.length === 0 ? "OK  " : "MAL "} ${corto} · ${CASOS.length} casos`);
  for (const falla of encontradas) console.log(`      ${falla}`);
}

if (fallas === 0) {
  console.log(`\nRESULTADO: OK · ${CASOS.length * ARCHIVOS.length} casos en ${ARCHIVOS.length} archivos`);
  process.exit(0);
}

console.log(`\nRESULTADO: ${fallas} fallas`);
process.exit(1);
