import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
for (const route of ["", "flota/", "repartidor/", "zonas/"]) {
 test("Domicilios sin encabezado duplicado "+route,()=>{
 const page=readFileSync(new URL("../app/(admin)/domicilios/"+route+"page.tsx",import.meta.url),"utf8");
 assert.equal(page.includes("<Topbar"),false);
 });
}
