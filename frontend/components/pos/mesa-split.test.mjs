import assert from "node:assert/strict";
import test from "node:test";
import { proportionalCents, splitCents } from "./mesa-split.ts";

test("reparte un plato compartido sin perder centavos", () => {
  assert.deepEqual(splitCents(10001, ["p1", "p2", "p3"]), {
    p1: 3334,
    p2: 3334,
    p3: 3333,
  });
});

test("deja el importe sin asignar cuando nadie eligió el plato", () => {
  assert.deepEqual(splitCents(3800000, []), { unassigned: 3800000 });
});

test("no crea importe cuando la línea vale cero", () => {
  assert.deepEqual(splitCents(0, ["p1", "p2"]), { p1: 0, p2: 0 });
});

test("los importes por plato suman exactamente el total de la mesa", () => {
  assert.deepEqual(proportionalCents(8000000, [3800000, 4200000]), [3800000, 4200000]);
  assert.deepEqual(proportionalCents(10001, [1, 1, 1]), [3334, 3334, 3333]);
});
