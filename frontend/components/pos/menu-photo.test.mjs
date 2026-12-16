import test from "node:test";
import assert from "node:assert/strict";
import { existsSync } from "node:fs";
import { menuPhoto } from "./menu-photo.ts";

for (const [name, key] of [
  ["Hamburguesa clásica (Prueba)", "hamburguesa"], ["Pizza margarita", "pizza"],
  ["Limonada natural (Prueba)", "limonada"], ["Papas fritas", "papas"],
  ["Perro caliente", "perro"], ["Pollo asado", "pollo"], ["Brownie", "brownie"],
  ["CAFÉ americano", "cafe"], ["Agua mineral", "agua"],
]) {
  test(name, () => {
    const url = menuPhoto(name, null);
    assert.equal(url, "/menu/" + key + ".webp");
    assert.ok(existsSync(new URL("../../public" + url, import.meta.url)));
  });
}
test("usa categoría para nombres de la casa y evita confundir insumos", () => {
  assert.equal(menuPhoto("Especial", "Hamburguesas"), "/menu/hamburguesa.webp");
  for (const item of ["Pan para hamburguesa", "Café molido 500 g", "Agua oxigenada", "Arroz"]) {
    assert.equal(menuPhoto(item, null), null);
  }
});
