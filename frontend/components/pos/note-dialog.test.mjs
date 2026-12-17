import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import ts from "typescript";
import { createRequire } from "node:module";
const require = createRequire(import.meta.url);
const { renderToStaticMarkup } = require("react-dom/server");
const source = readFileSync(new URL("./note-dialog.tsx", import.meta.url), "utf8");
const compiled = ts.transpile(source, {target:ts.ScriptTarget.ES2022,jsx:ts.JsxEmit.ReactJSX,module:ts.ModuleKind.CommonJS});
function render(recipe, businessType="RESTAURANTE") {
  const exports = {};
  const react = require("react");
  const stubs = {
    "react": {...react, useEffect:()=>{}, useState:initial=>react.useState(initial===null ? recipe : initial)},
    "@/lib/stores/session":{useSession:select=>select({businessType})},
    "@/lib/api":{}, "./pv-modal":{PvModal:({children})=>children}
  };
  Function("exports","require",compiled)(exports,id=>stubs[id]??require(id));
  return renderToStaticMarkup(react.createElement(exports.NoteDialog,{productId:"p",productName:"Plato",initial:"Sin tomate",quantity:3}));
}
test("la comanda usa solo ingredientes de la receta y conserva las selecciones",()=>{
  const html=render(["Tomate","Queso"]);
  assert.match(html,/Sin Queso/i);
  assert.match(html,/aria-pressed="true"/);
  assert.doesNotMatch(html,/Sin cebolla|Sin hielo/);
  assert.match(html,/3 unidades/);
});
test("sin receta permite escribir y no inventa opciones",()=>{
  const html=render([]);
  assert.match(html,/textarea/);
  assert.doesNotMatch(html,/Sin cebolla|Sin hielo/);
  assert.match(render([],"TIENDA"),/Empacar aparte/);
});
