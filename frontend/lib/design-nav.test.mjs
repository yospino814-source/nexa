import assert from "node:assert/strict";
import test from "node:test";

import { designNav } from "./design-nav.ts";

function webLinks(showStorefrontPreview) {
  const nav = designNav({ businessType: "TIENDA", usesTables: false, showStorefrontPreview });
  return nav.flatMap((section) => section.items)
    .find((item) => item.id === "web")?.children ?? [];
}

test("la demo muestra el acceso a los modelos de página web", () => {
  assert.deepEqual(
    webLinks(true).find((link) => link.href === "/vista-tiendas"),
    { href: "/vista-tiendas", label: "Vista previa de la página", newTab: true },
  );
});

test("el modo real no presenta los modelos como página publicada", () => {
  assert.equal(webLinks(false).some((link) => link.href === "/vista-tiendas"), false);
});
